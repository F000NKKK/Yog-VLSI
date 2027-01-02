//! Exact oracle for the inventory mover phase, independent of the wire phase.
use super::*;

const ITEMS: [&str; 3] = ["minecraft:stone", "minecraft:egg", "minecraft:iron_pickaxe"];
const SIZE: u32 = 8;

fn chest(slots: u8, partner: Option<Facing>) -> BlockType {
    BlockType::Container {
        slots,
        solid: false,
        partner,
    }
}

fn hopper(facing: Facing) -> BlockType {
    BlockType::Hopper { facing }
}

fn dropper(facing: Facing) -> BlockType {
    BlockType::Dropper {
        facing,
        triggered: false,
    }
}

fn circuit(case: u32) -> RedstoneVM {
    let mut vm = RedstoneVM::new(SIZE);
    vm.set_block(1, 0, 1, hopper(Facing::East));
    vm.set_block(2, 0, 1, hopper(Facing::East));
    vm.set_block(3, 0, 1, chest(27, Some(Facing::East)));
    vm.set_block(4, 0, 1, chest(27, Some(Facing::West)));
    vm.set_block(1, 1, 1, chest(5, Some(Facing::East)));
    vm.set_block(2, 1, 1, chest(5, None)); // unpaired, despite adjacent first half
    vm.set_block(3, 0, 0, dropper(Facing::South));
    vm.set_block(4, 0, 0, dropper(Facing::North)); // ejection to the outside
    vm.set_block(5, 0, 5, hopper(Facing::Down)); // no target below
    vm.set_block(5, 1, 5, chest(5, None));
    vm.set_block(6, 0, 5, BlockType::RedstoneBlock); // locked hopper
                                                     // Distinct topology cases: reverse destination, missing reciprocal
                                                     // chest half, different slot counts and a zero-slot half.
    match case % 7 {
        4 => vm.set_block(2, 0, 1, hopper(Facing::West)),
        5 => vm.set_block(4, 0, 1, chest(1, None)),
        6 => vm.set_block(3, 0, 1, chest(0, Some(Facing::East))),
        _ => {}
    }
    for item in ITEMS {
        vm.item_index(item);
    }
    vm
}

fn next(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed >> 33
}

fn initialize(vm: &mut RedstoneVM, case: u32) {
    let mut seed = u64::from(case).wrapping_mul(0x9e3779b97f4a7c15);
    vm.rng = seed ^ u64::MAX;
    let ids = vm.active.clone();
    for index in ids {
        if let Some(slots) = vm.inventories.get_mut(&index) {
            for (slot, (id, count)) in slots.iter_mut().enumerate() {
                *id = (next(&mut seed) % 3) as u16;
                let max = max_stack(ITEMS[*id as usize]);
                *count = match case {
                    0 => 0,
                    1 => max,
                    2 => {
                        if slot == 0 {
                            max
                        } else {
                            0
                        }
                    }
                    3 => 255, // native set_items permits overfull imported slots
                    _ => match next(&mut seed) % 5 {
                        0 => 0,
                        1 => max - 1,
                        2 => max,
                        _ => (next(&mut seed) % u64::from(max) + 1) as u8,
                    },
                };
            }
        }
        if vm.get(index).holds_items() {
            vm.get_mut(index).timer = (next(&mut seed) % 5) as u8;
        }
    }
}

pub(super) fn word(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn slots(out: &mut Vec<u8>, vm: &RedstoneVM, index: u32) {
    let entries = vm.inventories.get(&index).map_or(&[][..], Vec::as_slice);
    word(out, entries.len() as u32);
    for &(id, count) in entries {
        word(out, u32::from(id));
        word(out, u32::from(count));
    }
}

fn state(out: &mut Vec<u8>, vm: &RedstoneVM) {
    out.extend(vm.rng.to_le_bytes());
    for &index in &vm.active {
        word(out, u32::from(vm.get(index).timer));
        word(out, u32::from(vm.fill(index)));
        slots(out, vm, index);
    }
}

fn serialize_case(out: &mut Vec<u8>, mut vm: RedstoneVM) {
    word(out, SIZE);
    word(out, vm.active.len() as u32);
    for &index in &vm.active {
        word(out, index);
        word(out, vm.get(index).block.code() as u32);
    }
    word(out, vm.items.len() as u32);
    for item in &vm.items {
        word(out, u32::from(max_stack(item)));
    }
    state(out, &vm);
    word(out, 24);
    for tick in 0..24 {
        let ids = vm.active.clone();
        for index in ids {
            // The component phase supplies the dropper trigger timer.
            if tick % 4 == 0 && matches!(vm.get(index).block, BlockType::Dropper { .. }) {
                vm.get_mut(index).timer = 2;
            }
            word(out, u32::from(vm.get(index).timer));
            word(out, u32::from(vm.received(index, true)));
        }
        vm.move_items();
        state(out, &vm);
    }
}

#[test]
#[ignore = "local JVM parity fixture"]
fn export_native_inventory() {
    let path = std::env::var_os("VLSI_INVENTORY_FIXTURES").expect("output path");
    let mut out = Vec::new();
    word(&mut out, 0x564e4956);
    word(&mut out, 1);
    for case in 0..128 {
        let mut vm = circuit(case);
        initialize(&mut vm, case);
        serialize_case(&mut out, vm);
    }
    std::fs::write(path, out).unwrap();
}

pub(super) fn powered_circuit(case: u32) -> RedstoneVM {
    let mut vm = circuit(case);
    vm.set_block(2, 0, 0, BlockType::Port(PortMode::Input));
    vm.set_block(4, 1, 0, BlockType::Port(PortMode::Input)); // quasi-connectivity
    vm.set_block(
        3,
        0,
        2,
        BlockType::Comparator {
            mode: if case.is_multiple_of(2) {
                ComparatorMode::Compare
            } else {
                ComparatorMode::Subtract
            },
            facing: Facing::North,
        },
    );
    vm.set_block(4, 0, 2, BlockType::Solid);
    vm.set_block(
        4,
        0,
        3,
        BlockType::Comparator {
            mode: ComparatorMode::Compare,
            facing: Facing::North,
        },
    );
    vm.set_block(2, 0, 2, BlockType::Port(PortMode::Input)); // subtract side
    vm.set_block(3, 0, 3, BlockType::RedstoneWire);
    vm.set_block(3, 0, 4, BlockType::Port(PortMode::Output));
    vm.set_block(4, 0, 4, BlockType::Port(PortMode::Output));
    initialize(&mut vm, if case == 3 { 128 } else { case });
    vm
}

pub(super) fn mixed_circuit(case: u32) -> RedstoneVM {
    let mut vm = powered_circuit(case);
    // Each variant leaves all inventory block IDs fixed while changing
    // other dense ranks, or explicitly attempting a blocked move.
    let (x, y, z, facing, sticky) = match case % 6 {
        0 => {
            vm.set_block(1, 0, 3, BlockType::Solid);
            vm.set_block(2, 0, 3, BlockType::RedstoneWire);
            (0, 0, 3, Facing::East, true)
        }
        1 => {
            vm.set_block(6, 0, 5, BlockType::Air);
            vm.set_block(3, 0, 5, BlockType::RedstoneBlock);
            (2, 0, 5, Facing::East, true)
        }
        2 => {
            vm.set_block(6, 0, 5, BlockType::Air);
            vm.set_block(3, 0, 5, BlockType::Solid);
            vm.set_block(
                3,
                1,
                5,
                BlockType::Lever {
                    on: true,
                    attach: Facing::Down,
                },
            );
            (2, 0, 5, Facing::East, true)
        }
        3 => (0, 0, 1, Facing::East, false), // hopper cannot move
        4 => (5, 0, 3, Facing::West, false), // break comparator
        _ => {
            vm.set_block(5, 0, 6, BlockType::Slime);
            (5, 0, 7, Facing::North, true) // blocked by inventory
        }
    };
    vm.set_block(
        x,
        y,
        z,
        BlockType::Piston {
            facing,
            sticky,
            extended: false,
        },
    );
    vm.set_block(x, y + 1, z, BlockType::Port(PortMode::Input));
    vm
}

/// Disconnected runs sharing an output, multi-source branches and movable
/// cables/ports. Retain the inventory/clock cases in the lower layers.
pub(super) fn cable_circuit(case: u32) -> RedstoneVM {
    let mut vm = mixed_circuit(case);
    let input = BlockType::RedstonePort { output: false };
    let output = BlockType::RedstonePort { output: true };
    for x in [1, 2, 4, 5] {
        vm.set_block(x, 3, 2, BlockType::Cable);
    }
    vm.set_block(0, 3, 2, input);
    vm.set_block(6, 3, 2, input);
    vm.set_block(2, 3, 3, input);
    vm.set_block(0, 3, 1, BlockType::Port(PortMode::Input));
    vm.set_block(6, 3, 1, BlockType::Port(PortMode::Input));
    vm.set_block(2, 3, 4, BlockType::Port(PortMode::Input));
    vm.set_block(3, 3, 2, output);
    vm.set_block(3, 3, 1, BlockType::Port(PortMode::Output));
    vm.set_block(
        3,
        3,
        3,
        BlockType::Repeater {
            delay_ticks: 2,
            facing: Facing::North,
        },
    );
    vm.set_block(
        3,
        4,
        2,
        BlockType::Observer {
            facing: Facing::Down,
        },
    );
    vm.set_block(
        3,
        2,
        2,
        BlockType::RedstoneTorch {
            lit: true,
            attach: Facing::Up,
        },
    );
    vm.set_block(5, 3, 3, output);
    vm.set_block(5, 3, 4, dropper(Facing::North));
    vm.set_items(5, 3, 4, &[(0, ITEMS[1].into(), 5)]);
    vm.set_block(4, 3, 3, hopper(Facing::Down));
    vm.set_block(4, 2, 3, chest(3, None));
    vm.set_items(4, 3, 3, &[(0, ITEMS[0].into(), 8)]);
    vm.set_block(7, 7, 7, output);
    let isolated = vm.idx(7, 7, 7);
    vm.get_mut(isolated).power = 9;
    match case % 4 {
        0 => {
            vm.set_block(
                1,
                3,
                1,
                BlockType::Piston {
                    facing: Facing::South,
                    sticky: true,
                    extended: false,
                },
            );
            vm.set_block(1, 4, 1, BlockType::Port(PortMode::Input));
        }
        1 => {
            // Moving an output port disconnects it from its cable.
            vm.set_block(
                3,
                4,
                2,
                BlockType::Piston {
                    facing: Facing::Down,
                    sticky: true,
                    extended: false,
                },
            );
            vm.set_block(3, 5, 2, BlockType::Port(PortMode::Input));
        }
        2 => {
            // A source-free run must clear a transported nonzero level.
            vm.set_block(6, 6, 6, BlockType::Cable);
            vm.set_block(5, 6, 6, output);
            let cable = vm.idx(6, 6, 6);
            let port = vm.idx(5, 6, 6);
            vm.get_mut(cable).power = 13;
            vm.get_mut(port).power = 13;
        }
        _ => {
            // Two branches of one run, including a duplicate input contact.
            vm.set_block(1, 3, 3, BlockType::Cable);
            vm.set_block(1, 4, 3, BlockType::Cable);
            vm.set_block(2, 4, 3, BlockType::Cable);
        }
    }
    vm
}

pub(super) fn full_state(out: &mut Vec<u8>, vm: &RedstoneVM) {
    word(out, vm.active.len() as u32);
    for &index in &vm.active {
        word(out, index);
    }
    for &index in &vm.active {
        let c = vm.get(index);
        for value in [
            c.block.code() as u32,
            u32::from(c.power),
            u32::from(c.strong),
            u32::from(c.weak),
            u32::from(c.timer),
            u32::from(c.port_in),
            c.watched,
            u32::from(c.points),
        ] {
            word(out, value);
        }
    }
    state(out, vm);
}

fn serialize_ticks(out: &mut Vec<u8>, mut vm: RedstoneVM, case: u32) {
    word(out, SIZE);
    word(out, vm.items.len() as u32);
    for item in &vm.items {
        word(out, u32::from(max_stack(item)));
    }
    full_state(out, &vm);
    let inputs: Vec<_> = vm
        .active
        .iter()
        .copied()
        .filter(|&i| matches!(vm.get(i).block, BlockType::Port(PortMode::Input)))
        .collect();
    word(out, 36);
    for tick in 0..36 {
        word(out, inputs.len() as u32);
        for (port, &index) in inputs.iter().enumerate() {
            let (x, y, z) = vm.pos(index);
            let power = match (tick + port as u32 * 3 + case) % 12 {
                0..=3 => 15,
                7..=8 => 8,
                _ => 0,
            };
            vm.set_port_input(x, y, z, power);
            word(out, index);
            word(out, u32::from(power));
        }
        vm.step();
        full_state(out, &vm);
    }
}

#[test]
#[ignore = "local JVM full-tick parity fixture"]
fn export_native_inventory_ticks() {
    let path = std::env::var_os("VLSI_INVENTORY_TICKS").expect("output path");
    let mut out = Vec::new();
    word(&mut out, 0x544e4956);
    word(&mut out, 2);
    for case in 0..64 {
        serialize_ticks(&mut out, powered_circuit(case), case);
    }
    for case in 64..112 {
        serialize_ticks(&mut out, mixed_circuit(case), case);
    }
    for case in 112..136 {
        serialize_ticks(&mut out, cable_circuit(case), case);
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn analog_runs_publish_in_native_order_after_readers() {
    let mut vm = RedstoneVM::new(8);
    let input = BlockType::RedstonePort { output: false };
    let output = BlockType::RedstonePort { output: true };
    vm.set_block(0, 0, 0, BlockType::Port(PortMode::Input));
    vm.set_block(1, 0, 0, input);
    vm.set_block(2, 0, 0, BlockType::Cable);
    vm.set_block(3, 0, 0, output);
    vm.set_block(4, 0, 0, BlockType::Cable);
    vm.set_block(5, 0, 0, input);
    vm.set_block(6, 0, 0, BlockType::Port(PortMode::Input));
    vm.set_block(3, 0, 1, BlockType::Port(PortMode::Output));
    vm.set_port_input(0, 0, 0, 15);
    vm.set_port_input(6, 0, 0, 6);
    vm.step();
    assert_eq!(vm.cell(2, 0, 0).power, 15);
    assert_eq!(vm.cell(4, 0, 0).power, 6);
    assert_eq!(vm.cell(3, 0, 0).power, 6, "last run, not global max");
    assert_eq!(vm.get_port_output(3, 0, 1), 0);
    vm.set_port_input(6, 0, 0, 0);
    vm.step();
    assert_eq!(vm.get_port_output(3, 0, 1), 6, "read before cable publish");
    assert_eq!(vm.cell(4, 0, 0).power, 0);
    assert_eq!(vm.cell(3, 0, 0).power, 0);
    vm.set_block(2, 0, 0, BlockType::Air);
    vm.set_block(4, 0, 0, BlockType::Air);
    let output_index = vm.idx(3, 0, 0);
    vm.get_mut(output_index).power = 9;
    vm.step();
    assert_eq!(vm.cell(3, 0, 0).power, 9, "isolated output retains power");
}
