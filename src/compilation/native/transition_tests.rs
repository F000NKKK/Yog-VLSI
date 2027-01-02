use super::{mask_of, YsTableInputMask, YsTableTransition, ON};

fn original_mask(levels: &[u8]) -> Option<u32> {
    let mut mask = 0;
    for (index, &level) in levels.iter().enumerate() {
        match level {
            0 => {}
            ON => mask |= 1 << index,
            _ => return None,
        }
    }
    Some(mask)
}

#[test]
fn binary_masks_match_all_compiled_input_widths_and_analog_rejections() {
    assert_eq!(YsTableInputMask::k_MaximumInputs, 12);
    for width in 0..=12 {
        let mut levels = vec![0; width];
        for bits in 0..1u32 << width {
            for (index, level) in levels.iter_mut().enumerate() {
                *level = if bits & (1 << index) != 0 { ON } else { 0 };
            }
            assert_eq!(mask_of(&levels), Some(bits));
            assert_eq!(mask_of(&levels), original_mask(&levels));
            for index in 0..width {
                let prior = levels[index];
                levels[index] = 1 + (bits % 14) as u8;
                assert_eq!(mask_of(&levels), None);
                levels[index] = prior;
            }
        }
        for index in 0..width {
            for level in 0..=u8::MAX {
                levels[index] = level;
                assert_eq!(mask_of(&levels), original_mask(&levels));
            }
            levels[index] = 0;
        }
    }
    assert_eq!(mask_of(&[0; 13]), None);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Outcome {
    Stepping,
    Recheck(u32),
    Complete(u32),
    Continue { steps: u32, progress: u32 },
}

fn original_transition(
    mask: u32,
    moving: Option<(u32, u32)>,
    state_mask: u32,
    total: u32,
    budget: u32,
    touched: bool,
) -> Outcome {
    let done = match moving {
        Some((mm, k)) if mm == mask => k,
        Some(_) => return Outcome::Stepping,
        None if touched && mask == state_mask && total == 0 => {
            return Outcome::Recheck(u32::from(budget != 0));
        }
        None => 0,
    };
    let left = total - done;
    if left <= budget {
        Outcome::Complete(left)
    } else {
        Outcome::Continue {
            steps: budget,
            progress: done + budget,
        }
    }
}

fn generated_transition(
    mask: u32,
    moving: Option<(u32, u32)>,
    state_mask: u32,
    total: u32,
    budget: u32,
    touched: bool,
) -> Outcome {
    let (moving_mask, done) = moving.map_or((-1, 0), |(mask, done)| (mask as i32, done as i32));
    let mut transition = YsTableTransition::new();
    transition.ys_Advance(
        mask as i32,
        moving_mask,
        state_mask as i32,
        total as i32,
        done,
        i32::try_from(budget).unwrap_or(i32::MAX),
        touched,
    );
    match transition.ys_Action() {
        YsTableTransition::k_StepRedstone => Outcome::Stepping,
        YsTableTransition::k_Complete => Outcome::Complete(transition.ys_Steps() as u32),
        YsTableTransition::k_Continue => Outcome::Continue {
            steps: transition.ys_Steps() as u32,
            progress: transition.ys_Progress() as u32,
        },
        YsTableTransition::k_Recheck => Outcome::Recheck(transition.ys_Steps() as u32),
        _ => unreachable!(),
    }
}

#[test]
fn transition_matches_original_budget_and_fallback_rules() {
    for total in (0..=64).chain([1024]) {
        for done in 0..=total {
            for budget in [0, 1, 3, 32, 64, 1024, u32::MAX] {
                for mask in [0, 1, 4095] {
                    for state in [0, mask] {
                        for moving in [None, Some((mask, done)), Some((mask ^ 1, done))] {
                            for touched in [false, true] {
                                assert_eq!(
                                    generated_transition(
                                        mask, moving, state, total, budget, touched
                                    ),
                                    original_transition(
                                        mask, moving, state, total, budget, touched
                                    )
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "local timing, not a CI assertion"]
fn compare_compiled_table_decisions() {
    use std::{hint::black_box, time::Instant};
    let mut cases = Vec::new();
    for total in 0..=64 {
        for done in 0..=total {
            for budget in [0, 1, 3, 32, 64, 1024, u32::MAX] {
                for moving in [None, Some((5, done)), Some((4, done))] {
                    cases.push((5, moving, 5, total, budget, done % 2 == 0));
                }
            }
        }
    }
    let mut old_times = Vec::new();
    let mut new_times = Vec::new();
    for sample in 0..5 {
        for native in [sample % 2 != 0, sample % 2 == 0] {
            let start = Instant::now();
            let operation = if native {
                generated_transition
            } else {
                original_transition
            };
            for _ in 0..128 {
                for &(m, moving, state, total, budget, touched) in black_box(&cases) {
                    black_box(operation(m, moving, state, total, budget, touched));
                }
            }
            let ns = start.elapsed().as_secs_f64() * 1e9 / (128 * cases.len()) as f64;
            if native {
                new_times.push(ns);
            } else {
                old_times.push(ns);
            }
        }
    }
    old_times.sort_by(f64::total_cmp);
    new_times.sort_by(f64::total_cmp);
    println!(
        "{} cases: original {:.3} ns/decision; generated {:.3} ns/decision",
        cases.len(),
        old_times[2],
        new_times[2]
    );
}

#[test]
#[ignore = "local timing, not a CI assertion"]
fn compare_binary_input_decoding() {
    use std::{hint::black_box, time::Instant};

    let mut cases = Vec::new();
    for width in [4usize, 8, 12] {
        for mask in 0..(1usize << width) {
            let mut levels = vec![0; width];
            for (index, value) in levels.iter_mut().enumerate() {
                *value = if mask & (1 << index) != 0 { ON } else { 0 };
            }
            if mask % 7 == 0 {
                levels[mask % width] = 7;
            }
            cases.push(levels);
        }
    }
    let mut old_times = Vec::new();
    let mut new_times = Vec::new();
    for sample in 0..5 {
        for native in [sample % 2 != 0, sample % 2 == 0] {
            let start = Instant::now();
            let operation = if native { mask_of } else { original_mask };
            for _ in 0..512 {
                for levels in black_box(&cases) {
                    black_box(operation(black_box(levels)));
                }
            }
            let ns = start.elapsed().as_secs_f64() * 1e9 / (512 * cases.len()) as f64;
            if native {
                new_times.push(ns);
            } else {
                old_times.push(ns);
            }
        }
    }
    old_times.sort_by(f64::total_cmp);
    new_times.sort_by(f64::total_cmp);
    println!(
        "{} masks: original {:.3} ns/mask; generated {:.3} ns/mask",
        cases.len(),
        old_times[2],
        new_times[2]
    );
}
