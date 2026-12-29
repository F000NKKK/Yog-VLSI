use super::countdown_host_tests::previous_count_down;
use super::inventory_snapshots::full_state;
use crate::vm::resident::{assert_nested_native, inventory_fixture, nested_fixture};
use crate::vm::{BlockType, Facing, PortMode, RedstoneVM};

/// The pre-migration native loop, retaining the exact capture and skip order.
fn previous(
    vm: &mut RedstoneVM,
    budget: u32,
    mut after: Option<&mut dyn FnMut(&RedstoneVM)>,
) -> u32 {
    if vm.quiet {
        return 0;
    }
    let (mut before, mut before_untimed) = vm.state_parts();
    let mut n = 0;
    while n < budget {
        n += 1;
        vm.step();
        if let Some(f) = after.as_mut() {
            f(vm);
        }
        let (now, untimed) = vm.state_parts();
        if now == before {
            vm.quiet = vm.nested.values().all(|a| a.stable);
            return n;
        }
        before = now;
        if after.is_none() && untimed == before_untimed && vm.idle_but_timers() {
            let k = vm.min_timer().saturating_sub(1).min(budget - n);
            if k > 0 {
                previous_count_down(vm, k);
                n += k;
                before = vm.state_parts().0;
            }
        }
        before_untimed = untimed;
    }
    budget
}

fn assert_state(actual: &RedstoneVM, expected: &RedstoneVM) {
    assert_eq!(actual.tick, expected.tick);
    assert_eq!(actual.quiet, expected.quiet);
    assert_eq!(actual.rng, expected.rng);
    assert_eq!(actual.alu_changes, expected.alu_changes);
    assert_eq!(actual.dirty, expected.dirty);
    assert_eq!(actual.unstable, expected.unstable);
    assert_eq!(actual.dirty_readers, expected.dirty_readers);
    let mut observed = Vec::new();
    let mut reference = Vec::new();
    full_state(&mut observed, actual);
    full_state(&mut reference, expected);
    assert_eq!(observed, reference);
}

fn settle_pair(actual: &mut RedstoneVM, expected: &mut RedstoneVM, budget: u32, traced: bool) {
    if traced {
        let mut observed = Vec::new();
        let mut reference = Vec::new();
        let actual_steps = actual.settle_traced(budget, &mut |vm| {
            observed.push((vm.tick, vm.state_parts(), vm.rng, vm.quiet));
        });
        let expected_steps = previous(
            expected,
            budget,
            Some(&mut |vm| {
                reference.push((vm.tick, vm.state_parts(), vm.rng, vm.quiet));
            }),
        );
        assert_eq!(actual_steps, expected_steps);
        assert_eq!(observed, reference);
    } else {
        assert_eq!(actual.settle(budget), previous(expected, budget, None));
    }
    assert_state(actual, expected);
}

fn run_cases(count: u32, fixture: fn(u32) -> RedstoneVM, nested: bool) {
    for case in 0..count {
        let mut expected = fixture(case);
        let mut actual = expected.clone();
        let inputs: Vec<_> = expected
            .active
            .iter()
            .filter(|&&id| {
                matches!(
                    expected.get(id).block,
                    BlockType::Port(PortMode::Input | PortMode::Bidirectional)
                )
            })
            .map(|&id| expected.pos(id))
            .collect();
        for batch in 0..24 {
            if batch % 3 == 0 {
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
            let budgets = [0, 1, 2, 8, 31, 32, 33, 65, 96];
            let budget = budgets[(batch + case as usize) % budgets.len()];
            settle_pair(&mut actual, &mut expected, budget, batch % 2 == 0);
            if nested {
                assert_nested_native(&mut actual, &mut expected);
            }
        }
    }
}

#[test]
fn authored_settle_matches_native_inventory_oracle_with_traces() {
    run_cases(72, inventory_fixture, false);
}

#[test]
fn authored_settle_matches_outer_native_nested_oracle_with_traces() {
    run_cases(60, nested_fixture, true);
}

#[test]
fn authored_settle_preserves_timer_skip_and_traced_step_order() {
    for timer in [0, 1, 2, 3, 10, 64, 255] {
        for budget in [0, 1, 2, 3, 15, 254, 255, 256, u32::MAX] {
            for traced in [false, true] {
                let mut expected = RedstoneVM::new(8);
                expected.set_block(
                    1,
                    1,
                    1,
                    BlockType::Button {
                        pressed: true,
                        attach: Facing::Down,
                    },
                );
                let id = expected.idx(1, 1, 1);
                expected.get_mut(id).timer = timer;
                let mut actual = expected.clone();
                settle_pair(&mut actual, &mut expected, budget, traced);
            }
        }
    }
}
