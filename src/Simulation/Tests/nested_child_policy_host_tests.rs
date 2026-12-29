use crate::vm::NestedAlu;
use crate::vm::resident::{assert_nested_native, nested_fixture};
use std::cell::RefCell;
use yog_script_native::YsNestedChildStepPolicy;

/// The previous native child loop, including the pre-step sample and the
/// deferred publication of every child's output.
fn previous(alu: &mut NestedAlu) -> Vec<usize> {
    let mut stepped = Vec::new();
    for (ci, (c, srcs)) in alu.chips.iter_mut().zip(&alu.board.chip_ins).enumerate() {
        if !alu.pending[ci] {
            continue;
        }
        alu.pending[ci] = false;
        alu.scratch.clear();
        alu.scratch
            .extend(srcs.iter().map(|&s| s.map_or(0, |i| alu.levels[i])));
        if c.settled_on.as_deref() == Some(&alu.scratch[..]) {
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
        c.settled_on = settled.then(|| alu.scratch.clone());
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
            c.settled_on = Some(
                alu.board.chip_ins[ci]
                    .iter()
                    .map(|&s| s.map_or(0, |i| alu.levels[i]))
                    .collect(),
            );
        } else if (ci + batch) % 3 == 1 {
            c.settled_on = None;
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
                assert_eq!(a.step_chips(), previous(b));
                assert_eq!(a.levels, before, "output publication must remain deferred");
                assert_eq!(a.levels, b.levels);
                assert_eq!(a.pending, b.pending);
                assert_eq!(a.scratch, b.scratch);
                for (ac, bc) in a.chips.iter().zip(&b.chips) {
                    assert_eq!(ac.left, bc.left);
                    assert_eq!(ac.settled_on, bc.settled_on);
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
