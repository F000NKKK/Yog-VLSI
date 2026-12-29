use super::countdown_host_tests::measured;
use crate::vm::RedstoneVM;
use crate::vm::nested::Buses;
use crate::vm::resident::nested_fixture;
use std::hint::black_box;
use yog_script_native::YsNestedRunSchedule;

/// Historical snapshot: consume dirty, concatenate, sort and dedup.
fn previous(vm: &mut RedstoneVM) -> Vec<u32> {
    vm.ensure_buses();
    let mut run: Vec<_> = std::mem::take(&mut vm.dirty).into_iter().collect();
    run.extend(vm.unstable.iter().copied());
    run.extend(vm.buses.as_ref().unwrap().always.iter().copied());
    run.sort_unstable();
    run.dedup();
    run
}

fn recycle(vm: &mut RedstoneVM, mut run: Vec<u32>) {
    run.clear();
    vm.alu_run_scratch = run;
}

fn stream(seed: &mut u64, count: usize) -> Vec<u32> {
    let mut ids = Vec::new();
    for _ in 0..count {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ids.push(match *seed >> 61 {
            0 => 0,
            1 => i32::MAX as u32,
            2 => i32::MAX as u32 + 1,
            3 => u32::MAX,
            _ => (*seed >> 32) as u32,
        });
    }
    ids.sort_unstable();
    ids
}

#[test]
fn authored_schedule_merges_full_width_ids_and_consumes_each_source_once() {
    let schedule = YsNestedRunSchedule::new();
    let mut seed = 0x7d74ef9a95c32;
    for case in 0..8192 {
        let sources = [
            stream(&mut seed, case % 17),
            stream(&mut seed, case % 19),
            stream(&mut seed, case % 23),
        ];
        let mut expected = sources.concat();
        expected.sort_unstable();
        expected.dedup();
        let [mut a, mut b, mut c] = sources.each_ref().map(|s| s.iter().copied());
        let mut reads = [0; 3];
        let [ra, rb, rc] = &mut reads;
        let mut actual = Vec::new();
        schedule.ys_Merge(
            || {
                *ra += 1;
                a.next().map_or(-1, i64::from)
            },
            || {
                *rb += 1;
                b.next().map_or(-1, i64::from)
            },
            || {
                *rc += 1;
                c.next().map_or(-1, i64::from)
            },
            |id| actual.push(u32::try_from(id).unwrap()),
        );
        assert_eq!(actual, expected);
        assert_eq!(reads, sources.each_ref().map(|s| s.len() + 1));
    }
}

#[test]
fn actual_vm_detaches_dirty_and_preserves_unsigned_order_and_next_step_updates() {
    let mut vm = RedstoneVM::new(8);
    vm.buses = Some(Buses::default());
    let mut seed = 0x856adf618bb2;
    for case in 0..2048 {
        vm.dirty.extend(stream(&mut seed, case % 31));
        vm.unstable = stream(&mut seed, case % 29).into_iter().collect();
        vm.buses.as_mut().unwrap().always = stream(&mut seed, case % 27);
        let mut reference = vm.clone();
        let snapshot = vm.alus_to_run();
        let wanted = previous(&mut reference);
        assert_eq!(snapshot, wanted);
        assert!(vm.dirty.is_empty());
        // Writes during a detached run must remain pending on the next step,
        // not join the current snapshot.
        let new_id = (seed >> 32) as u32;
        vm.dirty.insert(new_id);
        vm.unstable.clear();
        vm.buses.as_mut().unwrap().always.clear();
        assert_eq!(snapshot, wanted);
        recycle(&mut vm, snapshot);
        let next = vm.alus_to_run();
        assert_eq!(next, [new_id]);
        recycle(&mut vm, next);
        assert!(vm.alu_run_scratch.is_empty());
    }
}

#[test]
fn actual_nested_boards_recycle_only_after_the_frozen_selection() {
    for case in 0..60 {
        let mut vm = nested_fixture(case);
        for _ in 0..24 {
            vm.ensure_buses();
            let saved = vm.dirty.clone();
            let wanted = previous(&mut vm.clone());
            let actual = vm.alus_to_run();
            assert_eq!(actual, wanted);
            recycle(&mut vm, actual);
            vm.dirty = saved;
            vm.step();
            assert!(vm.alu_run_scratch.is_empty());
        }
    }
}

#[test]
fn warmed_native_schedule_reuses_buffer_without_allocating_or_reallocating() {
    const RUNS: usize = 4096;
    let mut vm = RedstoneVM::new(8);
    vm.buses = Some(Buses::default());
    vm.unstable.extend((0..256).map(|id| id * 3));
    vm.buses.as_mut().unwrap().always = (0..256).map(|id| id * 2).collect();
    let mut old = vm.clone();
    let expected = previous(&mut old);
    let warmup = vm.alus_to_run();
    assert_eq!(warmup, expected);
    let pointer = warmup.as_ptr();
    let capacity = warmup.capacity();
    recycle(&mut vm, warmup);

    let old_count = measured(|| {
        for _ in 0..RUNS {
            let run = previous(black_box(&mut old));
            assert_eq!(run, expected);
            black_box(&run);
        }
    });
    let count = measured(|| {
        for _ in 0..RUNS {
            let run = black_box(&mut vm).alus_to_run();
            assert_eq!(run, expected);
            assert_eq!(run.as_ptr(), pointer);
            assert_eq!(run.capacity(), capacity);
            recycle(&mut vm, run);
        }
    });
    assert!(old_count >= RUNS);
    assert_eq!(count, 0);
    assert!(vm.dirty.is_empty());
    assert!(vm.alu_run_scratch.is_empty());
    let clone = vm.clone();
    assert!(clone.alu_run_scratch.is_empty());
    assert_eq!(clone.alu_run_scratch.capacity(), 0);
    eprintln!("{RUNS} warmed real VM schedules: {old_count} -> {count} allocations/reallocations");
}
