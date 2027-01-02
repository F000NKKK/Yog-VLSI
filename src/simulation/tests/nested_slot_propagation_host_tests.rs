use super::countdown_host_tests::measured;
use super::nested_child_policy_host_tests::warmed_leaf;
use crate::vm::{NestedAlu, FACES};
use std::cell::RefCell;
use std::hint::black_box;
use std::panic::{catch_unwind, AssertUnwindSafe};
use yog_script_native::YsNestedSlotPropagation;

fn previous_set(alu: &mut NestedAlu, slot: usize, level: u8) {
    if alu.levels[slot] != level {
        alu.levels[slot] = level;
        for &reader in &alu.board.readers[slot] {
            alu.pending[reader] = true;
        }
    }
}

fn previous_sample(alu: &mut NestedAlu, inputs: [u8; FACES]) {
    for (face, level) in inputs.into_iter().enumerate() {
        previous_set(alu, face, level);
    }
    for channel in 0..alu.read_now.len() {
        let level = alu.read_now[channel];
        previous_set(alu, FACES + channel, level);
    }
}

fn previous_prime(alu: &mut NestedAlu) {
    for (chip, slots) in alu.chips.iter().zip(&alu.board.chip_outs) {
        for (index, &slot) in slots.iter().enumerate() {
            alu.levels[slot] = chip.sim.output_at(index);
        }
    }
}

#[test]
fn actual_priming_preserves_zip_truncation_and_never_invalidates_readers() {
    let mut actual = warmed_leaf();
    let slot = actual.board.chip_outs[0][0];
    let level = actual.chips[0].sim.output_at(0);
    actual.levels[slot] = level ^ 255;
    actual.pending.fill(false);
    // A priming write must never dereference this test-only invalid reader.
    actual.board.readers[slot] = vec![usize::MAX];
    // An extra output group has no corresponding child.
    actual.board.chip_outs.push(vec![usize::MAX]);
    let mut old = actual.clone();
    actual.prime_outputs();
    previous_prime(&mut old);
    assert_eq!(actual.levels, old.levels);
    assert_eq!(actual.levels[slot], level);
    assert_eq!(actual.pending, old.pending);
    assert_eq!(actual.pending, vec![false]);
    for alu in [&mut actual, &mut old] {
        alu.board.chip_outs.clear();
        alu.levels[slot] = level ^ 255;
    }
    actual.prime_outputs();
    previous_prime(&mut old);
    assert_eq!(actual.levels, old.levels);
    assert_eq!(actual.levels[slot], level ^ 255);
}

#[test]
fn real_sampling_and_reader_invalidation_match_old_loop() {
    const CHANNELS: usize = 6;
    let mut actual = NestedAlu::new(vec![], vec![]);
    actual.levels.resize(FACES + CHANNELS, 0);
    actual.board.readers.resize(FACES + CHANNELS, vec![]);
    actual.pending.resize(8, false);
    for (slot, readers) in actual.board.readers.iter_mut().enumerate() {
        // Shared readers and repeated visits are intentional.
        *readers = vec![slot % 8, (slot + 3) % 8, slot % 8];
    }
    actual.read_now.resize(CHANNELS, 0);
    let mut old = actual.clone();
    let mut changes = 0;
    for pass in 0..4096 {
        let inputs = std::array::from_fn(|face| ((pass / (face + 1)) % 256) as u8);
        for alu in [&mut actual, &mut old] {
            alu.pending.fill(false);
            for (channel, level) in alu.read_now.iter_mut().enumerate() {
                *level = ((pass / (channel + 2)) % 256) as u8;
            }
        }
        let before = actual.levels.clone();
        actual.sample_inputs(inputs);
        previous_sample(&mut old, inputs);
        assert_eq!(actual.levels, old.levels);
        assert_eq!(actual.pending, old.pending);
        changes += before
            .iter()
            .zip(&actual.levels)
            .filter(|(a, b)| a != b)
            .count();
        for alu in [&mut actual, &mut old] {
            alu.pending.fill(false);
        }
        actual.sample_inputs(inputs);
        previous_sample(&mut old, inputs);
        assert_eq!(actual.pending, vec![false; 8]);
        assert_eq!(actual.pending, old.pending);
    }
    assert!(changes > 4096);
    eprintln!("8192 actual samples, {changes} changed slots");
    let levels = actual.levels.as_ptr();
    let pending = actual.pending.as_ptr();
    let count = measured(|| {
        for pass in 0..4096 {
            actual.sample_inputs([black_box(pass as u8); FACES]);
            black_box(&actual.levels);
            black_box(&actual.pending);
            actual.pending.fill(false);
        }
    });
    assert_eq!(count, 0);
    assert_eq!(actual.levels.as_ptr(), levels);
    assert_eq!(actual.pending.as_ptr(), pending);
    eprintln!("4096 warmed real samples, {count} allocations");
}

#[test]
fn unchanged_slot_does_not_read_topology_and_failed_reader_keeps_prefix() {
    let mut actual = NestedAlu::new(vec![], vec![]);
    actual.board.readers.clear();
    actual.set_level(0, 0);
    assert_eq!(actual.levels[0], 0);
    actual.board.readers = vec![vec![0, usize::MAX, 1]];
    actual.pending = vec![false; 2];
    let mut old = actual.clone();
    for (alu, run) in [
        (
            &mut actual,
            NestedAlu::set_level as fn(&mut NestedAlu, usize, u8),
        ),
        (&mut old, previous_set),
    ] {
        assert!(catch_unwind(AssertUnwindSafe(|| run(alu, 0, 255))).is_err());
    }
    assert_eq!(actual.levels, old.levels);
    assert_eq!(actual.levels[0], 255);
    assert_eq!(actual.pending, old.pending);
    assert_eq!(actual.pending, vec![true, false]);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Count(i64),
    Child(i64),
    Slot(i64, i64),
    Output(i64, i64),
    Write(i64, u8),
    Face(i64),
    Channel(i64),
    Previous(i64),
    Readers(i64),
    Reader(i64, i64),
    Invalidate(i64),
}

/// Verify every observable callback prefix; injected exceptions prevent the
/// next phase, not just the next storage write.
fn verify_prefixes(expected: &[Event], run: impl Fn(&mut dyn FnMut(Event))) {
    for failure in 0..=expected.len() {
        let mut trace = Vec::new();
        let result = catch_unwind(AssertUnwindSafe(|| {
            run(&mut |event| {
                trace.push(event);
                assert_ne!(trace.len(), failure + 1, "injected callback failure");
            });
        }));
        assert_eq!(result.is_err(), failure < expected.len());
        assert_eq!(trace, expected[..(failure + 1).min(expected.len())]);
    }
}

#[test]
fn generated_slot_service_preserves_order_and_all_failure_prefixes() {
    use Event::*;
    let policy = YsNestedSlotPropagation::new();
    let prime = [Count(0), Slot(0, 0), Output(0, 0), Write(10, 255), Count(1)];
    verify_prefixes(&prime, |emit| {
        let emit = RefCell::new(emit);
        policy.ys_Prime(
            3,
            2,
            |child| {
                emit.borrow_mut()(Count(child));
                i64::from(child == 0)
            },
            |child, out| {
                emit.borrow_mut()(Slot(child, out));
                10
            },
            |child, out| {
                emit.borrow_mut()(Output(child, out));
                255
            },
            |slot, level| emit.borrow_mut()(Write(slot, level)),
        );
    });
    let sample = [
        Face(0),
        Write(0, 0),
        Face(1),
        Write(1, 255),
        Channel(0),
        Write(2, 1),
        Channel(1),
        Write(3, 0),
    ];
    verify_prefixes(&sample, |emit| {
        let emit = RefCell::new(emit);
        policy.ys_Sample(
            2,
            2,
            |i| {
                emit.borrow_mut()(Face(i));
                if i == 0 {
                    0
                } else {
                    255
                }
            },
            |i| {
                emit.borrow_mut()(Channel(i));
                if i == 0 {
                    1
                } else {
                    0
                }
            },
            |slot, level| emit.borrow_mut()(Write(slot, level)),
        );
    });
    let publish = [
        Child(0),
        Count(2),
        Output(2, 0),
        Slot(2, 0),
        Write(10, 255),
        Output(2, 1),
        Slot(2, 1),
        Write(11, 0),
        Child(1),
        Count(0),
    ];
    verify_prefixes(&publish, |emit| {
        let emit = RefCell::new(emit);
        policy.ys_Publish(
            2,
            |i| {
                emit.borrow_mut()(Child(i));
                if i == 0 {
                    2
                } else {
                    0
                }
            },
            |child| {
                emit.borrow_mut()(Count(child));
                if child == 2 {
                    2
                } else {
                    0
                }
            },
            |child, out| {
                emit.borrow_mut()(Output(child, out));
                if out == 0 {
                    255
                } else {
                    0
                }
            },
            |child, out| {
                emit.borrow_mut()(Slot(child, out));
                10 + out
            },
            |slot, level| emit.borrow_mut()(Write(slot, level)),
        );
    });
    let changed = [
        Previous(3),
        Write(3, 0),
        Readers(3),
        Reader(3, 0),
        Invalidate(1),
        Reader(3, 1),
        Invalidate(1),
        Reader(3, 2),
        Invalidate(2),
    ];
    for (prior, events) in [(0, &[Previous(3)][..]), (255, &changed[..])] {
        verify_prefixes(events, |emit| {
            let emit = RefCell::new(emit);
            policy.ys_SetLevel(
                3,
                0,
                |slot| {
                    emit.borrow_mut()(Previous(slot));
                    prior
                },
                |slot, level| emit.borrow_mut()(Write(slot, level)),
                |slot| {
                    emit.borrow_mut()(Readers(slot));
                    3
                },
                |slot, reader| {
                    emit.borrow_mut()(Reader(slot, reader));
                    if reader == 2 {
                        2
                    } else {
                        1
                    }
                },
                |child| emit.borrow_mut()(Invalidate(child)),
            );
        });
    }
    eprintln!("33 injected phase callback failure prefixes and five successful traces");
}
