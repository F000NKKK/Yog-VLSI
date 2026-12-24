use super::*;
use crate::vm::resident::{
    inventory_checkpoint, inventory_fixture,
    test_transport::Process,
    transport::{AdvanceRequest, CloseRequest, InventoryOpenRequest, Request},
};
use crate::vm::{BlockType, PortMode};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone)]
struct Shared(Rc<RefCell<Process>>);

impl InventoryTransport for Shared {
    fn open_inventory(&mut self, r: &InventoryOpenRequest) -> Option<String> {
        self.0.borrow_mut().open_inventory(r)
    }
    fn advance_inventory(&mut self, r: &AdvanceRequest) -> Option<Vec<i32>> {
        self.0.borrow_mut().advance_inventory(r)
    }
    fn snapshot_inventory(&mut self, r: &Request) -> Option<Vec<i32>> {
        self.0.borrow_mut().snapshot_inventory(r)
    }
    fn close(&mut self, r: &CloseRequest) -> Option<bool> {
        self.0.borrow_mut().close(r)
    }
}

struct NoCalls;
impl InventoryTransport for NoCalls {
    fn open_inventory(&mut self, _: &InventoryOpenRequest) -> Option<String> {
        panic!("unexpected open")
    }
    fn advance_inventory(&mut self, _: &AdvanceRequest) -> Option<Vec<i32>> {
        panic!("unexpected advance")
    }
    fn snapshot_inventory(&mut self, _: &Request) -> Option<Vec<i32>> {
        panic!("unexpected snapshot")
    }
    fn close(&mut self, _: &CloseRequest) -> Option<bool> {
        panic!("unexpected close")
    }
}

type Coordinates = (u32, u32, u32);
fn ports(vm: &RedstoneVM) -> (Vec<Coordinates>, Vec<Coordinates>) {
    let (mut inputs, mut outputs) = (Vec::new(), Vec::new());
    for y in 0..vm.size {
        for z in 0..vm.size {
            for x in 0..vm.size {
                if let BlockType::Port(mode) = vm.cell(x, y, z).block {
                    if mode != PortMode::Output {
                        inputs.push((x, y, z));
                    }
                    if mode != PortMode::Input {
                        outputs.push((x, y, z));
                    }
                }
            }
        }
    }
    (inputs, outputs)
}

fn select<T: InventoryTransport>(
    vm: RedstoneVM,
    preference: BackendPreference,
    transport: T,
) -> BoardChipSimulation<T> {
    let (inputs, outputs) = ports(&vm);
    BoardChipSimulation::select(
        vm,
        inputs,
        outputs,
        "resident-test",
        128,
        preference,
        transport,
    )
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(30)
}

fn set<T: InventoryTransport>(
    sim: &mut BoardChipSimulation<T>,
    native: &mut RedstoneVM,
    pos: Coordinates,
    level: u8,
) {
    let (x, y, z) = pos;
    sim.set_input(x, y, z, level);
    native.set_port_input(x, y, z, level);
}

fn compare<T: InventoryTransport>(
    sim: &mut BoardChipSimulation<T>,
    native: &mut RedstoneVM,
    budget: u32,
    until: Instant,
) {
    sim.new_tick();
    native.new_tick();
    assert_eq!(
        sim.settle_until(budget, until),
        native.settle_until(budget, until)
    );
    for (x, y, z) in ports(native).1 {
        assert_eq!(sim.output(x, y, z), native.get_port_output(x, y, z));
    }
}

fn assert_native<T: InventoryTransport>(sim: BoardChipSimulation<T>, expected: &RedstoneVM) {
    let BoardChipSimulation::Resident(mut sim) = sim else {
        panic!("expected resident selection")
    };
    if sim.live() {
        assert!(sim.verify_checkpoint());
    }
    let native = sim.into_native();
    assert_eq!(native.tick, expected.tick);
    assert_eq!(
        inventory_checkpoint(&native),
        inventory_checkpoint(expected)
    );
}

#[test]
fn default_and_unsupported_do_not_open_a_lease() {
    assert!(matches!(
        BackendPreference::from_value(None),
        BackendPreference::Native
    ));
    assert!(matches!(
        BackendPreference::from_value(Some(OsStr::new("0"))),
        BackendPreference::Native
    ));
    assert!(matches!(
        BackendPreference::from_value(Some(OsStr::new("1"))),
        BackendPreference::Script
    ));
    assert!(matches!(
        select(inventory_fixture(24), BackendPreference::Native, NoCalls),
        BoardChipSimulation::Native(_)
    ));
    let static_vm = RedstoneVM::new(8);
    assert!(matches!(
        select(static_vm, BackendPreference::Script, NoCalls),
        BoardChipSimulation::Native(_)
    ));
    let mut unsupported = inventory_fixture(24);
    unsupported.set_block(7, 7, 7, BlockType::Alu);
    let mut sim = select(unsupported.clone(), BackendPreference::Script, NoCalls);
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
    compare(&mut sim, &mut unsupported, 1, deadline());
    assert_eq!(sim.output(0, 0, 0), unsupported.get_port_output(0, 0, 0));
}

fn mixed_cases(shared: &Shared) {
    for case in 0..72 {
        let mut native = inventory_fixture(case);
        let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
        assert!(
            matches!(&sim, BoardChipSimulation::Resident(r) if r.live()),
            "case {case}"
        );
        let (inputs, _) = ports(&native);
        for batch in 0usize..36 {
            for (p, &pos) in inputs.iter().enumerate() {
                let level = match (batch / 3 + p + case as usize) % 4 {
                    0 => 15,
                    1 => 8,
                    _ => 0,
                };
                if batch.is_multiple_of(5) {
                    set(&mut sim, &mut native, pos, 15 - level);
                }
                set(&mut sim, &mut native, pos, level);
            }
            // Native and resident chunking both stop after the first chunk
            // when the global deadline was already exhausted.
            let until = if batch.is_multiple_of(7) {
                Instant::now()
            } else {
                deadline()
            };
            compare(
                &mut sim,
                &mut native,
                [0, 1, 2, 8, 33, 96][batch % 6],
                until,
            );
            assert!(
                matches!(&sim, BoardChipSimulation::Resident(r) if r.live()),
                "case {case}/{batch}"
            );
        }
        assert_native(sim, &native);
    }
    println!(
        "72 actual installed-dispatch selections, 2592 native comparisons, exact final native anchors"
    );
}

fn lost_reply(shared: &Shared) {
    let mut native = inventory_fixture(25);
    let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
    let (inputs, _) = ports(&native);
    for &pos in &inputs {
        set(&mut sim, &mut native, pos, 15);
    }
    compare(&mut sim, &mut native, 2, deadline());
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if r.live()));
    let before = shared.0.borrow().calls[10];
    shared.0.borrow_mut().discard_next = true;
    for &pos in &inputs {
        set(&mut sim, &mut native, pos, 0);
    }
    compare(&mut sim, &mut native, 8, deadline());
    assert_eq!(shared.0.borrow().calls[10], before + 1);
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
    for &pos in &inputs {
        set(&mut sim, &mut native, pos, 15);
    }
    compare(&mut sim, &mut native, 32, deadline());
    assert_eq!(shared.0.borrow().calls[10], before + 1);
    assert_native(sim, &native);
}

fn corrupted_checkpoint(shared: &Shared) {
    let mut native = inventory_fixture(26);
    let (inputs, outputs) = ports(&native);
    let mut sim = BoardChipSimulation::select(
        native.clone(),
        inputs.clone(),
        outputs,
        "bad-checkpoint",
        32,
        BackendPreference::Script,
        shared.clone(),
    );
    shared.0.borrow_mut().corrupt_next_inventory_snapshot = true;
    for &pos in &inputs {
        set(&mut sim, &mut native, pos, 15);
    }
    compare(&mut sim, &mut native, 32, deadline());
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
    assert_native(sim, &native);
}

fn lost_open(shared: &Shared) {
    shared.0.borrow_mut().discard_next = true;
    let closes = shared.0.borrow().calls[4];
    let mut native = inventory_fixture(27);
    let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
    assert_eq!(shared.0.borrow().calls[4], closes + 1);
    compare(&mut sim, &mut native, 8, deadline());
    assert_native(sim, &native);
}

fn dirty_round_trip_and_reload(shared: &Shared) {
    // All empty inventory slots: reach quiet, then change a port back to
    // its original value before a zero-budget settle.
    let mut native = inventory_fixture(0);
    let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
    let (inputs, _) = ports(&native);
    compare(&mut sim, &mut native, 32, deadline());
    assert_eq!(native.settle(32), 0);
    let first = inputs[0];
    set(&mut sim, &mut native, first, 15);
    set(&mut sim, &mut native, first, 0);
    let calls = shared.0.borrow().calls[10];
    compare(&mut sim, &mut native, 0, deadline());
    assert_eq!(shared.0.borrow().calls[10], calls + 2);
    compare(&mut sim, &mut native, 1, deadline());
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if r.live()));

    // Provider generation reload invalidates the live Installed lease.
    // The full native journal recovers and no new remote lease is opened.
    shared.0.borrow_mut().reload();
    let opens = shared.0.borrow().calls[9];
    set(&mut sim, &mut native, first, 11);
    compare(&mut sim, &mut native, 8, deadline());
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
    assert_eq!(shared.0.borrow().calls[9], opens);
    assert_native(sim, &native);
}

#[test]
#[ignore = "actual generated JVM installed-chip transport and native fallback"]
fn installed_script_backend() {
    let shared = Shared(Rc::new(RefCell::new(Process::start())));
    mixed_cases(&shared);
    lost_reply(&shared);
    corrupted_checkpoint(&shared);
    lost_open(&shared);
    dirty_round_trip_and_reload(&shared);
    Rc::try_unwrap(shared.0).ok().unwrap().into_inner().finish();
}
