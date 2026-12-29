use super::nested_child_policy_host_tests::previous;
use crate::compile::ChipSim;
use crate::vm::{BlockType, NestedAlu, NestedChip, NestedPin, NestedPort, PortMode, RedstoneVM};
use std::cell::RefCell;
use yog_script_native::YsNestedChildPorts;

fn four_inputs() -> NestedAlu {
    let mut vm = RedstoneVM::new(8);
    let mut ports = Vec::new();
    let mut positions = Vec::new();
    for x in 0..4 {
        vm.set_block(x, 0, 0, BlockType::Port(PortMode::Input));
        ports.push(NestedPort {
            label: x.to_string(),
            x,
            y: 0,
            z: 0,
            mode: PortMode::Input,
        });
        positions.push((x, 0, 0));
    }
    let chip = NestedChip {
        slot: 0,
        ports,
        budget: 16,
        sim: ChipSim::new(vm, positions, Vec::new(), None),
        left: 0,
        settled_on: Default::default(),
    };
    let pin = |index: u8| NestedPin::Chip {
        slot: 0,
        label: index.to_string(),
    };
    let mut alu = NestedAlu::new(
        vec![chip],
        vec![
            (NestedPin::In(2), pin(0)),
            (NestedPin::In(2), pin(2)),
            (NestedPin::In(4), pin(3)),
        ],
    );
    alu.levels[2] = 255;
    alu.levels[4] = 6;
    assert_eq!(alu.board.chip_ins[0], [Some(2), None, Some(2), Some(4)]);
    alu
}

fn physical(alu: &NestedAlu) -> [u8; 4] {
    let vm = alu.chips[0].sim.resident_vm().unwrap();
    std::array::from_fn(|x| vm.cell(x as u32, 0, 0).port_in)
}

#[test]
fn nested_child_ports_real_zero_budget_writes_every_input_and_reuses_sample() {
    use super::countdown_host_tests::measured;
    use std::hint::black_box;

    let mut actual = four_inputs();
    let mut expected = actual.clone();
    let stepped = actual.step_chips();
    assert_eq!(stepped, previous(&mut expected));
    assert!(stepped.is_empty());
    actual.recycle_steps(stepped);
    assert_eq!(actual.scratch, [255, 0, 255, 6]);
    assert_eq!(physical(&actual), [15, 0, 15, 6]);
    assert_eq!(physical(&actual), physical(&expected));
    assert!(actual.pending[0]);
    assert_eq!(actual.chips[0].left, 0);
    let pointer = actual.scratch.as_ptr();
    let capacity = actual.scratch.capacity();
    let count = measured(|| {
        for _ in 0..4096 {
            let stepped = black_box(&mut actual).step_chips();
            assert!(stepped.is_empty());
            assert!(actual.pending[0]);
            assert_eq!(actual.scratch, [255, 0, 255, 6]);
            assert_eq!(actual.scratch.as_ptr(), pointer);
            assert_eq!(actual.scratch.capacity(), capacity);
            assert_eq!(physical(&actual), [15, 0, 15, 6]);
            actual.recycle_steps(stepped);
        }
    });
    assert_eq!(count, 0);
    eprintln!("4096 zero-budget multi-input steps, 16384 physical writes, {count} allocations");
}

#[test]
fn nested_child_ports_native_failures_preserve_sample_and_write_prefixes() {
    for (sources, sample, writes) in [
        (
            vec![Some(2), None, Some(usize::MAX), Some(4)],
            vec![255, 0],
            [0, 0, 0, 0],
        ),
        (
            vec![Some(2), Some(4), None, Some(4), Some(2)],
            vec![255, 6, 0, 6, 255],
            [15, 6, 0, 6],
        ),
    ] {
        let mut actual = four_inputs();
        actual.board.chip_ins[0] = sources;
        let mut expected = actual.clone();
        let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| actual.step_chips()));
        let b = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| previous(&mut expected)));
        assert!(a.is_err() && b.is_err());
        assert_eq!(actual.scratch, sample);
        assert_eq!(actual.scratch, expected.scratch);
        assert_eq!(physical(&actual), writes);
        assert_eq!(physical(&actual), physical(&expected));
        assert_eq!(actual.pending, expected.pending);
        assert!(!actual.pending[0]);
        assert_eq!(actual.chips[0].left, 0);
        // A non-pending child must not touch the malformed input group.
        let stepped = actual.step_chips();
        assert!(stepped.is_empty());
        assert_eq!(actual.scratch, sample);
        assert_eq!(physical(&actual), writes);
        actual.recycle_steps(stepped);
    }
}

#[test]
fn nested_child_ports_generated_callbacks_preserve_exact_prefixes() {
    let service = YsNestedChildPorts::new();
    // Event: phase, argument. Read is absent for the unwired second input.
    let prepare = [
        (0, 0),
        (1, 3),
        (2, 0),
        (3, 0),
        (4, 255),
        (2, 1),
        (4, 0),
        (2, 2),
        (3, 2),
        (4, 128),
        (5, 0),
    ];
    let apply = [(6, 0), (7, 255), (6, 1), (7, 0), (6, 2), (7, 128)];
    for (expected, gathering) in [(&prepare[..], true), (&apply[..], false)] {
        for failure in 0..=expected.len() {
            let trace = RefCell::new(Vec::new());
            let mark = |phase, value| {
                let mut trace = trace.borrow_mut();
                if trace.len() == failure {
                    panic!("injected callback failure");
                }
                trace.push((phase, value));
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if gathering {
                    service.ys_Prepare(
                        3,
                        || mark(0, 0),
                        |count| mark(1, count),
                        |index| {
                            mark(2, index);
                            index != 1
                        },
                        |index| {
                            mark(3, index);
                            [255, 0, 128][index as usize]
                        },
                        |level| mark(4, i64::from(level)),
                        || {
                            mark(5, 0);
                            true
                        },
                    )
                } else {
                    service.ys_Apply(
                        3,
                        |index| {
                            mark(6, index);
                            [255, 0, 128][index as usize]
                        },
                        |index, level| {
                            assert_eq!([255, 0, 128][index as usize], level);
                            mark(7, i64::from(level));
                        },
                    )
                }
            }));
            assert_eq!(*trace.borrow(), expected[..failure]);
            if failure == expected.len() {
                assert!(matches!(result, Ok(true)));
            } else {
                assert!(result.is_err());
            }
        }
    }
    // Empty sample still clears pending and checks the cache exactly once.
    let trace = RefCell::new(Vec::new());
    assert!(!service.ys_Prepare(
        0,
        || trace.borrow_mut().push(0),
        |count| {
            assert_eq!(count, 0);
            trace.borrow_mut().push(1);
        },
        |_| panic!("empty input group"),
        |_| panic!("empty input group"),
        |_| panic!("empty input group"),
        || {
            trace.borrow_mut().push(2);
            false
        },
    ));
    assert_eq!(*trace.borrow(), [0, 1, 2]);
    assert!(service.ys_Apply(0, |_| panic!("empty"), |_, _| panic!("empty")));
}
