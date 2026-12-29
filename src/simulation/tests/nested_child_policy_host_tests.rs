use crate::vm::NestedAlu;
use crate::vm::resident::{assert_nested_native, nested_fixture};
use crate::vm::settled_sample::SettledSample;
use std::cell::RefCell;
use yog_script_native::YsNestedChildStepPolicy;

/// The previous native child loop, including the pre-step sample and the
/// deferred publication of every child's output.
pub(super) fn previous(alu: &mut NestedAlu) -> Vec<usize> {
    let mut stepped = Vec::new();
    for (ci, (c, srcs)) in alu.chips.iter_mut().zip(&alu.board.chip_ins).enumerate() {
        if !alu.pending[ci] {
            continue;
        }
        alu.pending[ci] = false;
        alu.scratch.clear();
        alu.scratch
            .extend(srcs.iter().map(|&s| s.map_or(0, |i| alu.levels[i])));
        if c.settled_on.sample() == Some(&alu.scratch[..]) {
            continue;
        }
        for (k, &level) in alu.scratch.iter().enumerate() {
            c.sim.set_input_at(k, level);
        }
        if c.left == 0 {
            alu.pending[ci] = true;
            continue;
        }
        let used = c.sim.settle(c.left);
        let settled = used < c.left;
        c.left -= used;
        c.settled_on = SettledSample::from_legacy(settled.then(|| alu.scratch.clone()));
        if !settled {
            alu.pending[ci] = true;
        }
        stepped.push(ci);
    }
    stepped
}

fn prepare(alu: &mut NestedAlu, case: u32, batch: usize) {
    for (k, level) in alu.levels.iter_mut().enumerate() {
        *level = ((k + batch + case as usize) % 16) as u8;
    }
    for (ci, c) in alu.chips.iter_mut().enumerate() {
        alu.pending[ci] = !(ci + batch).is_multiple_of(5);
        c.left = [0, 1, 2, 4, 17, 32][(ci + batch) % 6].min(c.budget);
        // Exercise both an existing exactly matching cache and no cache.
        if (ci + batch).is_multiple_of(3) {
            c.settled_on = SettledSample::from_legacy(Some(
                alu.board.chip_ins[ci]
                    .iter()
                    .map(|&s| s.map_or(0, |i| alu.levels[i]))
                    .collect(),
            ));
        } else if (ci + batch) % 3 == 1 {
            c.settled_on = SettledSample::default();
        }
    }
}

#[test]
fn actual_child_loop_matches_previous_native_sampling_and_budget_decisions() {
    for case in 0..60 {
        let mut actual = nested_fixture(case);
        let mut expected = actual.clone();
        for batch in 0..24 {
            for (&id, a) in actual.nested.iter_mut() {
                let b = expected.nested.get_mut(&id).unwrap();
                prepare(a, case, batch);
                prepare(b, case, batch);
                let before = a.levels.clone();
                let stepped = a.step_chips();
                assert_eq!(stepped, previous(b));
                a.recycle_steps(stepped);
                assert_eq!(a.levels, before, "output publication must remain deferred");
                assert_eq!(a.levels, b.levels);
                assert_eq!(a.pending, b.pending);
                assert_eq!(a.scratch, b.scratch);
                for (ac, bc) in a.chips.iter().zip(&b.chips) {
                    assert_eq!(ac.left, bc.left);
                    assert_eq!(ac.settled_on.sample(), bc.settled_on.sample());
                }
            }
            assert_nested_native(&mut actual, &mut expected);
        }
    }
}

#[test]
fn child_policy_preserves_failure_order_and_early_pending_clear() {
    let policy = YsNestedChildStepPolicy::new();
    let trace = RefCell::new(Vec::new());
    let pending = std::cell::Cell::new(true);
    let fail = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        policy.ys_Run(
            true,
            1,
            || {
                pending.set(false);
                trace.borrow_mut().push(1);
                false
            },
            || {
                trace.borrow_mut().push(2);
                panic!("host apply rejected by unwind");
            },
            |_| {
                trace.borrow_mut().push(3);
                0
            },
        )
    }));
    assert!(fail.is_err());
    assert!(!pending.get());
    assert_eq!(*trace.borrow(), [1, 2]);
    trace.borrow_mut().clear();
    let r = policy.ys_Run(
        true,
        0,
        || {
            trace.borrow_mut().push(1);
            false
        },
        || {
            trace.borrow_mut().push(2);
            true
        },
        |_| {
            trace.borrow_mut().push(3);
            0
        },
    );
    assert!(r.ys_Success() && r.ys_Pending() && !r.ys_Stepped());
    assert_eq!(*trace.borrow(), [1, 2]);
}

/// A real quiet leaf with a nonempty input sample. Repeating the same inputs
/// causes ChipSim's actual stepped backend to return zero, isolating the
/// child-loop publication list and settled-sample ownership costs.
pub(super) fn warmed_leaf() -> NestedAlu {
    use crate::compile::ChipSim;
    use crate::vm::{BlockType, FACES, NestedChip, NestedPin, NestedPort, PortMode, RedstoneVM};

    let mut vm = RedstoneVM::new(8);
    vm.set_block(0, 0, 0, BlockType::Port(PortMode::Input));
    vm.set_block(1, 0, 0, BlockType::Port(PortMode::Output));
    assert!(vm.settle(16) < 16);
    assert!(vm.quiet);
    let chip = NestedChip {
        slot: 0,
        ports: vec![
            NestedPort {
                label: "IN".into(),
                x: 0,
                y: 0,
                z: 0,
                mode: PortMode::Input,
            },
            NestedPort {
                label: "OUT".into(),
                x: 1,
                y: 0,
                z: 0,
                mode: PortMode::Output,
            },
        ],
        budget: 16,
        sim: ChipSim::new(vm, vec![(0, 0, 0)], vec![(1, 0, 0)], None),
        left: 16,
        settled_on: SettledSample::default(),
    };
    let pin = |label: &str| NestedPin::Chip {
        slot: 0,
        label: label.to_owned(),
    };
    let wires = vec![
        (NestedPin::In(0), pin("IN")),
        (pin("OUT"), NestedPin::Out(1)),
    ];
    let mut alu = NestedAlu::new(vec![chip], wires);
    alu.run([0; FACES], [false; FACES]);
    assert!(alu.stable);
    assert_eq!(alu.chips[0].settled_on.sample(), Some([0u8].as_slice()));
    assert_eq!(alu.chips[0].left, 16);
    assert!(alu.stepped_scratch.is_empty() && alu.stepped_scratch.capacity() > 0);
    alu
}

#[test]
fn settled_input_cache_distinguishes_empty_valid_and_retired_storage() {
    let mut cache = SettledSample::default();
    assert!(cache.sample().is_none());
    cache.remember(&[]);
    assert_eq!(cache.sample(), Some(&[] as &[u8]));
    cache.remember(&[1, 2, 255]);
    let pointer = cache.sample().unwrap().as_ptr();
    let capacity = cache.capacity();
    cache.invalidate();
    assert!(cache.sample().is_none());
    assert_eq!(cache.capacity(), capacity);
    let invalid_clone = cache.clone();
    assert!(invalid_clone.sample().is_none());
    assert_eq!(invalid_clone.capacity(), 0);
    cache.remember(&[9]);
    assert_eq!(cache.sample(), Some([9u8].as_slice()));
    assert_eq!(cache.sample().unwrap().as_ptr(), pointer);
    cache.remember(&[]);
    assert_eq!(cache.sample(), Some(&[] as &[u8]));
    assert_eq!(cache.capacity(), capacity);
    cache.remember(&[3, 5, 7]);
    let cloned = cache.clone();
    cache.invalidate();
    assert_eq!(cloned.sample(), Some([3u8, 5, 7].as_slice()));
    assert!(cache.sample().is_none());
}

#[test]
fn warmed_real_child_reuses_publication_and_sample_buffers() {
    use super::countdown_host_tests::measured;
    use std::hint::black_box;

    const RUNS: usize = 4096;
    let mut actual = warmed_leaf();
    let mut old = actual.clone();
    let stepped_pointer = actual.stepped_scratch.as_ptr();
    let stepped_capacity = actual.stepped_scratch.capacity();
    let sample_pointer = actual.chips[0].settled_on.sample().unwrap().as_ptr();
    let sample_capacity = actual.chips[0].settled_on.capacity();

    let old_count = measured(|| {
        for _ in 0..RUNS {
            old.pending[0] = true;
            old.chips[0].settled_on = SettledSample::from_legacy(None);
            let stepped = previous(black_box(&mut old));
            assert_eq!(stepped, [0]);
            assert_eq!(old.chips[0].left, 16);
            assert_eq!(old.chips[0].settled_on.sample(), Some([0u8].as_slice()));
            black_box(&stepped);
        }
    });
    let count = measured(|| {
        for _ in 0..RUNS {
            actual.pending[0] = true;
            actual.chips[0].settled_on.invalidate();
            let stepped = black_box(&mut actual).step_chips();
            assert_eq!(stepped, [0]);
            assert_eq!(stepped.as_ptr(), stepped_pointer);
            assert_eq!(stepped.capacity(), stepped_capacity);
            assert_eq!(actual.chips[0].left, 16);
            let sample = &actual.chips[0].settled_on;
            assert_eq!(sample.sample(), Some([0u8].as_slice()));
            assert_eq!(sample.sample().unwrap().as_ptr(), sample_pointer);
            assert_eq!(sample.capacity(), sample_capacity);
            actual.recycle_steps(stepped);
        }
    });
    assert_eq!(old_count, RUNS * 2);
    assert_eq!(count, 0);
    assert!(actual.stepped_scratch.is_empty());
    assert_eq!(actual.clone().stepped_scratch.capacity(), 0);
    assert_eq!(actual.pending, old.pending);
    assert_eq!(actual.levels, old.levels);
    assert_eq!(
        actual.chips[0].settled_on.sample(),
        old.chips[0].settled_on.sample()
    );
    eprintln!("{RUNS} warmed real leaf runs: {old_count} -> {count} allocations/reallocations");
}

#[test]
fn actual_child_preserves_cache_on_skip_and_retires_it_only_after_unsettled_step() {
    let mut alu = warmed_leaf();
    let pointer = alu.chips[0].settled_on.sample().unwrap().as_ptr();
    let capacity = alu.chips[0].settled_on.capacity();

    // Matching cache wins even with no budget.
    alu.pending[0] = true;
    alu.chips[0].left = 0;
    let stepped = alu.step_chips();
    assert!(stepped.is_empty());
    assert!(!alu.pending[0]);
    assert_eq!(alu.chips[0].settled_on.sample(), Some([0u8].as_slice()));
    assert_eq!(alu.chips[0].settled_on.sample().unwrap().as_ptr(), pointer);
    alu.recycle_steps(stepped);

    // Nonmatching inputs are written but not advanced when budget is zero.
    alu.levels[0] = 1;
    alu.pending[0] = true;
    let stepped = alu.step_chips();
    assert!(stepped.is_empty());
    assert!(alu.pending[0]);
    assert_eq!(alu.chips[0].settled_on.sample(), Some([0u8].as_slice()));
    assert_eq!(alu.chips[0].settled_on.sample().unwrap().as_ptr(), pointer);
    alu.recycle_steps(stepped);

    // One step exhausts the independent budget, invalidating the old
    // sample even if the child has reached a stable electrical state.
    alu.chips[0].left = 1;
    let stepped = alu.step_chips();
    assert_eq!(stepped, [0]);
    assert!(alu.pending[0]);
    assert!(alu.chips[0].settled_on.sample().is_none());
    assert_eq!(alu.chips[0].settled_on.capacity(), capacity);
    alu.recycle_steps(stepped);

    alu.chips[0].left = alu.chips[0].budget;
    let stepped = alu.step_chips();
    assert_eq!(stepped, [0]);
    assert!(!alu.pending[0]);
    assert_eq!(alu.chips[0].settled_on.sample(), Some([1u8].as_slice()));
    assert_eq!(alu.chips[0].settled_on.sample().unwrap().as_ptr(), pointer);
    alu.recycle_steps(stepped);
}

#[test]
fn child_batch_preserves_zip_truncation_and_deferred_publication() {
    for groups in [0, 1, 2, 3, 4] {
        let mut actual = warmed_leaf();
        let chip = actual.chips[0].clone();
        let input = actual.board.chip_ins[0].clone();
        actual.chips.extend([chip.clone(), chip]);
        actual.board.chip_ins = vec![input; groups];
        actual.pending = vec![true; 3];
        for child in &mut actual.chips {
            child.settled_on.invalidate();
        }
        let mut expected = actual.clone();
        let levels = actual.levels.clone();
        let stepped = actual.step_chips();
        assert_eq!(stepped, previous(&mut expected));
        assert_eq!(stepped, (0..groups.min(3)).collect::<Vec<_>>());
        assert_eq!(actual.pending, expected.pending);
        assert_eq!(actual.levels, levels);
        assert_eq!(actual.scratch, expected.scratch);
        for (a, b) in actual.chips.iter().zip(&expected.chips) {
            assert_eq!(a.left, b.left);
            assert_eq!(a.settled_on.sample(), b.settled_on.sample());
        }
        actual.recycle_steps(stepped);
    }
}

#[test]
fn generated_child_batch_commits_only_successful_attempts_in_order() {
    use yog_script_native::{YsNestedChildBatch, YsNestedChildOutcome};
    // Trace fields: child and operation (attempt, pending, budget, remember,
    // invalidate, append). Distinct child results cover all three branches.
    let complete = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (1, 2),
        (1, 3),
        (1, 5),
        (2, 0),
        (2, 1),
        (2, 2),
        (2, 4),
        (2, 5),
        (3, 0),
    ];
    // Child 3 rejects; child 4 is never attempted.
    for failure in 0..=complete.len() {
        let trace = RefCell::new(Vec::new());
        let mark = |child, phase| {
            let mut trace = trace.borrow_mut();
            if trace.len() == failure {
                panic!("injected callback failure");
            }
            trace.push((child, phase));
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            YsNestedChildBatch::new().ys_Run(
                5,
                5,
                |child| {
                    mark(child, 0);
                    match child {
                        0 => YsNestedChildOutcome::new(true, false, true, false, 0),
                        1 => YsNestedChildOutcome::new(true, true, false, true, 17),
                        2 => YsNestedChildOutcome::new(true, true, true, false, 0),
                        3 => YsNestedChildOutcome::new(false, true, true, true, -1),
                        _ => panic!("a later child was attempted after rejection"),
                    }
                },
                |child, pending| {
                    mark(child, 1);
                    assert_eq!(pending, child != 1);
                },
                |child, left| {
                    mark(child, 2);
                    assert_eq!(left, if child == 1 { 17 } else { 0 });
                },
                |child| mark(child, 3),
                |child| mark(child, 4),
                |child| mark(child, 5),
            )
        }));
        assert_eq!(*trace.borrow(), complete[..failure]);
        if failure == complete.len() {
            assert!(matches!(result, Ok(false)));
        } else {
            assert!(result.is_err());
        }
    }
    let trace = RefCell::new(Vec::new());
    let result = YsNestedChildBatch::new().ys_Run(
        5,
        2,
        |child| {
            trace.borrow_mut().push((child, 0));
            YsNestedChildOutcome::new(true, false, false, false, 0)
        },
        |child, _| trace.borrow_mut().push((child, 1)),
        |_, _| panic!("unstepped child committed a budget"),
        |_| panic!("unstepped child remembered a sample"),
        |_| panic!("unstepped child invalidated a sample"),
        |_| panic!("unstepped child was published"),
    );
    assert!(result);
    assert_eq!(*trace.borrow(), [(0, 0), (0, 1), (1, 0), (1, 1)]);
}

#[test]
fn child_batch_native_sampling_failure_preserves_completed_prefix() {
    let mut actual = warmed_leaf();
    let chip = actual.chips[0].clone();
    let input = actual.board.chip_ins[0].clone();
    actual.chips.extend([chip.clone(), chip]);
    actual.board.chip_ins = vec![input.clone(), vec![Some(actual.levels.len())], input];
    actual.pending = vec![true; 3];
    for child in &mut actual.chips {
        child.settled_on.invalidate();
    }
    let before = actual.levels.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| actual.step_chips()));
    assert!(result.is_err());
    assert_eq!(actual.pending, [false, false, true]);
    assert_eq!(actual.chips[0].settled_on.sample(), Some([0u8].as_slice()));
    assert!(actual.chips[1].settled_on.sample().is_none());
    assert!(actual.chips[2].settled_on.sample().is_none());
    assert_eq!(actual.levels, before);
    assert_eq!(actual.stepped_scratch.capacity(), 0);
}
