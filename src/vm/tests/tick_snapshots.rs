//! Complete per-tick native cell states for circuits without moving blocks,
//! inventories, cable/bus mutation or nested ALUs. No game or CI timings.
use super::*;
use std::io::{BufWriter, Write};

mod resident;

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

fn port_power(tick: usize, port: usize, scenario: usize) -> u8 {
    match (tick + port * 3 + scenario * 5) % 16 {
        0 => 15,
        5..=8 => 11,
        12..=14 => 15,
        _ => 0,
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
            let power = port_power(tick, port, scenario);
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

/// Independent bounded requests: compare native settle semantics, not just
/// individual steps. The fixture includes a previously-running clock.
#[test]
#[ignore = "local native settle batch fixture"]
fn export_native_settle_batches() {
    let path = std::env::var_os("VLSI_BATCH_FIXTURES").expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new batch fixture");
    let mut output = BufWriter::new(file);
    output.write_all(b"VBAT\x01\0\0\0").unwrap();
    let mut cases = vec![directed(), benchmark_board(16), benchmark_board(64)];
    cases.push(RedstoneVM::new(4));
    for (scenario, vm) in cases.iter_mut().enumerate() {
        let indices = vm.active.clone();
        let ports: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&i| {
                matches!(
                    vm.get(i).block,
                    BlockType::Port(PortMode::Input | PortMode::Bidirectional)
                )
            })
            .collect();
        for iteration in 0..24 {
            for (p, &index) in ports.iter().enumerate() {
                let (x, y, z) = vm.pos(index);
                vm.set_port_input(x, y, z, port_power(iteration, p, scenario));
            }
            // Only dispatch when the native VM is not already known quiet.
            if vm.quiet {
                continue;
            }
            let budget = [1, 2, 4, 8, 32][iteration % 5];
            count(&mut output, indices.len());
            word(&mut output, vm.size);
            word(&mut output, u32::from(vm.tick != 0));
            word(&mut output, budget);
            for &index in &indices {
                word(&mut output, index);
            }
            state(vm, &indices, &mut output);
            let steps = vm.settle(budget);
            word(&mut output, steps);
            word(&mut output, u32::from(vm.quiet));
            state(vm, &indices, &mut output);
        }
    }
    output.flush().unwrap();
}

// Same representative busy one-layer layout as the original baseline,
// but drive each row through an explicit input port and a periodic trace.
fn benchmark_board(size: u32) -> RedstoneVM {
    let mut vm = RedstoneVM::new(size);
    for z in 0..size {
        for x in 0..size {
            let block = if z % 2 == 0 {
                if x == 0 {
                    input()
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
        if z % 2 != 0 {
            for x in (0..size).step_by(4) {
                vm.set_block(x, 1, z, TORCH);
            }
        }
    }
    vm
}

#[test]
#[ignore = "local full tick benchmark fixture, compared before timing"]
fn export_native_tick_benchmark() {
    let path = std::env::var_os("VLSI_TICK_BENCH_FIXTURES").expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new fixture file");
    let mut output = BufWriter::new(file);
    output.write_all(b"VTIK\x01\0\0\0").expect("header");
    for size in [16, 64, 256] {
        trace(benchmark_board(size), 0, 24, &mut output);
    }
    output.flush().expect("fixture output");
}

fn measure(vm: &mut RedstoneVM, tick: &mut usize) -> f64 {
    let start = std::time::Instant::now();
    let length = std::time::Duration::from_secs(2);
    let mut count = 0u64;
    while start.elapsed() < length {
        for (port, z) in (0..vm.size).step_by(2).enumerate() {
            vm.set_port_input(0, 0, z, port_power(*tick, port, 0));
        }
        std::hint::black_box(&mut *vm).step();
        std::hint::black_box(&*vm);
        *tick += 1;
        count += 1;
    }
    start.elapsed().as_nanos() as f64 / count as f64
}

#[test]
#[ignore = "local full synchronous tick timing only"]
fn benchmark_native_static_ticks() {
    for size in [16, 64, 256] {
        let mut vm = benchmark_board(size);
        let mut tick = 0;
        measure(&mut vm, &mut tick);
        for round in 0..3 {
            println!(
                "native-tick,{size},{},{round},{:.3}",
                vm.active.len(),
                measure(&mut vm, &mut tick)
            );
        }
    }
}

/// Identical pre-step snapshots to the framed JVM benchmark; cloning the
/// snapshot is outside the measurement since a native VM is already resident.
#[test]
#[ignore = "local bounded settle benchmark, not a CI timing assertion"]
fn benchmark_native_settle_batches() {
    use std::time::{Duration, Instant};
    for (scenario, mut vm) in [directed(), benchmark_board(16), benchmark_board(64)]
        .into_iter()
        .enumerate()
    {
        let ports: Vec<_> = vm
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
        for iteration in 0..24 {
            for (p, &index) in ports.iter().enumerate() {
                let (x, y, z) = vm.pos(index);
                vm.set_port_input(x, y, z, port_power(iteration, p, scenario));
            }
            if vm.quiet {
                continue;
            }
            let budget = [1, 2, 4, 8, 32][iteration % 5];
            if budget != 8 {
                vm.settle(budget);
                continue;
            }
            let expected = vm.clone().settle(budget);
            for round in 0..4 {
                let wall = Instant::now();
                let mut elapsed = Duration::ZERO;
                let mut count = 0u64;
                while wall.elapsed() < Duration::from_millis(400) {
                    let mut sample = vm.clone();
                    let start = Instant::now();
                    let steps = std::hint::black_box(&mut sample).settle(budget);
                    elapsed += start.elapsed();
                    assert_eq!(steps, expected);
                    std::hint::black_box(sample);
                    count += 1;
                }
                if round > 0 {
                    println!(
                        "native-batch,{},{},{budget},{expected},{},{:.3}",
                        vm.size,
                        vm.active.len(),
                        round - 1,
                        elapsed.as_nanos() as f64 / count as f64
                    );
                }
            }
            break;
        }
    }
}
