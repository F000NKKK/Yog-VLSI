//! Complete per-tick native cell states for circuits without moving blocks,
//! inventories, cable/bus mutation or nested ALUs. No game or CI timings.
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

fn state(vm: &RedstoneVM, indices: &[u32], output: &mut impl Write) {
    assert_eq!(vm.active, indices, "only static geometry in this stage");
    for &index in indices {
        let c = vm.get(index);
        for value in [
            u32::try_from(c.block.code()).expect("native fingerprint"),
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

fn trace(mut vm: RedstoneVM, scenario: usize, steps: usize, output: &mut impl Write) {
    let indices = vm.active.clone();
    let ports: Vec<_> = indices
        .iter()
        .enumerate()
        .filter(|&(_, &index)| {
            matches!(
                vm.get(index).block,
                BlockType::Port(PortMode::Input | PortMode::Bidirectional)
            )
        })
        .map(|(rank, &index)| (rank, index))
        .collect();
    count(output, indices.len());
    word(output, vm.size);
    count(output, steps);
    for &index in &indices {
        word(output, index);
    }
    state(&vm, &indices, output);
    for tick in 0..steps {
        count(output, ports.len());
        for (port, &(rank, index)) in ports.iter().enumerate() {
            let phase = (tick + port * 3 + scenario * 5) % 16;
            let power = match phase {
                0 => 15,
                5..=8 => 11,
                12..=14 => 15,
                _ => 0,
            };
            let (x, y, z) = vm.pos(index);
            vm.set_port_input(x, y, z, power);
            count(output, rank);
            word(output, u32::from(power));
        }
        vm.step();
        state(&vm, &indices, output);
    }
}

fn input() -> BlockType {
    BlockType::Port(PortMode::Input)
}
fn output_port() -> BlockType {
    BlockType::Port(PortMode::Output)
}

fn directed() -> RedstoneVM {
    let mut vm = RedstoneVM::new(16);
    // Short pulse / delay / wire output, watched by an observer.
    vm.set_block(0, 0, 0, input());
    vm.set_block(1, 0, 0, repeater(4));
    line(&mut vm, 0, 2, 5);
    vm.set_block(5, 0, 0, output_port());
    vm.set_block(
        3,
        0,
        1,
        BlockType::Observer {
            facing: Facing::North,
        },
    );
    vm.set_block(3, 0, 2, BlockType::RedstoneLamp);
    // Repeater lock from the northern side through a second repeater.
    vm.set_block(0, 0, 5, input());
    vm.set_block(1, 0, 5, repeater(2));
    vm.set_block(1, 0, 3, input());
    vm.set_block(
        1,
        0,
        4,
        BlockType::Repeater {
            delay_ticks: 1,
            facing: Facing::North,
        },
    );
    vm.set_block(2, 0, 5, output_port());
    // Comparator side signal, subtracting and comparing.
    for (z, mode) in [(8, ComparatorMode::Subtract), (12, ComparatorMode::Compare)] {
        vm.set_block(0, 0, z, input());
        vm.set_block(
            1,
            0,
            z,
            BlockType::Comparator {
                mode,
                facing: Facing::West,
            },
        );
        vm.set_block(1, 0, z - 2, input());
        vm.set_block(1, 0, z - 1, BlockType::RedstoneWire);
        vm.set_block(2, 0, z, output_port());
    }
    // Wall torch sees its port-backed support directly.
    vm.set_block(8, 0, 8, input());
    vm.set_block(
        9,
        0,
        8,
        BlockType::RedstoneTorch {
            lit: true,
            attach: Facing::West,
        },
    );
    vm.set_block(9, 1, 8, BlockType::Solid);
    vm.set_block(10, 1, 8, BlockType::RedstoneWire);
    vm.set_block(11, 1, 8, BlockType::Port(PortMode::Bidirectional));
    vm
}

#[test]
#[ignore = "local native synchronous tick fixture"]
fn export_native_ticks() {
    let path = std::env::var_os("VLSI_TICK_FIXTURES").expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new fixture file");
    let mut output = BufWriter::new(file);
    output.write_all(b"VTIK\x01\0\0\0").expect("header");
    trace(directed(), 0, 48, &mut output);
    let mut state = 0x74a9_6fe3u32;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for scenario in 1..=16 {
        let mut vm = RedstoneVM::new(16);
        for _ in 0..220 {
            let x = random() % 16;
            let z = random() % 16;
            let y = random() % 2;
            let face = Facing::HORIZONTAL[random() as usize % 4];
            let block = match random() % 12 {
                0 => BlockType::Solid,
                1 => BlockType::RedstoneTorch {
                    lit: true,
                    attach: face,
                },
                2 => BlockType::Repeater {
                    delay_ticks: (random() % 4 + 1) as u8,
                    facing: face,
                },
                3 => BlockType::Comparator {
                    mode: if random() % 2 == 0 {
                        ComparatorMode::Compare
                    } else {
                        ComparatorMode::Subtract
                    },
                    facing: face,
                },
                4 => BlockType::Observer { facing: face },
                5 => BlockType::RedstoneLamp,
                6 => input(),
                7 => output_port(),
                8 => BlockType::RedstoneBlock,
                _ => BlockType::RedstoneWire,
            };
            vm.set_block(x, y, z, block);
        }
        trace(vm, scenario, 24, &mut output);
    }
    output.flush().expect("fixture output");
}
