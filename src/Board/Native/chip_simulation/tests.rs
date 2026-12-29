use super::*;
use crate::vm::resident::{
    inventory_checkpoint, inventory_fixture,
    test_transport::Process,
    transport::{
        AdvanceRequest, CloseRequest, InventoryOpenRequest, NestedAdvanceRequest,
        NestedOpenRequest, Request,
    },
};
use crate::vm::{BlockType, PortMode};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone)]
struct Shared(Rc<RefCell<Process>>);

impl ResidentTransport for Shared {
    fn open_inventory(&mut self, r: &InventoryOpenRequest) -> Option<String> {
        self.0.borrow_mut().open_inventory(r)
    }
    fn advance_inventory(&mut self, r: &AdvanceRequest) -> Option<Vec<i32>> {
        self.0.borrow_mut().advance_inventory(r)
    }
    fn snapshot_inventory(&mut self, r: &Request) -> Option<Vec<i32>> {
        self.0.borrow_mut().snapshot_inventory(r)
    }
    fn open_nested(&mut self, r: &NestedOpenRequest) -> Option<String> {
        self.0.borrow_mut().open_nested(r)
    }
    fn advance_nested(&mut self, r: &NestedAdvanceRequest) -> Option<Vec<i32>> {
        self.0.borrow_mut().advance_nested(r)
    }
    fn inspect_nested(&mut self, r: &Request) -> Option<Vec<i32>> {
        self.0.borrow_mut().inspect_nested(r)
    }
    fn close(&mut self, r: &CloseRequest) -> Option<bool> {
        self.0.borrow_mut().close(r)
    }
}

struct NoCalls;
impl ResidentTransport for NoCalls {
    fn open_inventory(&mut self, _: &InventoryOpenRequest) -> Option<String> {
        panic!("unexpected open")
    }
    fn advance_inventory(&mut self, _: &AdvanceRequest) -> Option<Vec<i32>> {
        panic!("unexpected advance")
    }
    fn snapshot_inventory(&mut self, _: &Request) -> Option<Vec<i32>> {
        panic!("unexpected snapshot")
    }
    fn open_nested(&mut self, _: &NestedOpenRequest) -> Option<String> {
        panic!("unexpected nested open")
    }
    fn advance_nested(&mut self, _: &NestedAdvanceRequest) -> Option<Vec<i32>> {
        panic!("unexpected nested advance")
    }
    fn inspect_nested(&mut self, _: &Request) -> Option<Vec<i32>> {
        panic!("unexpected nested proof")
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

fn select<T: ResidentTransport>(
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

fn set<T: ResidentTransport>(
    sim: &mut BoardChipSimulation<T>,
    native: &mut RedstoneVM,
    pos: Coordinates,
    level: u8,
) {
    let (x, y, z) = pos;
    sim.set_input(x, y, z, level);
    native.set_port_input(x, y, z, level);
}

fn compare<T: ResidentTransport>(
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

fn assert_native<T: ResidentTransport>(sim: BoardChipSimulation<T>, expected: &RedstoneVM) {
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

fn malformed_reply(shared: &Shared) {
    let mut native = inventory_fixture(25);
    let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
    let (inputs, outputs) = ports(&native);
    assert!(!outputs.is_empty());
    for &pos in &inputs {
        set(&mut sim, &mut native, pos, 15);
    }
    compare(&mut sim, &mut native, 2, deadline());
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if r.live()));
    let before = shared.0.borrow().calls[10];
    shared.0.borrow_mut().corrupt_next_inventory_reply = true;
    for &pos in &inputs {
        set(&mut sim, &mut native, pos, 0);
    }
    // A real JVM reply with a bad last level must close the lease, replay
    // confirmed frames, and execute this frame natively exactly once.
    compare(&mut sim, &mut native, 8, deadline());
    assert_eq!(shared.0.borrow().calls[10], before + 1);
    assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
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
    malformed_reply(&shared);
    corrupted_checkpoint(&shared);
    lost_open(&shared);
    dirty_round_trip_and_reload(&shared);
    Rc::try_unwrap(shared.0).ok().unwrap().into_inner().finish();
}

#[test]
#[ignore = "actual generated JVM installed nested owner and native recovery"]
fn installed_nested_backend() {
    use crate::vm::resident::{assert_nested_native, keyed_nested_fixture, nested_fixture};
    let shared = Shared(Rc::new(RefCell::new(Process::start())));
    let mut checkpoints = 0;
    for case in 0..60 {
        let mut native = nested_fixture(case);
        let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
        assert!(
            matches!(&sim, BoardChipSimulation::Resident(r) if r.live()),
            "nested case {case}"
        );
        let (inputs, outputs) = ports(&native);
        for batch in 0..60 {
            if batch % (1 + case % 4) == 0 {
                sim.new_tick();
                native.new_tick();
            }
            if batch % 3 == 0 {
                for (p, &pos) in inputs.iter().enumerate() {
                    let power = match (batch / 3 + p as u32 + case) % 5 {
                        0..=1 => 15,
                        2 => 6,
                        _ => 0,
                    };
                    if batch % 9 == 0 {
                        set(&mut sim, &mut native, pos, 15 - power);
                    }
                    set(&mut sim, &mut native, pos, power);
                }
            }
            let budget = [0, 1, 2, 4, 8, 16, 32][(batch as usize + case as usize) % 7];
            let until = deadline();
            assert_eq!(
                sim.settle_until(budget, until),
                native.settle_until(budget, until),
                "nested case {case} batch {batch}"
            );
            for &(x, y, z) in &outputs {
                assert_eq!(sim.output(x, y, z), native.get_port_output(x, y, z));
            }
            let BoardChipSimulation::Resident(r) = &mut sim else {
                panic!("native selected")
            };
            if batch % 7 == 3 {
                assert!(r.verify_checkpoint(), "nested checkpoint {case}/{batch}");
                checkpoints += 1;
            }
            assert!(r.live(), "unexpected native fallback in {case}/{batch}");
        }
        let BoardChipSimulation::Resident(r) = sim else {
            unreachable!()
        };
        assert_nested_native(&mut r.into_native(), &mut native);
    }

    // A real provider generation loss or a lost response must replay the
    // confirmed native journal and apply the pending tick/input once.
    for failure in 0..3 {
        let mut native = nested_fixture(49);
        let mut sim = select(native.clone(), BackendPreference::Script, shared.clone());
        assert!(matches!(&sim, BoardChipSimulation::Resident(r) if r.live()));
        let (inputs, outputs) = ports(&native);
        for &pos in &inputs {
            set(&mut sim, &mut native, pos, 15);
        }
        sim.new_tick();
        native.new_tick();
        assert_eq!(
            sim.settle_until(2, deadline()),
            native.settle_until(2, deadline())
        );
        match failure {
            0 => shared.0.borrow_mut().discard_next = true,
            1 => shared.0.borrow_mut().reload(),
            _ => shared.0.borrow_mut().corrupt_next_nested_inspect = true,
        }
        if failure == 2 {
            let BoardChipSimulation::Resident(r) = &mut sim else {
                unreachable!()
            };
            assert!(!r.verify_checkpoint());
        }
        sim.new_tick();
        native.new_tick();
        for &pos in &inputs {
            set(&mut sim, &mut native, pos, 0);
        }
        assert_eq!(
            sim.settle_until(8, deadline()),
            native.settle_until(8, deadline())
        );
        assert!(matches!(&sim, BoardChipSimulation::Resident(r) if !r.live()));
        for &(x, y, z) in &outputs {
            assert_eq!(sim.output(x, y, z), native.get_port_output(x, y, z));
        }
        let BoardChipSimulation::Resident(r) = sim else {
            unreachable!()
        };
        assert_nested_native(&mut r.into_native(), &mut native);
    }
    let mut keyed = keyed_nested_fixture(false);
    let mut sim = select(keyed.clone(), BackendPreference::Script, shared.clone());
    assert!(
        matches!(&sim, BoardChipSimulation::Resident(r) if r.live()),
        "keyed stepped child not selected"
    );
    let (inputs, outputs) = ports(&keyed);
    for batch in 0..60 {
        sim.new_tick();
        keyed.new_tick();
        for &pos in &inputs {
            set(
                &mut sim,
                &mut keyed,
                pos,
                if batch % 3 == 0 { 15 } else { 0 },
            );
        }
        assert_eq!(
            sim.settle_until(16, deadline()),
            keyed.settle_until(16, deadline())
        );
        for &(x, y, z) in &outputs {
            assert_eq!(sim.output(x, y, z), keyed.get_port_output(x, y, z));
        }
        let BoardChipSimulation::Resident(r) = &mut sim else {
            unreachable!()
        };
        assert!(r.verify_checkpoint(), "keyed case {batch}");
    }
    let BoardChipSimulation::Resident(r) = sim else {
        unreachable!()
    };
    assert_nested_native(&mut r.into_native(), &mut keyed);
    assert!(matches!(
        select(
            keyed_nested_fixture(true),
            BackendPreference::Script,
            NoCalls
        ),
        BoardChipSimulation::Native(_)
    ));
    assert!(matches!(
        select(nested_fixture(49), BackendPreference::Native, NoCalls),
        BoardChipSimulation::Native(_)
    ));
    let mut warmed = nested_fixture(49);
    warmed.settle(1);
    assert!(matches!(
        select(warmed, BackendPreference::Script, NoCalls),
        BoardChipSimulation::Native(_)
    ));
    let process = Rc::try_unwrap(shared.0).ok().unwrap().into_inner();
    // Owner reconciliation needs only one exact proof RPC. Full restorable
    // checkpoint transport is exercised by the separate lease lifecycle test.
    assert_eq!(process.calls[14], 0);
    assert!(process.calls[15] > 0);
    process.finish();
    eprintln!(
        "60 real installed nested owners, 3600 native comparisons, {checkpoints} explicit reconciliations, 3 native failures recovered"
    );
}
