use super::*;
use yog_script_native::YsWireSignal;

#[test]
fn generated_directional_wire_signal_matches_every_mask_and_byte() {
    for power in 0..=u8::MAX {
        for points in 0..=u8::MAX {
            let signal = YsWireSignal::new(i32::from(power), i32::from(points));
            for face in Facing::ALL {
                let expected = if points & (1 << face.index()) == 0 {
                    0
                } else {
                    power
                };
                assert_eq!(signal.ys_Toward(face.index() as i32), i32::from(expected));
            }
        }
    }
}

#[test]
fn actual_input_from_preserves_dust_filter_and_opposite_face() {
    for face in Facing::ALL {
        let mut vm = RedstoneVM::new(8);
        let center = vm.idx(3, 3, 3);
        let neighbor = vm.at(center, face).unwrap();
        let (x, y, z) = vm.pos(neighbor);
        vm.set_block(x, y, z, BlockType::RedstoneWire);
        for power in 0..=MAX_POWER {
            for points in 0..64u8 {
                let cell = vm.get_mut(neighbor);
                cell.power = power;
                cell.points = points;
                let expected = if points & (1 << face.opposite().index()) == 0 {
                    0
                } else {
                    power
                };
                assert_eq!(vm.input_from(center, face, true), expected);
                assert_eq!(vm.input_from(center, face, false), 0);
            }
        }
    }
}

#[test]
fn wire_link_snapshot_keeps_direction_order_and_detaches_before_mutation() {
    for layout in 0..256u32 {
        for open_above in [false, true] {
            let mut vm = RedstoneVM::new(8);
            let center = vm.idx(3, 2, 3);
            vm.set_block(3, 2, 3, BlockType::RedstoneWire);
            if !open_above {
                vm.set_block(3, 3, 3, BlockType::Solid);
            }
            let mut expected = Vec::new();
            for (direction, (x, z)) in
                Facing::HORIZONTAL
                    .into_iter()
                    .zip([(3, 2), (3, 4), (4, 3), (2, 3)])
            {
                match (layout >> (direction.index() * 2)) & 3 {
                    0 => {}
                    1 => {
                        vm.set_block(x, 2, z, BlockType::RedstoneWire);
                        expected.push(vm.idx(x, 2, z));
                    }
                    2 => {
                        vm.set_block(x, 2, z, BlockType::Solid);
                        vm.set_block(x, 3, z, BlockType::RedstoneWire);
                        if open_above {
                            expected.push(vm.idx(x, 3, z));
                        }
                    }
                    _ => {
                        vm.set_block(x, 1, z, BlockType::RedstoneWire);
                        expected.push(vm.idx(x, 1, z));
                    }
                }
            }
            let links = vm.wire_links(center);
            for &index in &expected {
                vm.get_mut(index).power = 7;
            }
            assert_eq!(links.collect::<Vec<_>>(), expected);
        }
    }
}

// The historical host iterator and per-wire allocation, retained only for
// a local regression/benchmark of the real native VM propagation pass.
fn reference_links(vm: &RedstoneVM, i: u32) -> impl Iterator<Item = u32> + '_ {
    let open_above = !vm.next(i, Facing::Up).is_solid();
    Facing::HORIZONTAL.into_iter().filter_map(move |d| {
        let n = vm.at(i, d)?;
        let side = vm.get(n);
        if side.is_wire() {
            return Some(n);
        }
        if side.is_solid() {
            let up = vm.at(n, Facing::Up)?;
            return (open_above && vm.get(up).is_wire()).then_some(up);
        }
        let down = vm.at(n, Facing::Down)?;
        vm.get(down).is_wire().then_some(down)
    })
}

fn reference_settle(vm: &mut RedstoneVM) {
    let mut buckets: [Vec<u32>; 16] = Default::default();
    for k in 0..vm.wires.len() {
        let i = vm.wires[k];
        if !vm.get(i).is_wire() {
            continue;
        }
        let level = vm.received(i, false);
        vm.get_mut(i).power = level;
        buckets[level as usize].push(i);
    }
    for level in (2..=15u8).rev() {
        for i in std::mem::take(&mut buckets[level as usize]) {
            if vm.get(i).power != level {
                continue;
            }
            let links: Vec<u32> = reference_links(vm, i).collect();
            for n in links {
                if vm.get(n).power < level - 1 {
                    vm.get_mut(n).power = level - 1;
                    buckets[level as usize - 1].push(n);
                }
            }
        }
    }
}

#[test]
fn detached_wire_propagation_matches_historical_host_shape_and_levels() {
    super::wire_snapshots::visit_snapshots(|vm| {
        let mut old = vm.clone();
        let mut new = vm.clone();
        old.shape_wire();
        old.strong_power();
        new.shape_wire();
        new.strong_power();
        for &i in &new.wires {
            assert_eq!(
                reference_links(&old, i).collect::<Vec<_>>(),
                new.wire_links(i).collect::<Vec<_>>()
            );
        }
        reference_settle(&mut old);
        new.settle_wire();
        for &i in &new.wires {
            assert_eq!(old.get(i).power, new.get(i).power);
        }
    });
}

#[test]
#[ignore = "local release-mode comparison of the actual native wire propagation pass"]
fn wire_link_snapshot_cost() {
    use std::{hint::black_box, time::Instant};
    for size in [64, 256] {
        let mut vm = RedstoneVM::new(size);
        for z in (0..size).step_by(2) {
            for x in 0..size {
                vm.set_block(
                    x,
                    0,
                    z,
                    if x % 15 == 0 {
                        BlockType::RedstoneBlock
                    } else {
                        BlockType::RedstoneWire
                    },
                );
            }
        }
        vm.shape_wire();
        vm.strong_power();
        let mut old = vm.clone();
        let mut new = vm;
        let mut samples = [Vec::new(), Vec::new()];
        for sweep in 0..12 {
            for i in [sweep % 2, 1 - sweep % 2] {
                let start = Instant::now();
                for _ in 0..24 {
                    if i == 0 {
                        reference_settle(black_box(&mut old));
                    } else {
                        black_box(&mut new).settle_wire();
                    }
                }
                samples[i].push(start.elapsed().as_secs_f64() * 1e6 / 24.0);
            }
            for &i in &new.wires {
                assert_eq!(old.get(i).power, new.get(i).power);
            }
        }
        for sample in &mut samples {
            sample.sort_by(f64::total_cmp);
        }
        eprintln!(
            "{} wires: old {:.3} us, detached {:.3} us; {:?}",
            new.wires.len(),
            samples[0][6],
            samples[1][6],
            samples
        );
    }
}
