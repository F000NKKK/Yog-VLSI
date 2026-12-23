//! Full cell-state snapshots around actual native extend/retract commands.
use super::{piston_snapshots::visit_cases, *};
use std::io::{BufWriter, Write};

fn word(output: &mut impl Write, value: u32) {
    output.write_all(&value.to_le_bytes()).expect("fixture");
}

fn cells(vm: &RedstoneVM, output: &mut impl Write) {
    word(output, u32::try_from(vm.active.len()).expect("count"));
    for &index in &vm.active {
        let c = vm.get(index);
        for value in [
            index,
            u32::try_from(c.block.code()).expect("code"),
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

fn seed_state(vm: &mut RedstoneVM) {
    for index in vm.active.clone() {
        let value = index.wrapping_mul(2654435761).wrapping_add(0xe895_f531);
        let c = vm.get_mut(index);
        c.power = (value & 15) as u8;
        c.strong = ((value >> 4) & 15) as u8;
        c.weak = ((value >> 8) & 15) as u8;
        c.timer = ((value >> 12) & 255) as u8;
        c.port_in = ((value >> 20) & 15) as u8;
        c.watched = value;
        c.points = ((value >> 24) & 63) as u8;
    }
}

fn snapshot(mut vm: RedstoneVM, piston: u32, output: &mut impl Write) {
    let BlockType::Piston {
        facing,
        sticky,
        extended,
    } = vm.get(piston).block
    else {
        return;
    };
    seed_state(&mut vm);
    word(output, vm.size);
    word(output, piston);
    word(output, u32::from(extended));
    cells(&vm, output);
    if extended {
        vm.retract(piston, facing, sticky);
    } else {
        vm.extend(piston, facing, sticky);
    }
    cells(&vm, output);
}

fn from_plan(vm: &RedstoneVM, direction: Facing, piston: u32, output: &mut impl Write) {
    let BlockType::Piston { facing, sticky, .. } = vm.get(piston).block else {
        return;
    };
    let mut before = vm.clone();
    if facing != direction {
        before.get_mut(piston).block = BlockType::Piston {
            facing,
            sticky,
            extended: true,
        };
        let head = before.at(piston, facing).expect("head");
        let (x, y, z) = before.pos(head);
        before.set_block(x, y, z, BlockType::PistonHead { facing, sticky });
    }
    // Test the same design with and without sticky pull.
    snapshot(before.clone(), piston, output);
    let extended = facing != direction;
    before.get_mut(piston).block = BlockType::Piston {
        facing,
        sticky: !sticky,
        extended,
    };
    snapshot(before, piston, output);
}

fn edges(output: &mut impl Write) {
    for facing in Facing::ALL {
        for extended in [false, true] {
            for sticky in [false, true] {
                let mut vm = RedstoneVM::new(4);
                let (x, y, z) = match facing {
                    Facing::North => (1, 1, 0),
                    Facing::South => (1, 1, 3),
                    Facing::East => (3, 1, 1),
                    Facing::West => (0, 1, 1),
                    Facing::Up => (1, 3, 1),
                    Facing::Down => (1, 0, 1),
                };
                vm.set_block(
                    x,
                    y,
                    z,
                    BlockType::Piston {
                        facing,
                        sticky,
                        extended,
                    },
                );
                let piston = vm.idx(x, y, z);
                snapshot(vm, piston, output);
            }
        }
    }
}

fn malformed_heads(output: &mut impl Write) {
    for head in [
        BlockType::Air,
        BlockType::Immovable,
        BlockType::RedstoneWire,
        BlockType::PistonHead {
            facing: Facing::West,
            sticky: false,
        },
    ] {
        let mut vm = RedstoneVM::new(8);
        vm.set_block(
            1,
            1,
            1,
            BlockType::Piston {
                facing: Facing::East,
                sticky: true,
                extended: true,
            },
        );
        vm.set_block(2, 1, 1, head);
        vm.set_block(3, 1, 1, BlockType::Slime);
        let piston = vm.idx(1, 1, 1);
        snapshot(vm, piston, output);
    }
}

#[test]
#[ignore = "local native-to-JVM piston motion fixture export, not a CI benchmark"]
fn export_native_piston_motion() {
    let path = std::env::var_os("VLSI_PISTON_MOTION_FIXTURES").expect("fixture path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new file");
    let mut output = BufWriter::new(file);
    output.write_all(b"VMOT\x01\0\0\0").expect("header");
    visit_cases(|vm, _, direction, piston| from_plan(vm, direction, piston, &mut output));
    edges(&mut output);
    malformed_heads(&mut output);
    output.flush().expect("fixture");
}
