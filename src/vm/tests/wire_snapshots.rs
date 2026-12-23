//! Export actual wire passes for the separately compiled JVM fixture runner.
//! Only the ignored local test writes a file; production VM is untouched.

use super::*;
use std::io::{BufWriter, Write};

fn integer(output: &mut impl Write, value: usize) {
    output
        .write_all(&u32::try_from(value).expect("fixture integer").to_le_bytes())
        .expect("fixture write");
}

fn snapshot(vm: &RedstoneVM, output: &mut impl Write) {
    let mut before = vm.clone();
    before.shape_wire();
    before.strong_power();
    let wires: Vec<_> = before
        .wires
        .iter()
        .copied()
        .filter(|&index| before.get(index).is_wire())
        .collect();
    let sources: Vec<_> = wires
        .iter()
        .map(|&index| usize::from(before.received(index, false)))
        .collect();
    let mut offsets = vec![0];
    let mut links = Vec::new();
    for &index in &wires {
        links.extend(before.wire_links(index).map(|neighbor| {
            wires
                .binary_search(&neighbor)
                .expect("active wire neighbor")
        }));
        offsets.push(links.len());
    }
    before.settle_wire();
    let mut stepped = vm.clone();
    stepped.step();
    integer(output, wires.len());
    integer(output, links.len());
    for value in sources.into_iter().chain(offsets).chain(links) {
        integer(output, value);
    }
    for index in wires {
        let expected = before.get(index).power;
        assert_eq!(expected, stepped.get(index).power, "native full step");
        integer(output, usize::from(expected));
    }
}

fn lines(size: u32) -> RedstoneVM {
    let mut vm = RedstoneVM::new(size);
    for z in 0..size {
        for x in 0..size {
            let block = if z % 2 == 0 {
                if x == 0 {
                    LEVER_ON
                } else if x % 15 == 0 {
                    repeater(2)
                } else {
                    BlockType::RedstoneWire
                }
            } else {
                BlockType::Solid
            };
            vm.set_block(x, 0, z, block);
        }
    }
    vm
}

fn stairs() -> RedstoneVM {
    let mut vm = RedstoneVM::new(16);
    vm.set_block(0, 0, 0, LEVER_ON);
    vm.set_block(1, 0, 0, BlockType::RedstoneWire);
    vm.set_block(2, 0, 0, BlockType::Solid);
    vm.set_block(2, 1, 0, BlockType::RedstoneWire);
    vm.set_block(3, 0, 0, BlockType::RedstoneWire);
    vm.set_block(3, 0, 1, BlockType::RedstoneWire);
    vm.set_block(3, 0, 2, BlockType::RedstoneWire);
    vm.set_block(4, 0, 2, LEVER_ON);
    vm.set_block(8, 0, 8, BlockType::RedstoneWire);
    vm
}

#[test]
#[ignore = "local native-to-JVM fixture export, not a CI benchmark"]
fn export_native_wire_snapshots() {
    let path = std::env::var_os("VLSI_WIRE_FIXTURES").expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new fixture file");
    let mut output = BufWriter::new(file);
    output.write_all(b"VWIR\x01\0\0\0").expect("header");
    visit_snapshots(|vm| snapshot(vm, &mut output));
    output.flush().expect("fixture output");
}

pub(super) fn visit_snapshots(mut visit: impl FnMut(&RedstoneVM)) {
    visit(&RedstoneVM::new(16));
    let mut vm = stairs();
    visit(&vm);
    vm.step();
    vm.set_block(1, 1, 0, BlockType::Solid); // cuts the climb
    visit(&vm);
    vm.step();
    vm.set_block(3, 0, 1, BlockType::Air); // removes an active node
    visit(&vm);
    for size in [16, 64, 256] {
        let mut vm = lines(size);
        for tick in 0..8 {
            if tick == 4 {
                vm.set_block(0, 0, 0, BlockType::Air); // source removal
            }
            visit(&vm);
            vm.step();
        }
    }
}

fn topology_snapshot(vm: &RedstoneVM, output: &mut impl Write) {
    // Only native is_wire/is_solid flags: no duplicated block-type table.
    let cells: Vec<_> = vm
        .active
        .iter()
        .filter_map(|&index| {
            let cell = vm.get(index);
            if cell.is_wire() {
                Some((index, 1))
            } else if cell.is_solid() {
                Some((index, 2))
            } else {
                None
            }
        })
        .collect();
    let wires: Vec<_> = cells
        .iter()
        .filter_map(|&(index, kind)| (kind == 1).then_some(index))
        .collect();
    let mut offsets = vec![0];
    let mut links = Vec::new();
    for &index in &wires {
        links.extend(
            vm.wire_links(index)
                .map(|neighbor| wires.binary_search(&neighbor).expect("wire neighbor")),
        );
        offsets.push(links.len());
    }
    integer(output, vm.size as usize);
    integer(output, cells.len());
    integer(output, wires.len() + offsets.len() + links.len() + 2);
    for &(index, _) in &cells {
        integer(output, index as usize);
    }
    for &(_, kind) in &cells {
        integer(output, kind);
    }
    integer(output, wires.len());
    integer(output, links.len());
    for index in wires {
        integer(output, index as usize);
    }
    for value in offsets.into_iter().chain(links) {
        integer(output, value);
    }
}

#[test]
#[ignore = "local native-to-JVM topology fixture export"]
fn export_native_wire_topology() {
    let path = std::env::var_os("VLSI_TOPOLOGY_FIXTURES").expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new topology fixture");
    let mut output = BufWriter::new(file);
    output.write_all(b"VTPL\x01\0\0\0").expect("header");
    // Prefix same as the attenuation fixture; JVM joins both by snapshot order.
    visit_snapshots(|vm| topology_snapshot(vm, &mut output));
    // Additional real sparse boards cover irregular topology and upper layers.
    let mut state = 0x55af6251u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for _ in 0..64 {
        let mut vm = RedstoneVM::new(16);
        for _ in 0..320 {
            let x = next() % 16;
            let z = next() % 16;
            let y = if next() % 2 == 0 { next() % 3 } else { 15 };
            let block = match next() % 6 {
                0 => BlockType::Solid,
                1 => BlockType::Immovable,
                2 => BlockType::RedstoneLamp,
                3 => BlockType::Air,
                _ => BlockType::RedstoneWire,
            };
            vm.set_block(x, y, z, block);
        }
        topology_snapshot(&vm, &mut output);
    }
    output.flush().expect("fixture output");
}

fn measure(vm: &mut RedstoneVM) -> f64 {
    let start = std::time::Instant::now();
    let length = std::time::Duration::from_secs(2);
    let mut count = 0u64;
    while start.elapsed() < length {
        std::hint::black_box(&mut *vm).settle_wire();
        std::hint::black_box(&*vm);
        count += 1;
    }
    start.elapsed().as_nanos() as f64 / count as f64
}

#[test]
#[ignore = "local timing only; excludes shape and strong-power preparation"]
fn benchmark_native_wire_passes() {
    for size in [16, 64, 256] {
        let mut vm = lines(size);
        // Match the final recorded pre-step snapshot for each board size.
        for tick in 0..7 {
            if tick == 4 {
                vm.set_block(0, 0, 0, BlockType::Air);
            }
            vm.step();
        }
        vm.shape_wire();
        vm.strong_power();
        measure(&mut vm);
        for round in 0..3 {
            println!(
                "native-spatial,{size},{},{round},{:.3}",
                vm.wires.len(),
                measure(&mut vm)
            );
        }
    }
}
