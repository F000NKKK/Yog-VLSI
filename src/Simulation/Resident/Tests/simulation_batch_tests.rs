use std::cell::RefCell;

use super::batch_host;
use super::checkpoint::{inventory_checkpoint, output_ports};
use super::inventory_fixture;
use crate::vm::{BlockType, PortMode, RedstoneVM};
use yog_script_native::YsSimulationBatch;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Begin,
    Input(i32, i32),
    Settle(u32),
}

#[test]
fn owns_reply_and_replays_exact_wire_words() {
    for tick in [false, true] {
        for budget in [0, 1, 0x80000000, u32::MAX] {
            for length in 0..=7 {
                let updates = [i32::MIN, 255, -1, 16, 3, 0, 99][..length].to_vec();
                let batch = YsSimulationBatch::new(updates.clone(), budget, tick);
                assert_eq!(batch.ys_WordCount(), length as i32);
                assert_eq!(batch.ys_Budget(), budget);
                assert_eq!(batch.ys_NewTick(), tick);
                let events = RefCell::new(Vec::new());
                let mut reply = vec![budget as i32, 1];
                let address = reply.as_ptr();
                let actual = batch.ys_Apply(
                    || events.borrow_mut().push(Event::Begin),
                    |index, level| events.borrow_mut().push(Event::Input(index, level)),
                    |budget| {
                        events.borrow_mut().push(Event::Settle(budget));
                        std::mem::take(&mut reply)
                    },
                );
                let mut expected = Vec::new();
                if tick {
                    expected.push(Event::Begin);
                }
                expected.extend(
                    updates
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&[index, level]| Event::Input(index, level)),
                );
                expected.push(Event::Settle(budget));
                assert_eq!(events.into_inner(), expected);
                assert_eq!(actual.as_ptr(), address);
                assert_eq!(actual, [budget as i32, 1]);
            }
        }
    }
}

/// The former native batch is preserved only as an independent test oracle.
fn reference(native: &mut RedstoneVM, updates: &[i32], budget: u32, tick: bool) -> Vec<i32> {
    if tick {
        native.new_tick();
    }
    for &[index, power] in updates.as_chunks::<2>().0 {
        let (x, y, z) = native.pos(index as u32);
        native.set_port_input(x, y, z, power as u8);
    }
    let steps = native.settle(budget);
    let mut result = vec![steps as i32, i32::from(native.quiet)];
    for (index, power) in output_ports(native) {
        result.extend([index as i32, i32::from(power)]);
    }
    result
}

#[test]
fn native_authority_matches_previous_batch_for_inventory_and_cables() {
    let budgets = [0, 1, 2, 4, 8, 32];
    for case in 0..72 {
        let mut old = inventory_fixture(case);
        let mut new = old.clone();
        let inputs: Vec<_> = old
            .active
            .iter()
            .copied()
            .filter(|&i| {
                matches!(
                    old.get(i).block,
                    BlockType::Port(PortMode::Input | PortMode::Bidirectional)
                )
            })
            .collect();
        for iteration in 0..36 {
            let budget = budgets[(case as usize + iteration) % budgets.len()];
            let tick = iteration % 3 == 0;
            let mut updates = Vec::new();
            if iteration % 2 == 0 {
                for &index in &inputs {
                    updates.extend([index as i32, (index as i32 + iteration as i32) & 15]);
                }
            }
            if iteration % 5 == 0 {
                updates.push(99); // ignored incomplete pair
            }
            let expected = reference(&mut old, &updates, budget, tick);
            let batch = YsSimulationBatch::new(updates, budget, tick);
            assert_eq!(
                batch_host::apply(&batch, &mut new),
                expected,
                "case {case}, frame {iteration}"
            );
            assert_eq!(
                inventory_checkpoint(&new),
                inventory_checkpoint(&old),
                "checkpoint {case}/{iteration}"
            );
            assert_eq!(new.tick, old.tick);
            assert_eq!(new.rng, old.rng);
            assert_eq!(new.active, old.active);
            for &index in &old.active {
                let left = new.get(index);
                let right = old.get(index);
                assert_eq!(
                    (
                        left.block,
                        left.power,
                        left.strong,
                        left.weak,
                        left.timer,
                        left.port_in,
                        left.watched,
                        left.points
                    ),
                    (
                        right.block,
                        right.power,
                        right.strong,
                        right.weak,
                        right.timer,
                        right.port_in,
                        right.watched,
                        right.points
                    ),
                    "cell {case}/{iteration}/{index}"
                );
            }
            assert_eq!(new.inventories, old.inventories);
            assert_eq!(new.analog_levels, old.analog_levels);
        }
    }
}
