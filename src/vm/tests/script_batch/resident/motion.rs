//! Geometry-aware resident requests and recovery using actual generated JVM
//! records. The native VM remains authoritative; no gameplay activation.
use super::{transport::MotionOpenRequest, *};
use crate::vm::tests::piston_tick_snapshots::visit_boards;

pub(super) fn motion_open_request(
    vm: &RedstoneVM,
    owner: &str,
    token: &str,
) -> Option<MotionOpenRequest> {
    if !vm.nested.is_empty() || !vm.inventories.is_empty() {
        return None;
    }
    let indices = vm
        .active
        .iter()
        .map(|&i| i32::try_from(i).ok())
        .collect::<Option<Vec<_>>>()?;
    let mut state = Vec::with_capacity(indices.len().checked_mul(CELL_FIELDS)?);
    for &index in &vm.active {
        let c = vm.get(index);
        let code = i32::try_from(c.block.code()).ok()?;
        if !matches!(code % 256, 1..=19 | 23) {
            return None;
        }
        state.extend(cell_state(c)?);
    }
    Some(MotionOpenRequest {
        owner: owner.to_owned(),
        token: token.to_owned(),
        size: i32::try_from(vm.size).ok()?,
        indices,
        state,
        has_ticked: vm.tick != 0,
        quiet: vm.quiet,
    })
}

pub(super) fn cell_state(c: &Cell) -> Option<[i32; CELL_FIELDS]> {
    Some([
        i32::try_from(c.block.code()).ok()?,
        i32::from(c.power),
        i32::from(c.strong),
        i32::from(c.weak),
        i32::from(c.timer),
        i32::from(c.port_in),
        c.watched as i32,
        i32::from(c.points),
    ])
}

pub(super) fn motion_checkpoint(vm: &RedstoneVM) -> Vec<i32> {
    let count = i32::try_from(vm.active.len()).expect("count");
    let mut frame = vec![1, i32::from(vm.quiet), i32::from(vm.tick != 0), count];
    for &index in &vm.active {
        frame.push(i32::try_from(index).expect("index"));
        frame.extend(cell_state(vm.get(index)).expect("state"));
    }
    frame
}

fn inputs(vm: &RedstoneVM) -> Vec<u32> {
    vm.active
        .iter()
        .copied()
        .filter(|&i| {
            matches!(
                vm.get(i).block,
                BlockType::Port(PortMode::Input | PortMode::Bidirectional)
            )
        })
        .collect()
}

fn updates(vm: &RedstoneVM, ports: &[u32], iteration: usize) -> Vec<i32> {
    let mut changes = Vec::new();
    for (p, &index) in ports.iter().enumerate() {
        let power = match (iteration / 2 + p * 3) % 8 {
            0 | 1 => 15,
            4 | 5 => 11,
            _ => 0,
        };
        if vm.get(index).port_in != power {
            changes.extend([i32::try_from(index).expect("index"), i32::from(power)]);
        }
    }
    changes
}

fn batch_cases(transport: &LocalTransport) {
    let mut checked = 0usize;
    let mut batches = 0usize;
    let mut topology_changes = 0usize;
    let mut quiet_batches = 0usize;
    let mut dirty_zero = 0usize;
    let mut cases = 0usize;
    visit_boards(|mut native, _| {
        let owner = format!("motion-{cases}");
        let mut resident =
            Owner::open_motion_for(transport.clone(), native.clone(), owner).expect("motion lease");
        assert!(resident.checkpoint());
        let ports = inputs(&native);
        for iteration in 0..24 {
            let frame = updates(&native, &ports, iteration);
            let budget = [0, 1, 2, 4, 8, 32][iteration % 6];
            let previous = native.active.clone();
            let expected = native_advance(&mut native, &frame, budget);
            assert_eq!(
                resident.advance(&frame, budget),
                expected,
                "case {cases} batch {iteration}"
            );
            assert!(
                resident.checkpoint(),
                "checkpoint case {cases} batch {iteration}"
            );
            topology_changes += usize::from(previous != native.active);
            quiet_batches += usize::from(expected[0] == 0 && expected[1] == 1);
            dirty_zero += usize::from(budget == 0 && expected[1] == 0);
            checked += native.active.len() * CELL_FIELDS;
            batches += 1;
        }
        resident.close();
        assert_same_state(&native, resident.native());
        cases += 1;
    });
    assert!(topology_changes > 0 && quiet_batches > 0 && dirty_zero > 0);
    println!(
        "{cases} dynamic leases, {batches} batches, {topology_changes} changed topologies, {quiet_batches} quiet and {dirty_zero} dirty zero-step requests, {checked} fields"
    );
}

fn moving_board() -> RedstoneVM {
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
    vm.set_block(2, 0, 0, BlockType::RedstoneBlock);
    vm.set_block(3, 0, 1, BlockType::RedstoneWire);
    vm.set_block(3, 0, 2, BlockType::Port(PortMode::Output));
    vm
}

fn lost_reply_and_reopen(transport: &LocalTransport) {
    let mut native = moving_board();
    let mut owner = Owner::open_motion_for(transport.clone(), native.clone(), "motion-loss".into())
        .expect("initial owner");
    // Discard the response only after the actual remote geometry-changing
    // request was executed. Native replay must execute it once, not twice.
    assert_eq!(owner.advance(&[], 0), native_advance(&mut native, &[], 0));
    transport.borrow_mut().discard_next = true;
    let before = native.active.clone();
    assert_eq!(
        owner.advance(&[0, 15], 1),
        native_advance(&mut native, &[0, 15], 1)
    );
    assert_ne!(before, native.active);
    assert_same_state(&native, owner.native());
    assert_eq!(owner.advance(&[], 8), native_advance(&mut native, &[], 8));
    assert!(native.quiet);
    assert_same_state(&native, owner.native());

    // Restore from the authoritative settled native VM, not from lossy cells.
    let mut reopened =
        Owner::open_motion_for(transport.clone(), native.clone(), "motion-loss".into())
            .expect("reopen after lost reply");
    assert_eq!(
        reopened.advance(&[], 32),
        vec![
            0,
            1,
            native.idx(3, 0, 2) as i32,
            native.get_port_output(3, 0, 2) as i32
        ]
    );
    assert!(reopened.checkpoint());
    assert_eq!(
        reopened.advance(&[0, 0], 1),
        native_advance(&mut native, &[0, 0], 1)
    );
    assert!(reopened.checkpoint());
    reopened.close();
    assert_same_state(&native, reopened.native());
}

fn invalid_checkpoint(transport: &LocalTransport) {
    let mut native = moving_board();
    let mut owner =
        Owner::open_motion_for(transport.clone(), native.clone(), "bad-geometry".into()).unwrap();
    assert_eq!(
        owner.advance(&[0, 15], 1),
        native_advance(&mut native, &[0, 15], 1)
    );
    transport.borrow_mut().corrupt_next_motion_snapshot = true;
    assert!(!owner.checkpoint());
    assert_same_state(&native, owner.native());
    assert_eq!(
        owner.advance(&[0, 0], 16),
        native_advance(&mut native, &[0, 0], 16)
    );
    assert_same_state(&native, owner.native());
}

fn mode_and_epoch(transport: &LocalTransport) {
    let mut native = moving_board();
    let mut dynamic =
        Owner::open_motion_for(transport.clone(), native.clone(), "motion-mode".into()).unwrap();
    let mut static_owner =
        Owner::open_for(transport.clone(), board(), "static-mode".into()).unwrap();
    assert!(
        transport
            .borrow_mut()
            .advance(&dynamic.session.advance(vec![0, 15], 1))
            .unwrap()
            .is_empty()
    );
    assert!(
        transport
            .borrow_mut()
            .snapshot(&dynamic.session.request())
            .unwrap()
            .is_empty()
    );
    assert!(
        transport
            .borrow_mut()
            .advance_motion(&static_owner.session.advance(vec![0, 15], 1))
            .unwrap()
            .is_empty()
    );
    assert!(
        transport
            .borrow_mut()
            .snapshot_motion(&static_owner.session.request())
            .unwrap()
            .is_empty()
    );
    assert!(dynamic.checkpoint());
    assert!(static_owner.checkpoint());
    let stale = dynamic.session.clone();
    assert_eq!(
        dynamic.advance(&[0, 15], 2),
        native_advance(&mut native, &[0, 15], 2)
    );
    transport.borrow_mut().reload();
    assert!(
        transport
            .borrow_mut()
            .snapshot_motion(&stale.request())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        dynamic.advance(&[0, 0], 1),
        native_advance(&mut native, &[0, 0], 1)
    );
    assert_same_state(&native, dynamic.native());
    let mut fresh =
        Owner::open_motion_for(transport.clone(), native.clone(), stale.owner.clone()).unwrap();
    assert_ne!(fresh.session.epoch, stale.epoch);
    assert!(!transport.borrow_mut().close(&stale.close()).unwrap());
    assert!(fresh.checkpoint());
    fresh.close();
    static_owner.close();

    transport.borrow_mut().discard_next = true;
    assert!(
        Owner::open_motion_for(transport.clone(), moving_board(), "lost-motion-open".into())
            .is_none()
    );
    let mut reopened =
        Owner::open_motion_for(transport.clone(), moving_board(), "lost-motion-open".into())
            .unwrap();
    assert!(reopened.checkpoint());
    reopened.close();
}

#[test]
#[ignore = "actual generated JVM dynamic resident lifecycle and fallback"]
fn motion_resident_lifecycle_and_fallback() {
    let _game_bus = transport::GameBus;
    let transport = Rc::new(RefCell::new(transport::Process::start()));
    batch_cases(&transport);
    lost_reply_and_reopen(&transport);
    invalid_checkpoint(&transport);
    mode_and_epoch(&transport);
    Rc::try_unwrap(transport)
        .ok()
        .unwrap()
        .into_inner()
        .finish();
}
