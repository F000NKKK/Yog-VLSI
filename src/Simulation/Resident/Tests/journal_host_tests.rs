use super::batch_host;
use super::checkpoint::{inventory_checkpoint, output_ports};
use super::inventory_fixture;
use crate::vm::{BlockType, PortMode, RedstoneVM};
use yog_script_native::YsResidentJournal;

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
fn confirmed_journal_replay_matches_native_authority_and_detects_one_bad_reply() {
    let budgets = [0, 1, 2, 4, 8, 32];
    for case in 0..72 {
        let mut expected = inventory_fixture(case);
        let mut native = expected.clone();
        let inputs: Vec<_> = expected
            .active
            .iter()
            .copied()
            .filter(|&i| {
                matches!(
                    expected.get(i).block,
                    BlockType::Port(PortMode::Input | PortMode::Bidirectional)
                )
            })
            .collect();
        let mut journal = YsResidentJournal::new(u64::MAX, u32::MAX);
        for group in 0..6 {
            let mismatch = (case as usize + group).is_multiple_of(3);
            let mut final_steps = 0;
            for batch in 0..6 {
                let budget = budgets[(case as usize + group + batch) % budgets.len()];
                let tick = batch.is_multiple_of(3);
                let mut updates = Vec::new();
                for &index in &inputs {
                    updates.extend([
                        index as i32,
                        (index as i32 + group as i32 + batch as i32) & 15,
                    ]);
                }
                if batch.is_multiple_of(2) {
                    updates.push(99);
                }
                let mut reply = reference(&mut expected, &updates, budget, tick);
                final_steps = reply[0];
                if mismatch && batch == 2 {
                    reply.push(99);
                }
                journal.ys_Record(updates, budget, tick, reply);
            }
            let report = batch_host::replay(&mut journal, &mut native);
            assert_eq!(report.ys_Matched(), !mismatch, "case {case}, group {group}");
            assert!(report.ys_HasLastSteps());
            assert_eq!(report.ys_LastSteps(), final_steps);
            assert_eq!(
                inventory_checkpoint(&native),
                inventory_checkpoint(&expected)
            );
            assert_eq!(native.tick, expected.tick);
            assert_eq!(native.rng, expected.rng);
            assert_eq!(native.active, expected.active);
            assert_eq!(journal.ys_Count(), 0);
            assert_eq!(journal.ys_Words(), 0);
        }
    }
}
