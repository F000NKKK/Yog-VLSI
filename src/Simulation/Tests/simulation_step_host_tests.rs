use super::inventory_snapshots::full_state;
use crate::vm::resident::{assert_nested_native, inventory_fixture, nested_fixture};
use crate::vm::{BlockType, PortMode, RedstoneVM};
use std::time::{Duration, Instant};

/// The pre-migration native implementation is the oracle, not the resident
/// wrapper that now also executes the shared Yog Script schedule.
fn previous(vm: &mut RedstoneVM, budget: u32, expired: bool) -> u32 {
    let mut done = 0;
    while done < budget {
        let chunk = (budget - done).min(32);
        let steps = vm.settle(chunk);
        done += steps;
        if steps < chunk || expired {
            break;
        }
    }
    done
}

fn ports(vm: &RedstoneVM) -> Vec<(u32, u32, u32)> {
    vm.active
        .iter()
        .filter(|&&id| {
            matches!(
                vm.get(id).block,
                BlockType::Port(PortMode::Input | PortMode::Bidirectional)
            )
        })
        .map(|&id| vm.pos(id))
        .collect()
}

fn step_pair(
    actual: &mut RedstoneVM,
    expected: &mut RedstoneVM,
    inputs: &[(u32, u32, u32)],
    case: u32,
    batch: usize,
) {
    if batch.is_multiple_of(3) {
        actual.new_tick();
        expected.new_tick();
    }
    for (p, &(x, y, z)) in inputs.iter().enumerate() {
        let level = match (p + batch + case as usize) % 4 {
            0 => 15,
            1 => 8,
            _ => 0,
        };
        actual.set_port_input(x, y, z, level);
        expected.set_port_input(x, y, z, level);
    }
    let budgets = [0, 1, 2, 31, 32, 33, 65, 96, u32::MAX];
    let budget = budgets[(batch + case as usize) % budgets.len()];
    let expired = budget == u32::MAX || batch.is_multiple_of(4);
    let deadline = if expired {
        Instant::now()
    } else {
        Instant::now() + Duration::from_secs(30)
    };
    assert_eq!(
        actual.settle_until(budget, deadline),
        previous(expected, budget, expired),
        "case {case}, batch {batch}"
    );
    assert_eq!(actual.tick, expected.tick);
    assert_eq!(actual.quiet, expected.quiet);
    assert_eq!(actual.rng, expected.rng);
    assert_eq!(actual.alu_changes, expected.alu_changes);
    assert_eq!(actual.dirty, expected.dirty);
    assert_eq!(actual.unstable, expected.unstable);
    assert_eq!(actual.dirty_readers, expected.dirty_readers);
}

#[test]
fn shared_schedule_matches_old_native_inventory_step_loop() {
    for case in 0..72 {
        let mut expected = inventory_fixture(case);
        let mut actual = expected.clone();
        let inputs = ports(&expected);
        for batch in 0..24 {
            step_pair(&mut actual, &mut expected, &inputs, case, batch);
            let mut observed = Vec::new();
            let mut reference = Vec::new();
            full_state(&mut observed, &actual);
            full_state(&mut reference, &expected);
            assert_eq!(observed, reference, "case {case}, batch {batch}");
        }
    }
}

#[test]
fn shared_schedule_matches_old_native_nested_step_loop() {
    for case in 0..60 {
        let mut expected = nested_fixture(case);
        let mut actual = expected.clone();
        let inputs = ports(&expected);
        for batch in 0..24 {
            step_pair(&mut actual, &mut expected, &inputs, case, batch);
            assert_nested_native(&mut actual, &mut expected);
        }
    }
}
