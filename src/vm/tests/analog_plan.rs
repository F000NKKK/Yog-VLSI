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
        assert_eq!(&plan.cables[bounds(run.ys_Cables())], &[source]);
        assert_eq!(&plan.inputs[bounds(run.ys_Inputs())], &[input]);
        assert_eq!(&plan.outputs[bounds(run.ys_Outputs())], &[output]);
        let faces = &plan.faces[bounds(run.ys_AluFaces())];
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].ys_Rank() as u32, neighbor);
        assert_eq!(Facing::ALL[faces[0].ys_Face() as usize], facing.opposite());
        compare(&mut vm);
    }
    assert_eq!(
        std::mem::size_of::<YsAnalogCableRun>(),
        8 * std::mem::size_of::<i32>()
    );
    let largest = i32::MAX as usize;
    assert_eq!(
        bounds(span(largest - 1, largest).unwrap()),
        largest - 1..largest
    );
    assert!(span(largest, largest + 1).is_none());
    let contact = YsAnalogCableFace::new(u32::MAX as i32, 0);
    assert_eq!(contact.ys_Rank() as u32, u32::MAX);
}
