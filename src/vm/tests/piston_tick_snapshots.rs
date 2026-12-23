//! Native complete synchronous ticks on the piston-only dynamic subset.
use super::*;
use std::io::{BufWriter, Write};

fn word(output: &mut impl Write, value: u32) {
    output.write_all(&value.to_le_bytes()).expect("fixture");
}

fn count(output: &mut impl Write, value: usize) {
    word(output, u32::try_from(value).expect("fixture count"));
}

fn snapshot(vm: &RedstoneVM, output: &mut impl Write) {
    count(output, vm.active.len());
    for &index in &vm.active {
        let c = vm.get(index);
        for value in [
            index,
            u32::try_from(c.block.code()).expect("block code"),
            u32::from(c.power),
            u32::from(c.strong),
            u32::from(c.weak),
            u32::from(c.timer),
            u32::from(c.port_in),
            c.watched,
            u32::from(c.points),
        ] {
            word(output, value);
        }
    }
}

fn pulse(tick: usize, port: usize) -> u8 {
    match (tick + port * 2) % 12 {
        0..=3 => 15,
        7..=8 => 10,
        _ => 0,
    }
}

fn trace(mut vm: RedstoneVM, steps: usize, output: &mut impl Write) {
    word(output, vm.size);
    count(output, steps);
    snapshot(&vm, output);
    let inputs: Vec<_> = vm
        .active
        .iter()
        .copied()
        .filter(|&i| {
            matches!(
                vm.get(i).block,
                BlockType::Port(PortMode::Input | PortMode::Bidirectional)
            )
        })
        .collect();
    for tick in 0..steps {
        count(output, inputs.len());
        for (port, &index) in inputs.iter().enumerate() {
            let (x, y, z) = vm.pos(index);
            let power = pulse(tick, port);
            vm.set_port_input(x, y, z, power);
            word(output, index);
            word(output, u32::from(power));
        }
        vm.step();
        snapshot(&vm, output);
    }
}

fn place(vm: &mut RedstoneVM, index: u32, block: BlockType) {
    let (x, y, z) = vm.pos(index);
    vm.set_block(x, y, z, block);
}

fn piston(facing: Facing, sticky: bool) -> BlockType {
    BlockType::Piston {
        facing,
        sticky,
        extended: false,
    }
}

fn input() -> BlockType {
    BlockType::Port(PortMode::Input)
}

fn directional(facing: Facing, sticky: bool, tip: BlockType) -> RedstoneVM {
    let mut vm = RedstoneVM::new(32);
    let body = vm.idx(15, 15, 15);
    let front = vm.at(body, facing).expect("front");
    let end = vm.at(front, facing).expect("end");
    let power = vm.at(body, facing.opposite()).expect("power");
    place(&mut vm, body, piston(facing, sticky));
    place(&mut vm, power, input());
    place(
        &mut vm,
        front,
        if sticky {
            BlockType::Slime
        } else {
            BlockType::Solid
        },
    );
    place(&mut vm, end, tip);
    if sticky {
        for side in Facing::ALL {
            if side == facing || side == facing.opposite() {
                continue;
            }
            let at = vm.at(front, side).expect("attachment");
            place(
                &mut vm,
                at,
                if side == Facing::Up {
                    BlockType::Honey
                } else {
                    BlockType::RedstoneLamp
                },
            );
        }
    }
    vm
}

fn chain(length: u32) -> RedstoneVM {
    let mut vm = RedstoneVM::new(32);
    vm.set_block(1, 1, 1, input());
    vm.set_block(2, 1, 1, piston(Facing::East, false));
    for x in 3..3 + length {
        vm.set_block(x, 1, 1, BlockType::Solid);
    }
    vm.set_block(3 + length, 1, 1, BlockType::RedstoneWire);
    vm
}

fn quasi() -> RedstoneVM {
    let mut vm = RedstoneVM::new(8);
    vm.set_block(1, 1, 1, piston(Facing::East, true));
    vm.set_block(0, 2, 1, input()); // the position above is air
    vm.set_block(2, 1, 1, BlockType::RedstoneBlock);
    vm.set_block(3, 1, 2, BlockType::RedstoneWire);
    vm.set_block(3, 1, 3, BlockType::Port(PortMode::Output));
    vm.set_block(
        3,
        1,
        0,
        BlockType::Observer {
            facing: Facing::South,
        },
    );
    vm.set_block(3, 1, 1, BlockType::RedstoneWire);
    vm
}

fn simultaneous() -> RedstoneVM {
    let mut vm = RedstoneVM::new(8);
    // The first decision may relocate the second piston before its
    // previously captured position is visited.
    vm.set_block(1, 0, 1, input());
    vm.set_block(2, 0, 1, piston(Facing::East, false));
    vm.set_block(3, 0, 1, piston(Facing::East, false));
    vm.set_block(3, 0, 2, input());
    vm.set_block(4, 0, 1, BlockType::Solid);
    vm.set_block(6, 0, 1, BlockType::RedstoneWire);
    vm.set_block(
        5,
        0,
        2,
        BlockType::Observer {
            facing: Facing::North,
        },
    );
    vm
}

fn conflicting() -> RedstoneVM {
    let mut vm = RedstoneVM::new(8);
    vm.set_block(0, 0, 0, input());
    vm.set_block(1, 0, 0, piston(Facing::East, true));
    vm.set_block(2, 0, 0, BlockType::Slime);
    vm.set_block(4, 0, 0, piston(Facing::West, true));
    vm.set_block(5, 0, 0, input());
    vm.set_block(3, 1, 0, BlockType::RedstoneBlock);
    vm.set_block(3, 1, 1, BlockType::RedstoneWire);
    vm
}

fn random(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

fn randomized(seed: &mut u32, facing: Facing, sticky: bool) -> RedstoneVM {
    let mut vm = directional(facing, sticky, BlockType::Solid);
    let origin = vm.idx(15, 15, 15);
    let back = vm.at(origin, facing.opposite()).expect("port");
    for y in 13..=17 {
        for z in 13..=17 {
            for x in 13..=17 {
                let index = vm.idx(x, y, z);
                if index == origin || index == back || !vm.get(index).is_air() {
                    continue;
                }
                let value = random(seed);
                if !value.is_multiple_of(5) {
                    continue;
                }
                let block = match value % 11 {
                    0 => BlockType::RedstoneWire,
                    1 => BlockType::Solid,
                    2 => BlockType::Immovable,
                    3 => BlockType::Slime,
                    4 => BlockType::Honey,
                    5 => BlockType::RedstoneBlock,
                    6 => BlockType::Observer {
                        facing: Facing::ALL[(value >> 8) as usize % 6],
                    },
                    7 => BlockType::RedstoneLamp,
                    8 => BlockType::Transparent,
                    9 => piston(Facing::ALL[(value >> 8) as usize % 6], false),
                    _ => BlockType::RedstoneWire,
                };
                vm.set_block(x, y, z, block);
            }
        }
    }
    vm
}

#[test]
#[ignore = "local dynamically changing native tick fixture"]
fn export_native_piston_ticks() {
    let path = std::env::var_os("VLSI_PISTON_TICK_FIXTURES").expect("fixture path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new file");
    let mut output = BufWriter::new(file);
    output.write_all(b"VPTK\x01\0\0\0").expect("header");
    for facing in Facing::ALL {
        trace(
            directional(facing, false, BlockType::RedstoneWire),
            24,
            &mut output,
        );
        trace(directional(facing, true, BlockType::Air), 24, &mut output);
        trace(
            directional(facing, true, BlockType::Immovable),
            24,
            &mut output,
        );
    }
    trace(chain(12), 24, &mut output);
    trace(chain(13), 24, &mut output);
    trace(quasi(), 48, &mut output);
    trace(simultaneous(), 48, &mut output);
    trace(conflicting(), 48, &mut output);
    let mut seed = 0x7ad4_789d;
    for case in 0usize..24 {
        trace(
            randomized(&mut seed, Facing::ALL[case % 6], case.is_multiple_of(2)),
            24,
            &mut output,
        );
    }
    output.flush().expect("fixture");
}
