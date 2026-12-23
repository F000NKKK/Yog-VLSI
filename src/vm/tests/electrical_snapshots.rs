//! Real native Cell emissions and wire power passes; fixture tests only.
use super::*;
use std::io::{BufWriter, Write};

fn word(output: &mut impl Write, value: u32) {
    output
        .write_all(&value.to_le_bytes())
        .expect("fixture word");
}

fn count(output: &mut impl Write, value: usize) {
    word(output, u32::try_from(value).expect("fixture count"));
}

fn output(name: &str, header: &[u8]) -> BufWriter<std::fs::File> {
    let path = std::env::var_os(name).expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new fixture file");
    let mut output = BufWriter::new(file);
    output.write_all(header).expect("header");
    output
}

fn blocks() -> Vec<BlockType> {
    let mut blocks = vec![
        BlockType::Air,
        BlockType::Solid,
        BlockType::Transparent,
        BlockType::RedstoneWire,
        BlockType::RedstoneLamp,
        BlockType::RedstoneBlock,
        BlockType::Slime,
        BlockType::Honey,
        BlockType::Immovable,
        BlockType::Alu,
        BlockType::Cable,
        BlockType::Bus,
        BlockType::Port(PortMode::Input),
        BlockType::Port(PortMode::Output),
        BlockType::Port(PortMode::Bidirectional),
        BlockType::RedstonePort { output: true },
        BlockType::RedstonePort { output: false },
    ];
    for facing in Facing::ALL {
        blocks.extend([
            BlockType::RedstoneTorch {
                lit: true,
                attach: facing,
            },
            BlockType::RedstoneTorch {
                lit: false,
                attach: facing,
            },
            BlockType::Repeater {
                delay_ticks: 2,
                facing,
            },
            BlockType::Comparator {
                mode: ComparatorMode::Compare,
                facing,
            },
            BlockType::Comparator {
                mode: ComparatorMode::Subtract,
                facing,
            },
            BlockType::Observer { facing },
            BlockType::Lever {
                on: true,
                attach: facing,
            },
            BlockType::Lever {
                on: false,
                attach: facing,
            },
            BlockType::Button {
                pressed: true,
                attach: facing,
            },
            BlockType::Button {
                pressed: false,
                attach: facing,
            },
            BlockType::Piston {
                facing,
                sticky: true,
                extended: false,
            },
            BlockType::PistonHead {
                facing,
                sticky: false,
            },
            BlockType::Hopper { facing },
            BlockType::Dropper {
                facing,
                triggered: true,
            },
            BlockType::Container {
                slots: 27,
                solid: true,
                partner: Some(facing),
            },
            BlockType::Container {
                slots: 9,
                solid: false,
                partner: None,
            },
        ]);
    }
    for power in 0..=MAX_POWER {
        blocks.extend([
            BlockType::PressurePlate { power },
            BlockType::TargetBlock { power },
            BlockType::Source { power },
        ]);
    }
    blocks
}

fn cell_fields(cell: &Cell) -> [u32; 4] {
    [
        u32::try_from(cell.block.code()).expect("native fingerprint"),
        u32::from(cell.power),
        u32::from(cell.port_in),
        cell.watched,
    ]
}

fn electrical(cell: &Cell) -> [u32; 4] {
    let kind = if cell.is_wire() {
        1
    } else if cell.is_solid() {
        2
    } else {
        0
    };
    let mut mask = 0;
    let mut weak = 0;
    let mut strong = 0;
    for (index, facing) in Facing::ALL.into_iter().enumerate() {
        if cell.wire_connects(facing) {
            mask |= 1 << index;
        }
        let (w, s) = cell.emits(facing);
        weak |= u32::from(w) << (index * 4);
        strong |= u32::from(s) << (index * 4);
    }
    [kind, mask, weak, strong]
}

#[test]
#[ignore = "local native electrical fixture export"]
fn export_native_electrical_cells() {
    let mut output = output("VLSI_ELECTRICAL_FIXTURES", b"VELE\x01\0\0\0");
    for block in blocks() {
        for level in 0..=MAX_POWER {
            let mut cell = Cell::new(block);
            cell.power = level;
            cell.port_in = MAX_POWER - level;
            cell.watched = 0xf012_3456 ^ (u32::from(level) * 0x0011_1111);
            for value in cell_fields(&cell).into_iter().chain(electrical(&cell)) {
                word(&mut output, value);
            }
        }
    }
    output.flush().expect("fixture output");
}

fn rank(vm: &RedstoneVM, index: Option<u32>) -> u32 {
    index
        .and_then(|id| vm.active.binary_search(&id).ok())
        .map_or(u32::MAX, |position| {
            u32::try_from(position).expect("cell rank")
        })
}

fn phase_geometry(vm: &RedstoneVM, output: &mut impl Write) {
    for &index in &vm.active {
        for face in Facing::ALL {
            word(output, rank(vm, vm.at(index, face)));
        }
    }
    for &index in &vm.active {
        for vertical in [Facing::Up, Facing::Down] {
            for face in Facing::HORIZONTAL {
                word(
                    output,
                    rank(
                        vm,
                        vm.at(index, face).and_then(|side| vm.at(side, vertical)),
                    ),
                );
            }
        }
    }
}

fn phase_snapshot(vm: &RedstoneVM, output: &mut impl Write) {
    let mut native = vm.clone();
    let active = native.active.clone();
    count(output, active.len());
    word(output, native.size);
    for &index in &active {
        word(output, index);
    }
    for &index in &active {
        for value in cell_fields(native.get(index)) {
            word(output, value);
        }
    }
    for &index in &active {
        for value in electrical(native.get(index)) {
            word(output, value);
        }
    }
    phase_geometry(&native, output);
    native.shape_wire();
    native.strong_power();
    for &index in &active {
        let cell = native.get(index);
        word(
            output,
            if cell.is_wire() {
                u32::from(cell.points)
            } else {
                0
            },
        );
        word(
            output,
            if cell.is_solid() {
                u32::from(cell.strong)
            } else {
                0
            },
        );
        word(
            output,
            if cell.is_wire() {
                u32::from(native.received(index, false))
            } else {
                0
            },
        );
    }
    native.settle_wire();
    for &index in &active {
        word(
            output,
            if native.get(index).is_wire() {
                u32::from(native.get(index).power)
            } else {
                0
            },
        );
    }
    native.wire_power();
    for &index in &active {
        let cell = native.get(index);
        word(
            output,
            if cell.is_solid() {
                u32::from(cell.weak)
            } else {
                0
            },
        );
        word(output, u32::from(native.received(index, true)));
    }
}

#[test]
#[ignore = "local native electrical phases fixture export"]
fn export_native_electrical_phases() {
    let mut output = output("VLSI_PHASE_FIXTURES", b"VPHS\x01\0\0\0");
    super::wire_snapshots::visit_snapshots(|vm| phase_snapshot(vm, &mut output));
    let blocks = blocks();
    let mut state = 0x37a5_b671_u32;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for _ in 0..64 {
        let mut vm = RedstoneVM::new(16);
        for _ in 0..450 {
            let (x, y, z) = (random() % 16, random() % 4, random() % 16);
            let block = match random() % 5 {
                0 => BlockType::Solid,
                1 => blocks[random() as usize % blocks.len()],
                2 => BlockType::RedstoneLamp,
                _ => BlockType::RedstoneWire,
            };
            vm.set_block(x, y, z, block);
            if block != BlockType::Air {
                let index = vm.idx(x, y, z);
                let cell = vm.get_mut(index);
                cell.power = (random() % 16) as u8;
                cell.port_in = (random() % 16) as u8;
                cell.watched = random();
            }
        }
        phase_snapshot(&vm, &mut output);
    }
    output.flush().expect("fixture output");
}
