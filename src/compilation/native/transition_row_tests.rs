use super::*;
use std::mem::size_of;
use yog_script_native::{YsTableMove, YsTableTransitionLayout};

// A test-only copy of the previous row representation.
struct LegacyMove {
    next: usize,
    steps: u32,
    output_start: usize,
}

#[test]
fn transition_rows_preserve_all_state_mask_pairs_and_wide_offsets() {
    for bits in 0..=12 {
        let width = 1usize << bits;
        let states = MAX_TRANSITIONS / width;
        let mut rows = TransitionRows::new(width);
        let mut offset = 1usize << 32;
        for state in 0..states {
            rows.reserve_row();
            for mask in 0..width {
                let next = (state + mask) % states;
                let steps = ((state ^ mask) % MAX_STEPS as usize) as u32;
                rows.push(next, steps, offset);
                offset += steps as usize * 7;
            }
        }
        assert_eq!(rows.entries().len(), MAX_TRANSITIONS);
        assert_eq!(
            YsTableTransitionLayout::new(width as i64).ys_TransitionCount(states as i64),
            MAX_TRANSITIONS as i64
        );
        assert_eq!(rows.rows().count(), states);
        let mut offset = 1usize << 32;
        for state in 0..states {
            for mask in 0..width {
                let value = rows.get(state, mask);
                let next = (state + mask) % states;
                let steps = ((state ^ mask) % MAX_STEPS as usize) as u32;
                assert_eq!(
                    (value.ys_Next(), value.ys_Steps(), value.ys_OutputStart()),
                    (next as i32, steps as i32, offset as i64)
                );
                offset += steps as usize * 7;
            }
        }
        for (state, mask) in [(0, width), (states, 0), (usize::MAX, 0), (0, usize::MAX)] {
            assert!(std::panic::catch_unwind(|| rows.get(state, mask)).is_err());
        }
    }
    assert_eq!(size_of::<YsTableMove>(), 16);
    let layout = YsTableTransitionLayout::new(1 << 20);
    assert_eq!(layout.ys_Index(1 << 20, 17), (1 << 40) + 17);
}

#[test]
#[ignore = "local timing of constructing and looking up the actual descriptor storage"]
fn dense_transition_row_cost() {
    use std::{hint::black_box, time::Instant};
    for width in [1usize, 16, 256, 4096] {
        let states = MAX_TRANSITIONS / width;
        let mut timings = [Vec::new(), Vec::new()];
        let mut bytes = [0usize; 2];
        for round in 0..7 {
            for mode in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                for _ in 0..128 {
                    let mut sum = 0u64;
                    if mode == 0 {
                        let mut rows = Vec::new();
                        for state in 0..states {
                            let mut row = Vec::with_capacity(width);
                            for mask in 0..width {
                                row.push(LegacyMove {
                                    next: (state + mask) % states,
                                    steps: (mask % 1024) as u32,
                                    output_start: state * width + mask,
                                });
                            }
                            rows.push(row);
                        }
                        bytes[0] = rows.capacity() * size_of::<Vec<LegacyMove>>()
                            + rows
                                .iter()
                                .map(|r| r.capacity() * size_of::<LegacyMove>())
                                .sum::<usize>();
                        let rows = black_box(&rows);
                        for (state, row) in rows.iter().enumerate() {
                            for mask in 0..width {
                                let v = &rows[state][black_box(mask)];
                                sum += v.next as u64 + u64::from(v.steps) + v.output_start as u64;
                            }
                            black_box(row.len());
                        }
                    } else {
                        let mut rows = TransitionRows::new(width);
                        for state in 0..states {
                            rows.reserve_row();
                            for mask in 0..width {
                                rows.push(
                                    (state + mask) % states,
                                    (mask % 1024) as u32,
                                    state * width + mask,
                                );
                            }
                        }
                        bytes[1] = rows.allocated_bytes();
                        let rows = black_box(&rows);
                        for state in 0..states {
                            for mask in 0..width {
                                let v = rows.get(state, black_box(mask));
                                sum += v.ys_Next() as u64
                                    + v.ys_Steps() as u64
                                    + v.ys_OutputStart() as u64;
                            }
                            black_box(width);
                        }
                    }
                    black_box(sum);
                }
                timings[mode].push(start.elapsed().as_nanos() as f64 / 128.0);
            }
        }
        for times in &mut timings {
            times.sort_by(f64::total_cmp);
        }
        eprintln!(
            "{states} × {width} transitions: {:.2} -> {:.2} ns, capacity {} -> {} bytes",
            timings[0][3], timings[1][3], bytes[0], bytes[1]
        );
    }
}

#[test]
#[ignore = "local timing of random transition lookup, excluding table construction"]
fn dense_transition_lookup_cost() {
    use std::{hint::black_box, time::Instant};
    for width in [1usize, 16, 256, 4096] {
        let states = MAX_TRANSITIONS / width;
        let mut old = Vec::new();
        let mut dense = TransitionRows::new(width);
        for state in 0..states {
            let mut row = Vec::with_capacity(width);
            dense.reserve_row();
            for mask in 0..width {
                let next = (state + mask) % states;
                let steps = (mask % 1024) as u32;
                let offset = state * width + mask;
                row.push(LegacyMove {
                    next,
                    steps,
                    output_start: offset,
                });
                dense.push(next, steps, offset);
            }
            old.push(row);
        }
        let mut random = 0x5d1b73a29e73d5c7u64;
        let keys = (0..65536)
            .map(|_| {
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                let index = random as usize % MAX_TRANSITIONS;
                (index / width, index % width)
            })
            .collect::<Vec<_>>();
        let mut medians = [Vec::new(), Vec::new()];
        let mut totals = [0u64; 2];
        for round in 0..7 {
            for mode in [round % 2, 1 - round % 2] {
                let started = Instant::now();
                let mut sum = 0u64;
                for _ in 0..64 {
                    for &(state, mask) in black_box(&keys) {
                        if mode == 0 {
                            let value = &black_box(&old)[state][mask];
                            sum += value.next as u64
                                + u64::from(value.steps)
                                + value.output_start as u64;
                        } else {
                            let value = black_box(&dense).get(state, mask);
                            sum += value.ys_Next() as u64
                                + value.ys_Steps() as u64
                                + value.ys_OutputStart() as u64;
                        }
                    }
                }
                black_box(sum);
                totals[mode] = sum;
                medians[mode].push(started.elapsed().as_nanos() as f64 / (64 * keys.len()) as f64);
            }
        }
        assert_eq!(totals[0], totals[1]);
        for times in &mut medians {
            times.sort_by(f64::total_cmp);
        }
        eprintln!(
            "{states} × {width} transitions random lookup: {:.3} -> {:.3} ns/lookup",
            medians[0][3], medians[1][3]
        );
    }
}
