use super::*;

#[test]
fn dense_table_frames_match_every_traced_step_and_state() {
    let mut vm = RedstoneVM::new(8);
    use crate::vm::{BlockType, Facing, PortMode};
    vm.set_block(1, 1, 1, BlockType::Port(PortMode::Input));
    vm.set_block(
        2,
        1,
        1,
        BlockType::Repeater {
            delay_ticks: 4,
            facing: Facing::West,
        },
    );
    vm.set_block(3, 1, 1, BlockType::Port(PortMode::Output));
    let ins = [(1, 1, 1)];
    for outs in [
        vec![],
        vec![(3, 1, 1)],
        vec![(3, 1, 1), (3, 1, 1), (7, 7, 7), (8, 0, 0)],
    ] {
        let t = Arc::new(analyse(&vm, &ins, &outs).unwrap());
        let mut chip = ChipSim::new(vm.clone(), ins.to_vec(), outs.clone(), None);
        assert_eq!(t.outputs.len(), t.snapshots.len() * outs.len());
        assert_eq!(
            t.trail.len(),
            t.moves
                .entries()
                .iter()
                .map(|m| m.ys_Steps() as usize * outs.len())
                .sum::<usize>()
        );
        let mut start = 0;
        let mut saw_partial = false;
        for (state, row) in t.moves.rows().enumerate() {
            chip.place = Some(Place {
                table: t.clone(),
                state,
                moving: None,
            });
            for (port, &(x, y, z)) in outs.iter().enumerate() {
                assert_eq!(
                    t.state_output(state, port),
                    t.snapshots[state].get_port_output(x, y, z)
                );
                assert_eq!(chip.output_at(port), t.state_output(state, port));
                assert_eq!(chip.output(x, y, z), chip.output_at(port));
            }
            for (mask, transition) in row.iter().enumerate() {
                assert_eq!(transition.ys_OutputStart() as usize, start);
                let mut reference = t.snapshots[state].clone();
                reference.set_port_input(1, 1, 1, if mask == 1 { ON } else { 0 });
                let mut step = 0;
                let cost = reference.settle_traced(MAX_STEPS, &mut |world| {
                    step += 1;
                    chip.place = Some(Place {
                        table: t.clone(),
                        state,
                        moving: Some((mask as u32, step)),
                    });
                    for (port, &(x, y, z)) in outs.iter().enumerate() {
                        assert_eq!(
                            t.transition_output(transition, step, port),
                            world.get_port_output(x, y, z)
                        );
                        assert_eq!(chip.output_at(port), world.get_port_output(x, y, z));
                        assert_eq!(chip.output(x, y, z), chip.output_at(port));
                    }
                });
                assert_eq!(cost, transition.ys_Steps() as u32);
                saw_partial |= cost > 1;
                start += cost as usize * outs.len();
                assert_eq!(
                    reference.fingerprint(&ins),
                    t.snapshots[transition.ys_Next() as usize].fingerprint(&ins)
                );
            }
        }
        assert!(saw_partial);
        if !outs.is_empty() {
            assert!(
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || t.state_output(0, outs.len())
                ))
                .is_err()
            );
        }
    }
}

#[test]
fn generated_layout_handles_large_offsets_without_narrowing() {
    for width in [1i64, 16, 32768, 1 << 32] {
        let layout = YsTableOutputLayout::new(width);
        for frame in [0i64, 1, 1024, 1 << 16] {
            for port in [0, width - 1] {
                assert!(layout.ys_ContainsPort(port));
                assert_eq!(
                    layout.ys_Offset(1 << 32, frame, port),
                    (1 << 32) + frame * width + port
                );
            }
        }
        assert!(!layout.ys_ContainsPort(width));
    }
}

#[test]
#[ignore = "local trace storage benchmark, includes constructing and reading all frames"]
fn dense_output_trace_cost() {
    use std::{hint::black_box, time::Instant};
    for width in [1usize, 16, 128] {
        let mut vm = RedstoneVM::new(8);
        vm.set_block(
            1,
            1,
            1,
            crate::vm::BlockType::Port(crate::vm::PortMode::Bidirectional),
        );
        let outs = vec![(1, 1, 1); width];
        let steps = 1024usize;
        let mut table = Table {
            snapshots: Vec::new(),
            outputs: Vec::new(),
            trail: Vec::new(),
            output_layout: YsTableOutputLayout::new(width as i64),
            inputs: Vec::new(),
            moves: TransitionRows::new(1),
            fingerprints: HashMap::new(),
        };
        let transition = yog_script_native::YsTableMove::new(0, steps as i32, 0);
        let mut timings = [Vec::new(), Vec::new()];
        let mut capacities = [0usize, 0];
        for round in 0..7 {
            for mode in [round % 2, 1 - round % 2] {
                let started = Instant::now();
                for _ in 0..128 {
                    let mut sum = 0u32;
                    if mode == 0 {
                        let mut rows = Vec::new();
                        for _ in 0..steps {
                            let source = black_box(&vm);
                            rows.push(
                                outs.iter()
                                    .map(|&(x, y, z)| source.get_port_output(x, y, z))
                                    .collect::<Vec<_>>(),
                            );
                        }
                        capacities[0] = rows.capacity() * std::mem::size_of::<Vec<u8>>()
                            + rows.iter().map(Vec::capacity).sum::<usize>();
                        for row in &rows {
                            sum += u32::from(black_box(row[width - 1]));
                        }
                    } else {
                        for _ in 0..steps {
                            append_outputs(&mut table.trail, black_box(&vm), &outs);
                        }
                        capacities[1] = table.trail.capacity();
                        for step in 1..=steps as u32 {
                            sum += u32::from(black_box(table.transition_output(
                                &transition,
                                step,
                                width - 1,
                            )));
                        }
                        drop(std::mem::take(&mut table.trail));
                    }
                    black_box(sum);
                }
                timings[mode].push(started.elapsed().as_nanos() as f64 / 128.0);
            }
        }
        for t in &mut timings {
            t.sort_by(f64::total_cmp);
        }
        eprintln!(
            "{width} ports / {steps} frames: {:.2} -> {:.2} ns, capacity {} -> {} bytes",
            timings[0][3], timings[1][3], capacities[0], capacities[1]
        );
    }
}

#[test]
fn rejected_compilation_remains_cached_without_retaining_its_reason() {
    let key = "test:reject-wide-input";
    let vm = RedstoneVM::new(8);
    let inputs = [(0, 0, 0); 13];
    assert!(table_for(key, &vm, &inputs, &[]).is_none());
    assert!(matches!(TABLES.lock().get(key), Some(Slot::Redstone)));
    assert!(table_for(key, &vm, &[], &[]).is_none());
    assert!(matches!(TABLES.lock().remove(key), Some(Slot::Redstone)));
}
