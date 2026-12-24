//! Native-authoritative inventory leases through generated YogBus records.
use super::{motion::cell_state, transport::InventoryOpenRequest, *};
use crate::vm::tests::inventory_batch_snapshots::initial;

pub(super) fn inventory_checkpoint(vm: &RedstoneVM) -> Option<Vec<i32>> {
    if !vm.nested.is_empty() || vm.items.len() > u16::MAX as usize + 1 {
        return None;
    }
    let count = i32::try_from(vm.active.len()).ok()?;
    let slots: usize = vm.inventories.values().map(Vec::len).sum();
    let mut frame = vec![
        1,
        i32::from(vm.quiet),
        i32::from(vm.tick != 0),
        i32::try_from(vm.size).ok()?,
        count,
        i32::try_from(vm.items.len()).ok()?,
        i32::try_from(slots).ok()?,
        vm.rng as u32 as i32,
        (vm.rng >> 32) as i32,
    ];
    for &index in &vm.active {
        let c = vm.get(index);
        let code = i32::try_from(c.block.code()).ok()?;
        if !matches!(code % 256, 1..=23) {
            return None;
        }
        frame.push(i32::try_from(index).ok()?);
        frame.extend(cell_state(c)?);
    }
    frame.extend(vm.items.iter().map(|item| i32::from(max_stack(item))));
    let mut written = 0;
    for &index in &vm.active {
        if let Some(inventory) = vm.inventories.get(&index) {
            for &(id, quantity) in inventory {
                if quantity > 0 && quantity > max_stack(vm.items.get(id as usize)?) {
                    return None;
                }
                frame.extend([i32::from(id), i32::from(quantity)]);
                written += 1;
            }
        }
    }
    (written == slots).then_some(frame)
}

pub(super) fn inventory_open_request(
    vm: &RedstoneVM,
    owner: &str,
    token: &str,
) -> Option<InventoryOpenRequest> {
    Some(InventoryOpenRequest {
        owner: owner.to_owned(),
        token: token.to_owned(),
        frame: inventory_checkpoint(vm)?,
    })
}

fn assert_inventory(expected: &RedstoneVM, actual: &RedstoneVM) {
    assert_same_state(expected, actual);
    assert_eq!(inventory_checkpoint(expected), inventory_checkpoint(actual));
}

fn updates(vm: &RedstoneVM, case: u32, batch: usize) -> Vec<i32> {
    if !batch.is_multiple_of(3) {
        return Vec::new();
    }
    let mut frame = Vec::new();
    for (p, index) in vm
        .active
        .iter()
        .copied()
        .filter(|&i| {
            matches!(
                vm.get(i).block,
                BlockType::Port(PortMode::Input | PortMode::Bidirectional)
            )
        })
        .enumerate()
    {
        let power = match (batch / 3 + p + case as usize) % 4 {
            0 => 15,
            1 => 8,
            _ => 0,
        };
        frame.extend([index as i32, power]);
    }
    frame
}

fn batch_cases(transport: &LocalTransport) {
    let (mut batches, mut fields, mut changed, mut quiet, mut dirty_zero) = (0, 0, 0, 0, 0);
    for case in 0..48 {
        let mut native = initial(case);
        let mut resident = Owner::open_inventory_for(
            transport.clone(),
            native.clone(),
            format!("inventory-{case}"),
        )
        .unwrap();
        assert!(resident.checkpoint());
        for batch in 0..36 {
            let frame = updates(&native, case, batch);
            let budget = [0, 1, 2, 4, 8, 32][(batch + case as usize) % 6];
            let before = native.active.clone();
            let expected = native_advance(&mut native, &frame, budget);
            assert_eq!(
                resident.advance(&frame, budget),
                expected,
                "case {case} batch {batch}"
            );
            assert!(resident.checkpoint(), "checkpoint {case}/{batch}");
            changed += usize::from(before != native.active);
            quiet += usize::from(expected[1] == 1);
            dirty_zero += usize::from(budget == 0 && expected[1] == 0);
            fields += inventory_checkpoint(&native).unwrap().len();
            batches += 1;
        }
        resident.close();
        assert_inventory(&native, resident.native());
    }
    assert!(changed > 0 && quiet > 0 && dirty_zero > 0);
    println!(
        "48 inventory leases, {batches} batches, {changed} changed geometries, {quiet} quiet, {dirty_zero} dirty zero, {fields} checkpoint words"
    );
}

// Small mixed board whose exact native frames also drive the game probe.
fn probe_board() -> RedstoneVM {
    let mut vm = RedstoneVM::new(8);
    vm.set_block(0, 0, 0, BlockType::Port(PortMode::Input));
    vm.set_block(
        1,
        0,
        0,
        BlockType::Piston {
            facing: Facing::East,
            sticky: true,
            extended: false,
        },
    );
    vm.set_block(2, 0, 0, BlockType::Solid);
    vm.set_block(3, 0, 0, BlockType::RedstoneWire);
    vm.set_block(4, 0, 1, BlockType::Port(PortMode::Input));
    vm.set_block(
        5,
        0,
        1,
        BlockType::Dropper {
            facing: Facing::South,
            triggered: false,
        },
    );
    vm.set_block(
        5,
        0,
        2,
        BlockType::Hopper {
            facing: Facing::East,
        },
    );
    vm.set_block(
        6,
        0,
        2,
        BlockType::Container {
            slots: 2,
            solid: false,
            partner: None,
        },
    );
    vm.set_block(
        6,
        0,
        3,
        BlockType::Comparator {
            mode: ComparatorMode::Compare,
            facing: Facing::North,
        },
    );
    vm.set_block(6, 0, 4, BlockType::Port(PortMode::Output));
    vm.set_items(
        5,
        0,
        1,
        &[
            (0, "minecraft:egg".into(), 5),
            (1, "minecraft:stone".into(), 7),
        ],
    );
    vm.set_items(5, 0, 2, &[(0, "minecraft:egg".into(), 2)]);
    vm
}

fn loss_and_reopen(transport: &LocalTransport) {
    let mut native = probe_board();
    let mut resident =
        Owner::open_inventory_for(transport.clone(), native.clone(), "inventory-loss".into())
            .unwrap();
    // Two confirmed requests stay in the journal. Both geometry and item
    // state change in the lost request before the response is discarded.
    for (changes, budget) in [(&[0, 0, 12, 0][..], 1), (&[], 0)] {
        assert_eq!(
            resident.advance(changes, budget),
            native_advance(&mut native, changes, budget)
        );
    }
    let before = inventory_checkpoint(&native).unwrap();
    let before_rng = native.rng;
    let before_slots = native.inventories.clone();
    transport.borrow_mut().discard_next = true;
    assert_eq!(
        resident.advance(&[0, 15, 12, 15], 8),
        native_advance(&mut native, &[0, 15, 12, 15], 8)
    );
    assert_ne!(before, inventory_checkpoint(&native).unwrap());
    assert_ne!(before_rng, native.rng);
    assert_ne!(before_slots, native.inventories);
    assert!(matches!(
        native.get(native.idx(1, 0, 0)).block,
        BlockType::Piston { extended: true, .. }
    ));
    assert_inventory(&native, resident.native());
    assert_eq!(
        resident.advance(&[], 32),
        native_advance(&mut native, &[], 32)
    );
    assert_inventory(&native, resident.native());
    let mut reopened =
        Owner::open_inventory_for(transport.clone(), native.clone(), "inventory-loss".into())
            .unwrap();
    assert!(reopened.checkpoint());
    assert_eq!(
        reopened.advance(&[], 32),
        native_advance(&mut native, &[], 32)
    );
    assert!(reopened.checkpoint());
    assert_eq!(
        reopened.advance(&[0, 0, 12, 0], 4),
        native_advance(&mut native, &[0, 0, 12, 0], 4)
    );
    transport.borrow_mut().discard_next = true;
    assert!(!reopened.checkpoint());
    assert_inventory(&native, reopened.native());
}

fn corrupt_and_malformed(transport: &LocalTransport) {
    let mut native = probe_board();
    let mut resident = Owner::open_inventory_for(
        transport.clone(),
        native.clone(),
        "inventory-malformed".into(),
    )
    .unwrap();
    let before = transport
        .borrow_mut()
        .snapshot_inventory(&resident.session.request())
        .unwrap();
    // Malformed update cannot partially apply an earlier valid port.
    assert_eq!(
        transport
            .borrow_mut()
            .advance_inventory(&resident.session.advance(vec![0, 15, 38, 1], 32)),
        Some(vec![])
    );
    assert_eq!(
        transport
            .borrow_mut()
            .snapshot_inventory(&resident.session.request()),
        Some(before)
    );
    assert_eq!(
        resident.advance(&[0, 15, 12, 15], 8),
        native_advance(&mut native, &[0, 15, 12, 15], 8)
    );
    transport.borrow_mut().corrupt_next_inventory_snapshot = true;
    assert!(!resident.checkpoint());
    assert_inventory(&native, resident.native());
    // An invalid last slot must not reserve the owner.
    let mut bad = inventory_open_request(&native, "bad-inventory", "bad").unwrap();
    *bad.frame.last_mut().unwrap() = 256;
    assert_eq!(
        transport.borrow_mut().open_inventory(&bad),
        Some(String::new())
    );
    let mut valid =
        Owner::open_inventory_for(transport.clone(), native.clone(), "bad-inventory".into())
            .unwrap();
    assert!(valid.checkpoint());
    valid.close();
}

fn mode_epoch_and_open_loss(transport: &LocalTransport) {
    let mut native = probe_board();
    let mut inventory =
        Owner::open_inventory_for(transport.clone(), native.clone(), "inventory-mode".into())
            .unwrap();
    let mut static_owner =
        Owner::open_for(transport.clone(), board(), "static-mode".into()).unwrap();
    let mut motion =
        Owner::open_motion_for(transport.clone(), board(), "motion-mode".into()).unwrap();
    let request = inventory.session.request();
    let advance = inventory.session.advance(vec![0, 15], 1);
    assert_eq!(transport.borrow_mut().snapshot(&request), Some(vec![]));
    assert_eq!(
        transport.borrow_mut().snapshot_motion(&request),
        Some(vec![])
    );
    assert_eq!(transport.borrow_mut().advance(&advance), Some(vec![]));
    assert_eq!(
        transport.borrow_mut().advance_motion(&advance),
        Some(vec![])
    );
    for other in [&static_owner.session, &motion.session] {
        assert_eq!(
            transport.borrow_mut().snapshot_inventory(&other.request()),
            Some(vec![])
        );
        assert_eq!(
            transport
                .borrow_mut()
                .advance_inventory(&other.advance(vec![0, 15], 1)),
            Some(vec![])
        );
    }
    assert!(inventory.checkpoint() && static_owner.checkpoint() && motion.checkpoint());
    let stale = inventory.session.clone();
    assert_eq!(
        inventory.advance(&[0, 15, 12, 15], 2),
        native_advance(&mut native, &[0, 15, 12, 15], 2)
    );
    transport.borrow_mut().reload();
    assert_eq!(
        transport.borrow_mut().snapshot_inventory(&stale.request()),
        Some(vec![])
    );
    assert_eq!(
        inventory.advance(&[0, 0, 12, 0], 4),
        native_advance(&mut native, &[0, 0, 12, 0], 4)
    );
    assert_inventory(&native, inventory.native());
    let mut fresh =
        Owner::open_inventory_for(transport.clone(), native, stale.owner.clone()).unwrap();
    assert_ne!(fresh.session.epoch, stale.epoch);
    assert_eq!(transport.borrow_mut().close(&stale.close()), Some(false));
    assert!(fresh.checkpoint());
    fresh.close();
    static_owner.close();
    motion.close();
    transport.borrow_mut().discard_next = true;
    assert!(
        Owner::open_inventory_for(
            transport.clone(),
            probe_board(),
            "inventory-open-loss".into()
        )
        .is_none()
    );
    let mut reopened = Owner::open_inventory_for(
        transport.clone(),
        probe_board(),
        "inventory-open-loss".into(),
    )
    .unwrap();
    assert!(reopened.checkpoint());
    reopened.close();
}

#[test]
#[ignore = "actual generated JVM typed inventory lease and native recovery"]
fn inventory_resident_lifecycle_and_fallback() {
    let transport = Rc::new(RefCell::new(transport::Process::start()));
    batch_cases(&transport);
    loss_and_reopen(&transport);
    corrupt_and_malformed(&transport);
    mode_epoch_and_open_loss(&transport);
    Rc::try_unwrap(transport)
        .ok()
        .unwrap()
        .into_inner()
        .finish();
}

#[test]
#[ignore = "native oracle for actual game inventory probe"]
fn export_inventory_probe() {
    use std::fmt::Write as _;
    let path = std::env::var_os("VLSI_INVENTORY_PROBE_SOURCE").expect("output");
    let mut vm = probe_board();
    let mut source =
        String::from("// Generated from the native RedstoneVM inventory probe oracle.\n");
    writeln!(
        source,
        "pub const INITIAL: &[i32] = &{:?};",
        inventory_checkpoint(&vm).unwrap()
    )
    .unwrap();
    for (name, changes, budget) in [
        ("EXTEND", &[0, 15, 12, 15][..], 8),
        ("RETRACT", &[0, 0, 12, 0][..], 8),
        ("EXTEND_AGAIN", &[0, 15, 12, 15][..], 8),
    ] {
        let reply = native_advance(&mut vm, changes, budget);
        writeln!(source, "pub const {name}_REPLY: &[i32] = &{reply:?};").unwrap();
        writeln!(
            source,
            "pub const {name}_FRAME: &[i32] = &{:?};",
            inventory_checkpoint(&vm).unwrap()
        )
        .unwrap();
    }
    std::fs::write(path, source).unwrap();
}

mod probe_frames {
    include!("../../../../../tests/fabric-resident-probe/src/inventory_fixture.rs");
}

#[test]
fn game_probe_frames_match_native_vm() {
    use probe_frames::*;
    let mut vm = probe_board();
    assert_eq!(inventory_checkpoint(&vm).as_deref(), Some(INITIAL));
    for (changes, reply, frame) in [
        (&[0, 15, 12, 15][..], EXTEND_REPLY, EXTEND_FRAME),
        (&[0, 0, 12, 0][..], RETRACT_REPLY, RETRACT_FRAME),
        (&[0, 15, 12, 15][..], EXTEND_AGAIN_REPLY, EXTEND_AGAIN_FRAME),
    ] {
        assert_eq!(native_advance(&mut vm, changes, 8), reply);
        assert_eq!(inventory_checkpoint(&vm).as_deref(), Some(frame));
    }
}
