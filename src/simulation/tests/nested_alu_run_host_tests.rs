use super::countdown_host_tests::measured;
use super::nested_child_policy_host_tests::warmed_leaf;
use crate::vm::resident::{assert_nested_native, nested_fixture};
use crate::vm::{NestedAlu, FACES};
use std::cell::RefCell;
use std::hint::black_box;
use yog_script_native::YsNestedAluRun;

fn level_of(alu: &NestedAlu, index: Option<usize>) -> u8 {
    index.map_or(0, |i| alu.levels[i])
}

fn set_level(alu: &mut NestedAlu, slot: usize, level: u8) {
    if alu.levels[slot] != level {
        alu.levels[slot] = level;
        for &ci in &alu.board.readers[slot] {
            alu.pending[ci] = true;
        }
    }
}

/// Former outer Rust loop, including the original lazy cache and the
/// actual (previously migrated) child stepping implementation. Its cache,
/// publication and commit decisions are independent of the new service.
fn previous_run(alu: &mut NestedAlu, inputs: [u8; FACES], buses: [bool; FACES]) -> [u8; FACES] {
    if alu.stable && alu.last == Some((inputs, buses)) && alu.last_reads == alu.read_now {
        return alu.out;
    }
    if !alu.primed {
        for (c, outs) in alu.chips.iter().zip(&alu.board.chip_outs) {
            for (k, &i) in outs.iter().enumerate() {
                alu.levels[i] = c.sim.output_at(k);
            }
        }
        alu.primed = true;
    }
    for (f, &l) in inputs.iter().enumerate() {
        set_level(alu, f, l);
    }
    for k in 0..alu.read_now.len() {
        let level = alu.read_now[k];
        set_level(alu, FACES + k, level);
    }
    let stepped = alu.step_chips();
    for &ci in &stepped {
        for k in 0..alu.board.chip_outs[ci].len() {
            let level = alu.chips[ci].sim.output_at(k);
            let slot = alu.board.chip_outs[ci][k];
            set_level(alu, slot, level);
        }
    }
    alu.recycle_steps(stepped);
    previous_drive_buses(alu, buses);
    alu.stable = !alu.pending.iter().any(|&p| p);
    alu.out = std::array::from_fn(|f| level_of(alu, alu.board.faces_out[f]));
    alu.last = Some((inputs, buses));
    alu.last_reads.clone_from(&alu.read_now);
    alu.out
}

fn previous_drive_buses(alu: &mut NestedAlu, buses: [bool; FACES]) {
    for &((f, ch), src) in &alu.board.drives {
        let now = buses[f as usize % FACES].then(|| level_of(alu, src));
        let was = alu.drives.get(&(f, ch)).copied();
        if now != was {
            match now {
                Some(l) => alu.drives.insert((f, ch), l),
                None => alu.drives.remove(&(f, ch)),
            };
            alu.changed.push((f, ch));
        }
    }
}

fn assert_outer_state(actual: &NestedAlu, old: &NestedAlu) {
    assert_eq!(actual.primed, old.primed);
    assert_eq!(actual.stable, old.stable);
    assert_eq!(actual.levels, old.levels);
    assert_eq!(actual.pending, old.pending);
    assert_eq!(actual.last, old.last);
    assert_eq!(actual.last_reads, old.last_reads);
    assert_eq!(actual.read_now, old.read_now);
    assert_eq!(actual.out, old.out);
    assert_eq!(actual.drives, old.drives);
    assert_eq!(actual.changed, old.changed);
    assert!(actual.stepped_scratch.is_empty() && old.stepped_scratch.is_empty());
    for (ac, bc) in actual.chips.iter().zip(&old.chips) {
        assert_eq!(ac.left, bc.left);
        assert_eq!(ac.settled_on.sample(), bc.settled_on.sample());
    }
}

#[test]
fn actual_outer_run_matches_previous_native_loop_on_recursive_boards() {
    let (mut evaluated, mut cached, mut primed, mut pending, mut drive_changes) = (0, 0, 0, 0, 0);
    let mut read_misses = 0;
    for case in 0..60 {
        let mut actual = nested_fixture(case);
        let mut old = actual.clone();
        for batch in 0..24 {
            if batch % 4 == 0 {
                actual.new_tick();
                old.new_tick();
            }
            // Repeated samples exercise the exact fast path; these
            // independent periods also vary read channels while the
            // face/bus key is unchanged, and vice versa.
            let inputs = std::array::from_fn(|f| ((case as usize + batch / 4 + f * 3) % 16) as u8);
            let buses = std::array::from_fn(|f| !(case as usize + batch / 7 + f).is_multiple_of(3));
            for (&id, a) in actual.nested.iter_mut() {
                let b = old.nested.get_mut(&id).unwrap();
                for alu in [&mut *a, &mut *b] {
                    alu.read_now.resize(alu.reads.len(), 0);
                    for (k, read) in alu.read_now.iter_mut().enumerate() {
                        *read = ((case as usize + (batch / 3) * 3 + k) % 16) as u8;
                    }
                    alu.changed.clear();
                }
                if a.stable && a.last == Some((inputs, buses)) && a.last_reads == a.read_now {
                    cached += 1;
                } else {
                    evaluated += 1;
                    if a.stable && a.last == Some((inputs, buses)) {
                        read_misses += 1;
                    }
                    if !a.primed {
                        primed += 1;
                    }
                }
                assert_eq!(a.run(inputs, buses), previous_run(b, inputs, buses));
                assert_outer_state(a, b);
                pending += usize::from(!a.stable);
                drive_changes += a.changed.len();
            }
            assert_nested_native(&mut actual, &mut old);
        }
    }
    assert!(
        evaluated > 0
            && cached > 0
            && primed > 0
            && pending > 0
            && drive_changes > 0
            && read_misses > 0
    );
    eprintln!(
        "real outer runs: {evaluated} evaluated, {cached} cached, {read_misses} read-only misses, {primed} primed, {pending} pending, {drive_changes} drive changes"
    );
}

#[derive(Clone, Copy)]
struct PhaseCase {
    stable: bool,
    primed: bool,
    faces: bool,
    reads: bool,
    pending: bool,
}

impl PhaseCase {
    /// Expected historical phase trace, including lazy tests and
    /// separate priming state publication.
    fn expected(self) -> Vec<u8> {
        let mut trace = Vec::new();
        if self.stable {
            trace.push(1);
            if self.faces {
                trace.push(2);
                if self.reads {
                    return trace;
                }
            }
        }
        if !self.primed {
            trace.extend([3, 4]);
        }
        trace.extend([5, 6, 7, 8, if self.pending { 10 } else { 9 }]);
        trace
    }

    fn trace(self, observed: &RefCell<Vec<u8>>, fault: Option<u8>) {
        let record = |phase| {
            observed.borrow_mut().push(phase);
            assert_ne!(fault, Some(phase), "test nested phase failure");
        };
        YsNestedAluRun::new().ys_Run(
            self.stable,
            self.primed,
            || {
                record(1);
                self.faces
            },
            || {
                record(2);
                self.reads
            },
            || record(3),
            || record(4),
            || record(5),
            || record(6),
            || record(7),
            || {
                record(8);
                self.pending
            },
            |settled| record(if settled { 9 } else { 10 }),
        );
    }
}

#[test]
fn generated_outer_policy_preserves_lazy_order_and_unwind_prefix() {
    let mut failures = 0;
    for bits in 0..32 {
        let flag = |n| bits & (1 << n) != 0;
        let case = PhaseCase {
            stable: flag(0),
            primed: flag(1),
            faces: flag(2),
            reads: flag(3),
            pending: flag(4),
        };
        let observed = RefCell::new(Vec::new());
        let expected = case.expected();
        case.trace(&observed, None);
        assert_eq!(*observed.borrow(), expected);
        for (index, &phase) in expected.iter().enumerate() {
            observed.borrow_mut().clear();
            let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                case.trace(&observed, Some(phase));
            }));
            assert!(error.is_err());
            assert_eq!(&*observed.borrow(), &expected[..=index]);
            failures += 1;
        }
    }
    eprintln!("32 phase combinations and {failures} injected failure prefixes");
}

#[test]
fn warmed_real_outer_run_has_no_allocation_on_hit_or_evaluation() {
    let mut alu = warmed_leaf();
    let pointer = alu.stepped_scratch.as_ptr();
    let sample = alu.chips[0].settled_on.sample().unwrap().as_ptr();
    const RUNS: usize = 4096;
    // The caller, not a cached run, owns draining previously published
    // bus changes. A hit must leave those observations untouched.
    alu.changed.push((0, 42));
    let hits = measured(|| {
        for _ in 0..RUNS {
            black_box(&mut alu).run([0; FACES], [false; FACES]);
            assert!(alu.stable);
            assert_eq!(alu.changed, [(0, 42)]);
        }
    });
    let misses = measured(|| {
        for _ in 0..RUNS {
            // Real quiet child, forced outer evaluation with a fresh
            // child sample. None of the physical buffers may regrow.
            alu.stable = false;
            alu.pending[0] = true;
            alu.chips[0].settled_on.invalidate();
            black_box(&mut alu).run([0; FACES], [false; FACES]);
            assert!(alu.stable);
            assert_eq!(alu.stepped_scratch.as_ptr(), pointer);
            assert_eq!(alu.chips[0].settled_on.sample().unwrap().as_ptr(), sample);
        }
    });
    assert_eq!((hits, misses), (0, 0));
    eprintln!("{RUNS} cached and {RUNS} evaluated real outer runs: {hits}/{misses} allocations");
}

#[test]
fn real_publication_unwind_drops_detached_buffer_before_commit() {
    let mut alu = warmed_leaf();
    alu.stable = false;
    alu.pending[0] = true;
    alu.chips[0].settled_on.invalidate();
    let last = alu.last;
    let out = alu.out;
    // Intentionally invalid *test-only* topology makes publication fail
    // after child stepping; do not claim recovery of malformed topology.
    alu.board.chip_outs[0][0] = usize::MAX;
    let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        alu.run([1; FACES], [false; FACES]);
    }));
    assert!(fault.is_err());
    assert!(alu.stepped_scratch.is_empty());
    assert_eq!(alu.stepped_scratch.capacity(), 0);
    assert_eq!(alu.last, last);
    assert_eq!(alu.out, out);
    assert!(!alu.stable);
}

#[test]
fn real_priming_unwind_does_not_mark_board_initialized() {
    let mut alu = warmed_leaf();
    alu.stable = false;
    alu.primed = false;
    let last = alu.last;
    let out = alu.out;
    let capacity = alu.stepped_scratch.capacity();
    // This malformed test-only slot fails during priming, before the
    // detached publication phase or any final state commit can occur.
    alu.board.chip_outs[0][0] = usize::MAX;
    let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        alu.run([1; FACES], [false; FACES]);
    }));
    assert!(fault.is_err());
    assert!(!alu.primed);
    assert!(!alu.stable);
    assert_eq!(alu.last, last);
    assert_eq!(alu.out, out);
    assert_eq!(alu.stepped_scratch.capacity(), capacity);
}

#[test]
fn actual_outer_cache_distinguishes_read_only_and_bus_presence_changes() {
    use crate::vm::NestedPin;

    let mut warm = warmed_leaf();
    let pin = |label: &str| NestedPin::Chip {
        slot: 0,
        label: label.to_owned(),
    };
    let mut alu = NestedAlu::new(
        vec![warm.chips.pop().unwrap()],
        vec![
            (
                NestedPin::Bus {
                    side: 0,
                    channel: u16::MAX,
                },
                pin("IN"),
            ),
            (pin("OUT"), NestedPin::Out(1)),
            (
                pin("OUT"),
                NestedPin::Bus {
                    side: 1,
                    channel: 0,
                },
            ),
        ],
    );
    let inputs = [0; FACES];
    let mut buses = [false; FACES];
    buses[1] = true;
    alu.read_now.push(0);
    alu.run(inputs, buses);
    assert!(alu.stable);
    assert_eq!(alu.drives.get(&(1, 0)), Some(&0));
    let mut old = alu.clone();
    alu.read_now[0] = 1;
    old.read_now[0] = 1;
    assert_eq!(
        alu.run(inputs, buses),
        previous_run(&mut old, inputs, buses)
    );
    assert_outer_state(&alu, &old);
    assert_eq!(alu.last_reads, [1]);
    assert_eq!(alu.last, Some((inputs, buses)));
    assert!(alu.stable);

    // A disconnected bus is absent, unlike the explicit zero above.
    for state in [&mut alu, &mut old] {
        state.changed.clear();
    }
    buses[1] = false;
    assert_eq!(
        alu.run(inputs, buses),
        previous_run(&mut old, inputs, buses)
    );
    assert_outer_state(&alu, &old);
    assert_eq!(alu.drives.get(&(1, 0)), None);
    assert_eq!(alu.changed, [(1, 0)]);
}

#[test]
fn bus_drive_matches_previous_loop_with_duplicate_raw_routes() {
    let mut actual = NestedAlu::new(vec![], vec![]);
    actual.board.drives = vec![
        ((0, 0), Some(0)),
        ((0, 0), Some(1)),
        ((255, u16::MAX), Some(2)),
        ((255, u16::MAX), None),
        ((6, 0), None),
        ((1, 0), Some(3)),
        ((2, 1), Some(4)),
        ((3, 2), Some(5)),
        ((4, 3), None),
        ((5, 4), None),
    ];
    // Existing entries without a corresponding route must survive.
    actual.drives.insert((254, 12345), 88);
    let mut old = actual.clone();
    let mut changes = 0;
    for round in 0..4096 {
        let buses = std::array::from_fn(|f| round & (1 << f) != 0);
        let levels: [u8; FACES] = std::array::from_fn(|f| (round * (f + 1) + f) as u8);
        for alu in [&mut actual, &mut old] {
            alu.levels.copy_from_slice(&levels);
            alu.changed.clear();
            // The caller may already have emitted a change.
            alu.changed.push((254, 12345));
        }
        actual.drive_buses(buses);
        previous_drive_buses(&mut old, buses);
        assert_eq!(actual.drives, old.drives);
        assert_eq!(actual.changed, old.changed);
        assert_eq!(actual.drives[&(254, 12345)], 88);
        assert_eq!(
            actual.drives.get(&(255, u16::MAX)),
            buses[255 % FACES].then_some(&0)
        );
        changes += actual.changed.len() - 1;
    }
    assert!(changes > 4096);
    eprintln!("4096 physical bus passes, {changes} ordered changes");
}

#[test]
fn bus_drive_sources_are_lazy_and_failure_keeps_previous_changes() {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    let mut actual = NestedAlu::new(vec![], vec![]);
    actual.board.drives = vec![
        ((0, 10), None),
        ((1, 11), Some(usize::MAX)),
        ((2, 12), None),
    ];
    actual.drives.insert((1, 11), 9);
    let mut old = actual.clone();
    actual.drive_buses([true, false, true, false, false, false]);
    previous_drive_buses(&mut old, [true, false, true, false, false, false]);
    assert_eq!(actual.drives, old.drives);
    assert_eq!(actual.changed, old.changed);
    assert_eq!(actual.changed, vec![(0, 10), (1, 11), (2, 12)]);
    for alu in [&mut actual, &mut old] {
        alu.changed.clear();
        alu.drives.insert((0, 10), 7);
        alu.drives.insert((2, 12), 9);
    }
    let buses = [true, true, true, false, false, false];
    assert!(catch_unwind(AssertUnwindSafe(|| actual.drive_buses(buses))).is_err());
    assert!(catch_unwind(AssertUnwindSafe(|| previous_drive_buses(&mut old, buses))).is_err());
    assert_eq!(actual.drives, old.drives);
    assert_eq!(actual.changed, old.changed);
    assert_eq!(actual.changed, vec![(0, 10)]);
    assert_eq!(actual.drives[&(2, 12)], 9);
}

#[test]
fn warmed_bus_drive_has_no_allocations_on_updates_or_unchanged_routes() {
    let mut actual = NestedAlu::new(vec![], vec![]);
    actual.board.drives = (0..256).map(|channel| ((0, channel), Some(0))).collect();
    actual.drive_buses([true; FACES]);
    actual.changed.clear();
    let capacity = actual.changed.capacity();
    let pointer = actual.changed.as_ptr();
    let count = measured(|| {
        for pass in 0..4096 {
            actual.levels[0] = black_box((pass / 2) as u8);
            actual.drive_buses([true; FACES]);
            black_box(&actual.drives);
            black_box(&actual.changed);
            actual.changed.clear();
        }
    });
    assert_eq!(count, 0);
    assert_eq!(actual.changed.capacity(), capacity);
    assert_eq!(actual.changed.as_ptr(), pointer);
    eprintln!("4096 warmed physical bus passes, 1048576 routes, {count} allocations");
}
