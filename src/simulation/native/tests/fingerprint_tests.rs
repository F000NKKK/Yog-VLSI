use super::*;
use std::hint::black_box;
use yog_script_native::YsCircuitFingerprint;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0100_0000_01b3;

fn legacy_parts(vm: &RedstoneVM) -> (u64, u64) {
    let mut untimed_hash = OFFSET;
    let mut hash = OFFSET;
    let mut mix = |value: u64| {
        hash = (hash ^ value).wrapping_mul(PRIME);
    };
    mix(vm.alu_changes);
    for &i in &vm.logic {
        let c = vm.get(i);
        let code = c.block.code();
        mix(code);
        let untimed = u64::from(c.power)
            | u64::from(c.strong) << 8
            | u64::from(c.weak) << 16
            | u64::from(i) << 32;
        mix(untimed | u64::from(c.timer) << 24);
        mix(u64::from(c.watched));
        untimed_hash = (untimed_hash ^ untimed ^ u64::from(c.watched) << 40 ^ code.rotate_left(17))
            .wrapping_mul(PRIME);
    }
    if vm.nested.values().any(|a| !a.stable) {
        mix(vm.tick);
    }
    (hash, untimed_hash ^ vm.alu_changes)
}

fn legacy_fingerprint(vm: &RedstoneVM, inputs: &[(u32, u32, u32)]) -> u64 {
    let mut hash = legacy_parts(vm).0 ^ u64::from(vm.quiet) << 63;
    for &(x, y, z) in inputs {
        let v = if vm.in_bounds(x as i32, y as i32, z as i32) {
            vm.get(vm.idx(x, y, z)).port_in
        } else {
            0
        };
        hash = (hash ^ u64::from(v)).wrapping_mul(PRIME);
    }
    hash
}

fn next(bits: &mut u64) -> u64 {
    *bits ^= *bits << 13;
    *bits ^= *bits >> 7;
    *bits ^= *bits << 17;
    *bits
}

#[test]
fn generated_digest_preserves_full_width_wrapping_and_rotation() {
    let mut bits = 0x930571a8345ff129;
    for _ in 0..65_536 {
        let full = next(&mut bits);
        let history = next(&mut bits);
        let code = next(&mut bits);
        let untimed = next(&mut bits);
        let timer = next(&mut bits) & 255;
        let watched = next(&mut bits);
        let changes = next(&mut bits);
        let value = YsCircuitFingerprint::new(full as i64, history as i64)
            .ys_IncludeCell(code as i64, untimed as i64, timer as i64, watched as i64)
            .ys_Finish(changes as i64);
        let expected = ((((full ^ code).wrapping_mul(PRIME) ^ (untimed | timer << 24))
            .wrapping_mul(PRIME))
            ^ watched)
            .wrapping_mul(PRIME);
        let secondary = (history ^ untimed ^ watched << 40 ^ code.rotate_left(17))
            .wrapping_mul(PRIME)
            ^ changes;
        assert_eq!(value.ys_Full() as u64, expected);
        assert_eq!(value.ys_Untimed() as u64, secondary);
        assert_eq!(
            value
                .ys_WithQuiet(i64::MIN)
                .ys_Mix(changes as i64)
                .ys_Full() as u64,
            (expected ^ (1u64 << 63) ^ changes).wrapping_mul(PRIME)
        );
    }
}

fn board(count: usize) -> RedstoneVM {
    let mut vm = RedstoneVM::new(32);
    let mut bits = 0x9357a1823477f987;
    for i in 0..count {
        let (x, y, z) = vm.pos(i as u32);
        let block = match i % 8 {
            0 => BlockType::RedstoneWire,
            1 => BlockType::Solid,
            2 => BlockType::RedstoneTorch {
                lit: i % 16 == 2,
                attach: Facing::Down,
            },
            3 => BlockType::Repeater {
                delay_ticks: 2,
                facing: Facing::West,
            },
            4 => BlockType::Comparator {
                mode: ComparatorMode::Subtract,
                facing: Facing::East,
            },
            5 => BlockType::Observer {
                facing: Facing::South,
            },
            6 => BlockType::Port(PortMode::Bidirectional),
            _ => BlockType::Source { power: 12 },
        };
        vm.set_block(x, y, z, block);
        let c = vm.get_mut(i as u32);
        c.power = next(&mut bits) as u8;
        c.strong = next(&mut bits) as u8;
        c.weak = next(&mut bits) as u8;
        c.timer = next(&mut bits) as u8;
        c.port_in = next(&mut bits) as u8;
        c.watched = next(&mut bits) as u32;
    }
    vm
}

#[test]
fn live_vm_fingerprints_match_legacy_with_nested_ticks_inputs_and_edits() {
    let inputs = [
        (0, 0, 0),
        (6, 0, 0),
        (31, 31, 31),
        (32, 1, 0),
        (u32::MAX, 0, 0),
    ];
    for count in [0, 1, 16, 256, 4096] {
        let mut vm = board(count);
        vm.set_block(31, 31, 31, BlockType::Alu);
        vm.set_nested(31, 31, 31, NestedAlu::new(Vec::new(), Vec::new()));
        let index = vm.idx(31, 31, 31);
        for stable in [false, true] {
            vm.nested.get_mut(&index).unwrap().stable = stable;
            for quiet in [false, true] {
                vm.quiet = quiet;
                for tick in [0, 1, 255, u64::MAX] {
                    vm.tick = tick;
                    vm.alu_changes = tick.rotate_left(33);
                    assert_eq!(vm.state_parts(), legacy_parts(&vm));
                    assert_eq!(vm.fingerprint(&inputs), legacy_fingerprint(&vm, &inputs));
                }
            }
        }
        // Topology/order changes and timer-only changes remain distinguishable.
        vm.set_block(0, 0, 0, BlockType::Air);
        vm.set_block(31, 0, 31, BlockType::RedstoneLamp);
        let i = vm.idx(31, 0, 31);
        vm.get_mut(i).timer = 255;
        assert_eq!(vm.state_parts(), legacy_parts(&vm));
    }
}

#[test]
#[ignore = "local release full VM state digest benchmark"]
fn circuit_fingerprint_cost() {
    use std::time::Instant;

    for count in [0, 16, 256, 4096, 32768] {
        let vm = board(count);
        let mut timings = [Vec::new(), Vec::new()];
        let iterations = (131072 / count.max(1)).clamp(128, 8192);
        for round in 0..7 {
            for mode in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                for _ in 0..iterations {
                    let vm = black_box(&vm);
                    let value = if mode == 0 {
                        legacy_parts(vm)
                    } else {
                        vm.state_parts()
                    };
                    black_box(value);
                }
                timings[mode].push(start.elapsed().as_nanos() as f64 / iterations as f64);
            }
        }
        for t in &mut timings {
            t.sort_by(f64::total_cmp);
        }
        eprintln!("{count}: {:.2} -> {:.2} ns", timings[0][3], timings[1][3]);
    }
}
