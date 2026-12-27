use super::*;
use std::hint::black_box;

fn levels(vm: &RedstoneVM) -> Vec<(u32, u8)> {
    vm.active.iter().map(|&i| (i, vm.get(i).power)).collect()
}

fn compare(vm: &mut RedstoneVM) {
    let mut reference = vm.clone();
    reference.cable_networks_reference();
    vm.cable_networks();
    assert_eq!(levels(vm), levels(&reference));
}

#[test]
fn cached_cable_contacts_preserve_shared_output_order_and_invalidate() {
    let mut vm = RedstoneVM::new(16);
    for x in [1, 2, 4, 5] {
        vm.set_block(x, 2, 2, BlockType::Cable);
    }
    vm.set_block(0, 2, 2, BlockType::RedstonePort { output: false });
    vm.set_block(6, 2, 2, BlockType::RedstonePort { output: false });
    vm.set_block(3, 2, 2, BlockType::RedstonePort { output: true });
    vm.set_block(0, 2, 1, BlockType::Source { power: 12 });
    vm.set_block(6, 2, 1, BlockType::Source { power: 7 });
    compare(&mut vm);
    assert_eq!(vm.cell(3, 2, 2).power, 7);
    let plan = vm.analog.as_ref().unwrap().clone();
    // Power changes without a structural change must retain the contact plan.
    vm.get_mut(vm.idx(6, 2, 1)).power = 2;
    compare(&mut vm);
    assert!(Arc::ptr_eq(&plan, vm.analog.as_ref().unwrap()));
    assert_eq!(vm.cell(3, 2, 2).power, 2);
    vm.set_block(3, 2, 2, BlockType::Cable);
    assert!(vm.analog.is_none());
    compare(&mut vm);
    assert_eq!(vm.cell(3, 2, 2).power, 12);
    vm.set_block(3, 2, 2, BlockType::RedstonePort { output: true });
    compare(&mut vm);
    assert!(!Arc::ptr_eq(&plan, vm.analog.as_ref().unwrap()));
    vm.set_block(6, 2, 2, BlockType::Alu);
    vm.get_mut(vm.idx(6, 2, 2)).watched = super::super::cell::pack_faces(&[1, 2, 3, 9, 5, 6]);
    compare(&mut vm);
    assert_eq!(vm.cell(3, 2, 2).power, 9);
    vm.set_block(6, 2, 2, BlockType::Air);
    compare(&mut vm);
    assert_eq!(vm.cell(3, 2, 2).power, 0);
}

#[test]
fn cached_analog_phases_match_native_reference_on_changed_topology() {
    let mut random = 0x7f4a7c15u32;
    for _ in 0..24 {
        let mut vm = RedstoneVM::new(16);
        for z in 0..8 {
            for x in 0..8 {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                let block = match random % 7 {
                    0..=2 => BlockType::Cable,
                    3 => BlockType::RedstonePort { output: false },
                    4 => BlockType::RedstonePort { output: true },
                    5 => BlockType::Source {
                        power: (random % 16) as u8,
                    },
                    _ => BlockType::Alu,
                };
                vm.set_block(x, 1, z, block);
                let cell = vm.get_mut(vm.idx(x, 1, z));
                cell.power = (random % 16) as u8;
                if block == BlockType::Alu {
                    cell.watched = super::super::cell::pack_faces(&std::array::from_fn(|f| {
                        ((random >> (f * 4)) & 15) as u8
                    }));
                }
            }
        }
        for step in 0..16 {
            compare(&mut vm);
            let x = step % 8;
            let z = step / 2;
            vm.set_block(
                x,
                1,
                z,
                if step % 3 == 0 {
                    BlockType::Cable
                } else {
                    BlockType::RedstonePort {
                        output: step % 2 == 0,
                    }
                },
            );
        }
    }
}

#[test]
#[ignore = "local release-mode analog contact cache benchmark"]
fn analog_contact_cache_benchmark() {
    for size in [16, 64] {
        let mut vm = RedstoneVM::new(size);
        for z in 0..size {
            for x in 0..size {
                let block = if x == 0 {
                    BlockType::RedstonePort { output: false }
                } else if x + 1 == size {
                    BlockType::RedstonePort { output: true }
                } else {
                    BlockType::Cable
                };
                vm.set_block(x, 1, z, block);
                if x == 0 {
                    vm.set_block(
                        x,
                        0,
                        z,
                        BlockType::Source {
                            power: (z % 16) as u8,
                        },
                    );
                }
            }
        }
        compare(&mut vm);
        let mut reference = vm.clone();
        let rounds = if size == 16 { 128 } else { 32 };
        let mut old = vec![];
        let mut new = vec![];
        for trial in 0..9 {
            for before in [trial % 2 == 0, trial % 2 != 0] {
                let start = std::time::Instant::now();
                for _ in 0..rounds {
                    if before {
                        black_box(&mut reference).cable_networks_reference();
                    } else {
                        black_box(&mut vm).cable_networks();
                    }
                }
                let ns = start.elapsed().as_nanos() as f64 / f64::from(rounds);
                if before {
                    old.push(ns);
                } else {
                    new.push(ns);
                }
            }
            assert_eq!(levels(&vm), levels(&reference));
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!(
            "{size}: {} {:.1} -> {:.1} ns/phase",
            vm.cables.len(),
            old[4],
            new[4]
        );
    }
}

#[test]
fn shared_analog_records_preserve_each_role_and_direction() {
    for facing in Facing::ALL {
        let mut vm = RedstoneVM::new(16);
        let source = vm.idx(5, 5, 5);
        let neighbor = vm.at(source, facing).unwrap();
        let other = Facing::ALL
            .into_iter()
            .filter(|f| *f != facing)
            .collect::<Vec<_>>();
        let input = vm.at(source, other[0]).unwrap();
        let output = vm.at(source, other[1]).unwrap();
        vm.set_block(5, 5, 5, BlockType::Cable);
        let (x, y, z) = vm.pos(neighbor);
        vm.set_block(x, y, z, BlockType::Alu);
        let (x, y, z) = vm.pos(input);
        vm.set_block(x, y, z, BlockType::RedstonePort { output: false });
        let (x, y, z) = vm.pos(output);
        vm.set_block(x, y, z, BlockType::RedstonePort { output: true });
        let plan = AnalogCablePlan::build(&vm).unwrap();
        assert_eq!(plan.runs.len(), 1);
        let run = &plan.runs[0];
        assert_eq!(plan.cables.ys_Count(), 1);
        assert_eq!(plan.inputs.ys_Count(), 1);
        assert_eq!(plan.outputs.ys_Count(), 1);
        assert_eq!(plan.faces.ys_Count(), 1);
        for (range, column, expected) in [
            (run.ys_Cables(), &plan.cables, source),
            (run.ys_Inputs(), &plan.inputs, input),
            (run.ys_Outputs(), &plan.outputs, output),
        ] {
            assert_eq!(bounds(range), 0..1);
            assert_eq!(column.ys_get_Item(0) as u32, expected);
        }
        assert_eq!(bounds(run.ys_AluFaces()), 0..1);
        let face = plan.faces.ys_get_Item(0);
        assert_eq!(face.ys_Rank() as u32, neighbor);
        assert_eq!(Facing::ALL[face.ys_Face() as usize], facing.opposite());
        compare(&mut vm);
    }
    assert_eq!(
        std::mem::size_of::<YsAnalogCableRun>(),
        8 * std::mem::size_of::<i32>()
    );
    let largest = i32::MAX as usize;
    assert_eq!(
        bounds(span(largest - 1, largest).unwrap()),
        i32::MAX - 1..i32::MAX
    );
    assert!(span(largest, largest + 1).is_none());
    let contact = YsAnalogCableFace::new(u32::MAX as i32, 0);
    assert_eq!(contact.ys_Rank() as u32, u32::MAX);
    let mut traversal = AnalogCableTraversal::default();
    traversal.cables.push(u32::MAX as i32);
    traversal.faces.push(contact);
    let plan = traversal.finish().unwrap();
    assert_eq!(plan.cables.ys_get_Item(0) as u32, u32::MAX);
    assert_eq!(plan.faces.ys_get_Item(0).ys_Rank() as u32, u32::MAX);
}

#[test]
#[ignore = "local release-mode comparison with previous packed Vec cache"]
fn shared_columns_cache_cost() {
    for size in [16, 64] {
        let mut vm = RedstoneVM::new(size);
        for z in 0..size {
            for x in 0..size {
                let block = if x == 0 {
                    BlockType::RedstonePort { output: false }
                } else if x + 1 == size {
                    BlockType::RedstonePort { output: true }
                } else {
                    BlockType::Cable
                };
                vm.set_block(x, 1, z, block);
                if x == 0 {
                    vm.set_block(
                        x,
                        0,
                        z,
                        BlockType::Source {
                            power: (z % 16) as u8,
                        },
                    );
                } else if x + 1 < size && (x + z) % 4 == 0 {
                    vm.set_block(x, 2, z, BlockType::Alu);
                    vm.get_mut(vm.idx(x, 2, z)).watched =
                        super::super::cell::pack_faces(&[1, 2, 3, 4, 5, 6]);
                }
            }
        }
        let plan = AnalogCablePlan::build(&vm).unwrap();
        let rank_values = |column: &YsCellRankColumn| {
            (0..column.ys_Count())
                .map(|i| column.ys_get_Item(i) as u32)
                .collect::<Vec<_>>()
        };
        let cables = rank_values(&plan.cables);
        let inputs = rank_values(&plan.inputs);
        let outputs = rank_values(&plan.outputs);
        let faces = (0..plan.faces.ys_Count())
            .map(|i| plan.faces.ys_get_Item(i))
            .collect::<Vec<_>>();
        let mut baseline = vm.clone();
        let mut old_levels = Vec::with_capacity(plan.runs.len());
        let mut new_levels = Vec::with_capacity(plan.runs.len());
        let previous = |vm: &mut RedstoneVM, levels: &mut Vec<u8>| {
            levels.clear();
            levels.extend(plan.runs.iter().map(|run| {
                let mut level = 0;
                let range = |r: YsAnalogCableRange| r.ys_Start() as usize..r.ys_End() as usize;
                for &input in &inputs[range(run.ys_Inputs())] {
                    level = level.max(vm.received(input, true));
                }
                for contact in &faces[range(run.ys_AluFaces())] {
                    level = level.max(
                        vm.get(contact.ys_Rank() as u32)
                            .emits(Facing::ALL[contact.ys_Face() as usize])
                            .0,
                    );
                }
                level
            }));
            for (run, &level) in plan.runs.iter().zip(levels.iter()) {
                let range = |r: YsAnalogCableRange| r.ys_Start() as usize..r.ys_End() as usize;
                for &cell in cables[range(run.ys_Cables())]
                    .iter()
                    .chain(&outputs[range(run.ys_Outputs())])
                {
                    vm.get_mut(cell).power = level;
                }
            }
        };
        let shared = |vm: &mut RedstoneVM, levels: &mut Vec<u8>| {
            levels.clear();
            levels.extend(plan.runs.iter().map(|run| plan.sample(vm, run)));
            for (run, &level) in plan.runs.iter().zip(levels.iter()) {
                plan.publish(vm, run, level);
            }
        };
        let rounds = if size == 16 { 2048 } else { 256 };
        let mut old = vec![];
        let mut new = vec![];
        for trial in 0..11 {
            for before in [trial % 2 == 0, trial % 2 != 0] {
                let start = std::time::Instant::now();
                for _ in 0..rounds {
                    if before {
                        previous(black_box(&mut baseline), &mut old_levels);
                    } else {
                        shared(black_box(&mut vm), &mut new_levels);
                    }
                }
                let ns = start.elapsed().as_nanos() as f64 / f64::from(rounds);
                if before {
                    old.push(ns);
                } else {
                    new.push(ns);
                }
            }
            assert_eq!(levels(&vm), levels(&baseline));
            assert_eq!(old_levels, new_levels);
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!(
            "{size}: {} cables, {} directional contacts; previous {:.1} ns, shared {:.1} ns",
            cables.len(),
            faces.len(),
            old[5],
            new[5]
        );
    }
}
