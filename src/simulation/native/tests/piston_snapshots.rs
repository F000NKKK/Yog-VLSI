//! Native planner oracle for the Yog Script piston candidate.

use super::*;
use std::io::{BufWriter, Write};

fn word(output: &mut impl Write, value: u32) {
    output.write_all(&value.to_le_bytes()).expect("fixture");
}

fn snapshot(vm: &RedstoneVM, start: u32, direction: Facing, piston: u32, output: &mut impl Write) {
    for value in [
        vm.size,
        u32::try_from(vm.active.len()).expect("count"),
        start,
        u32::try_from(direction.index()).expect("direction"),
        piston,
    ] {
        word(output, value);
    }
    for &index in &vm.active {
        word(output, index);
        word(
            output,
            u32::try_from(vm.get(index).block.code()).expect("code"),
        );
    }
    match vm.plan_move(start, direction, piston) {
        None => word(output, 0),
        Some((moved, broken)) => {
            word(output, 1);
            word(output, u32::try_from(moved.len()).expect("moves"));
            word(output, u32::try_from(broken.len()).expect("breaks"));
            for source in moved {
                word(output, source);
                word(output, vm.at(source, direction).expect("destination"));
            }
            for index in broken {
                word(output, index);
            }
        }
    }
}

fn base(facing: Facing) -> (RedstoneVM, u32) {
    let mut vm = RedstoneVM::new(32);
    let piston = vm.idx(15, 15, 15);
    vm.set_block(
        15,
        15,
        15,
        BlockType::Piston {
            facing,
            sticky: true,
            extended: false,
        },
    );
    (vm, piston)
}

fn place(vm: &mut RedstoneVM, index: u32, block: BlockType) {
    let (x, y, z) = vm.pos(index);
    vm.set_block(x, y, z, block);
}

fn straight(length: usize, tip: BlockType, facing: Facing) -> (RedstoneVM, u32, u32) {
    let (mut vm, piston) = base(facing);
    let start = vm.at(piston, facing).expect("front");
    let mut index = start;
    for _ in 0..length {
        place(&mut vm, index, BlockType::Solid);
        index = vm.at(index, facing).expect("inside board");
    }
    place(&mut vm, index, tip);
    (vm, piston, start)
}

fn straight_cases(facing: Facing, visit: &mut impl FnMut(&RedstoneVM, u32, Facing, u32)) {
    for length in [0, 1, 11, 12, 13] {
        for tip in [
            BlockType::Air,
            BlockType::Immovable,
            BlockType::RedstoneWire,
        ] {
            let (vm, piston, start) = straight(length, tip, facing);
            visit(&vm, start, facing, piston);
        }
    }
}

fn sticky_cases(facing: Facing, visit: &mut impl FnMut(&RedstoneVM, u32, Facing, u32)) {
    for glue in [BlockType::Slime, BlockType::Honey] {
        for neighbor in blocks() {
            let (mut vm, piston) = base(facing);
            let start = vm.at(piston, facing).expect("front");
            place(&mut vm, start, glue);
            for side in Facing::ALL {
                if side == facing || side == facing.opposite() {
                    continue;
                }
                let index = vm.at(start, side).expect("attachment");
                place(&mut vm, index, neighbor);
            }
            visit(&vm, start, facing, piston);
            // Sticky pull starts two cells away, leaving the former head empty.
            let (mut vm, piston) = base(facing);
            let head = vm.at(piston, facing).expect("head");
            let pulled = vm.at(head, facing).expect("pulled cell");
            place(&mut vm, pulled, glue);
            for side in Facing::ALL {
                if side == facing || side == facing.opposite() {
                    continue;
                }
                let index = vm.at(pulled, side).expect("attachment");
                place(&mut vm, index, neighbor);
            }
            visit(&vm, pulled, facing.opposite(), piston);
        }
    }
}

fn blocks() -> [BlockType; 29] {
    [
        BlockType::Air,
        BlockType::Solid,
        BlockType::Transparent,
        BlockType::RedstoneWire,
        TORCH,
        repeater(2),
        BlockType::Comparator {
            mode: ComparatorMode::Subtract,
            facing: Facing::Down,
        },
        BlockType::RedstoneLamp,
        BlockType::RedstoneBlock,
        LEVER_ON,
        BlockType::Button {
            pressed: true,
            attach: Facing::Down,
        },
        BlockType::PressurePlate { power: 5 },
        BlockType::Observer {
            facing: Facing::West,
        },
        BlockType::TargetBlock { power: 15 },
        BlockType::Source { power: 9 },
        BlockType::Slime,
        BlockType::Honey,
        BlockType::Immovable,
        BlockType::Piston {
            facing: Facing::Down,
            sticky: true,
            extended: false,
        },
        BlockType::Piston {
            facing: Facing::Up,
            sticky: false,
            extended: true,
        },
        BlockType::PistonHead {
            facing: Facing::North,
            sticky: false,
        },
        BlockType::Container {
            slots: 27,
            solid: false,
            partner: None,
        },
        BlockType::Hopper {
            facing: Facing::Down,
        },
        BlockType::Dropper {
            facing: Facing::East,
            triggered: true,
        },
        BlockType::Port(PortMode::Bidirectional),
        BlockType::Alu,
        BlockType::Cable,
        BlockType::RedstonePort { output: true },
        BlockType::Bus,
    ]
}

fn boundary_cases(visit: &mut impl FnMut(&RedstoneVM, u32, Facing, u32)) {
    let mut vm = RedstoneVM::new(4);
    vm.set_block(0, 0, 0, BlockType::Solid);
    vm.set_block(3, 3, 3, BlockType::Slime);
    for corner in [vm.idx(0, 0, 0), vm.idx(3, 3, 3)] {
        for facing in Facing::ALL {
            visit(&vm, corner, facing, vm.idx(1, 1, 1));
        }
    }
}

fn random_word(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

fn randomized_cases(visit: &mut impl FnMut(&RedstoneVM, u32, Facing, u32)) {
    let mut seed = 0x358c_e31f;
    let catalog = blocks();
    for case in 0..256 {
        let facing = Facing::ALL[case % Facing::ALL.len()];
        let (mut vm, piston) = base(facing);
        let start = vm.at(piston, facing).expect("front");
        let (sx, sy, sz) = vm.pos(start);
        for y in sy - 2..=sy + 2 {
            for z in sz - 2..=sz + 2 {
                for x in sx - 2..=sx + 2 {
                    let random = random_word(&mut seed);
                    if vm.idx(x, y, z) != piston && random.is_multiple_of(4) {
                        vm.set_block(x, y, z, catalog[random as usize % catalog.len()]);
                    }
                }
            }
        }
        let block = [BlockType::Solid, BlockType::Slime, BlockType::Honey][case % 3];
        place(&mut vm, start, block);
        visit(&vm, start, facing, piston);
    }
}

#[test]
#[ignore = "local native-to-JVM piston fixture export, not a CI benchmark"]
fn export_native_piston_plans() {
    let path = std::env::var_os("VLSI_PISTON_FIXTURES").expect("fixture path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new fixture file");
    let mut output = BufWriter::new(file);
    output.write_all(b"VPIS\x01\0\0\0").expect("header");
    visit_cases(|vm, start, facing, piston| snapshot(vm, start, facing, piston, &mut output));
    output.flush().expect("fixture output");
}

pub(super) fn visit_cases(mut visit: impl FnMut(&RedstoneVM, u32, Facing, u32)) {
    for facing in Facing::ALL {
        straight_cases(facing, &mut visit);
        sticky_cases(facing, &mut visit);
        for block in blocks() {
            let (mut vm, piston) = base(facing);
            let start = vm.at(piston, facing).expect("front");
            place(&mut vm, start, block);
            visit(&vm, start, facing, piston);
        }
    }
    boundary_cases(&mut visit);
    randomized_cases(&mut visit);
}
