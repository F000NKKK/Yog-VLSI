//! Full native parent and leaf-child ticks with independently replenished budgets.
use super::inventory_snapshots::word;
use super::nested_wire_snapshots::{bus_state, cell_state};
use super::*;
use crate::compile::ChipSim;

const SIZE: u32 = 16;

fn face(direction: Facing) -> u8 {
    direction.index() as u8
}

fn bus(direction: Facing, channel: u16) -> NestedPin {
    NestedPin::Bus {
        side: face(direction),
        channel,
    }
}

fn pin(slot: u8, label: &str) -> NestedPin {
    NestedPin::Chip {
        slot,
        label: label.to_owned(),
    }
}

fn child(slot: u8, budget: u32, kind: u32, warm: bool) -> NestedChip {
    let mut vm = RedstoneVM::new(8);
    vm.set_block(0, 0, 0, BlockType::Port(PortMode::Input));
    let out = match kind % 3 {
        0 => {
            vm.set_block(1, 0, 0, BlockType::RedstoneWire);
            vm.set_block(2, 0, 0, BlockType::Solid);
            vm.set_block(
                3,
                0,
                0,
                BlockType::RedstoneTorch {
                    lit: true,
                    attach: Facing::West,
                },
            );
            4
        }
        1 => {
            vm.set_block(
                1,
                0,
                0,
                BlockType::Repeater {
                    delay_ticks: 4,
                    facing: Facing::West,
                },
            );
            2
        }
        _ => {
            vm.set_block(1, 0, 0, BlockType::RedstoneWire);
            vm.set_block(
                2,
                0,
                0,
                BlockType::Observer {
                    facing: Facing::West,
                },
            );
            3
        }
    };
    vm.set_block(out, 0, 0, BlockType::Port(PortMode::Output));
    // Another independent path; the port list intentionally interleaves modes.
    vm.set_block(0, 0, 2, BlockType::Port(PortMode::Bidirectional));
    vm.set_block(1, 0, 2, BlockType::RedstoneWire);
    vm.set_block(2, 0, 2, BlockType::Port(PortMode::Output));
    if warm {
        vm.settle(16);
    }
    let port = |label: &str, x, z, mode| NestedPort {
        label: label.to_owned(),
        x,
        y: 0,
        z,
        mode,
    };
    let ports = vec![
        port("OUT", out, 0, PortMode::Output),
        port("AUX", 0, 2, PortMode::Bidirectional),
        port("IN", 0, 0, PortMode::Input),
        port("SIDE", 2, 2, PortMode::Output),
    ];
    let ins = ports
        .iter()
        .filter(|p| p.mode.inputs())
        .map(|p| (p.x, p.y, p.z))
        .collect();
    let outs = ports
        .iter()
        .filter(|p| p.mode.outputs())
        .map(|p| (p.x, p.y, p.z))
        .collect();
    NestedChip {
        slot,
        ports,
        budget,
        sim: ChipSim::new(vm, ins, outs, None), // actual VM backend, never table
        left: budget,
        settled_on: Default::default(),
    }
}

fn install(
    vm: &mut RedstoneVM,
    x: u32,
    chips: Vec<NestedChip>,
    wires: Vec<(NestedPin, NestedPin)>,
) {
    vm.set_block(x, 2, 3, BlockType::Alu);
    vm.set_nested(x, 2, 3, NestedAlu::new(chips, wires));
}

pub(super) fn circuit(case: u32) -> RedstoneVM {
    use Facing::{East, North, South, West};
    let mut vm = RedstoneVM::new(SIZE);
    for x in 3..=6 {
        vm.set_block(x, 2, 3, BlockType::Bus);
    }
    vm.set_block(1, 2, 3, BlockType::Port(PortMode::Input));
    vm.set_block(2, 2, 2, BlockType::Port(PortMode::Input));
    vm.set_block(2, 2, 4, BlockType::Port(PortMode::Output));
    vm.set_block(8, 2, 3, BlockType::Port(PortMode::Output));
    let channel = if case.is_multiple_of(2) { 0 } else { u16::MAX };
    let b = [0, 1, 2, 4, 8];
    let budget = |offset: usize| b[(case as usize + offset) % b.len()];
    let mut routes = vec![
        (NestedPin::In(face(West)), pin(7, "IN")),
        (NestedPin::In(face(North)), pin(7, "AUX")),
        (pin(7, "OUT"), pin(2, "IN")),
        (pin(7, "SIDE"), pin(2, "AUX")),
        (pin(2, "OUT"), pin(11, "IN")),
        (pin(2, "SIDE"), pin(11, "AUX")),
        (pin(2, "OUT"), NestedPin::Out(face(South))),
        (pin(11, "OUT"), bus(East, channel)),
        (pin(11, "SIDE"), bus(East, 6)),
    ];
    if case % 4 == 3 {
        // A later valid route supersedes the earlier route to the same input.
        routes.push((bus(East, 7), pin(7, "IN")));
    }
    install(
        &mut vm,
        2,
        vec![
            child(7, budget(0), 0, case.is_multiple_of(3)),
            child(2, budget(1), 1, case % 3 == 1),
            child(11, budget(2), 2, case % 3 == 2),
        ],
        routes,
    );
    install(
        &mut vm,
        7,
        vec![child(4, budget(3), case, case.is_multiple_of(3))],
        vec![
            (bus(West, channel), pin(4, "IN")),
            (bus(West, 6), pin(4, "AUX")),
            (pin(4, "OUT"), NestedPin::Out(face(East))),
            (pin(4, "SIDE"), bus(West, 7)),
        ],
    );
    vm
}

fn pin_words(out: &mut Vec<u8>, alu: &NestedAlu, pin: &NestedPin, source: bool) {
    match pin {
        NestedPin::In(f) | NestedPin::Out(f) => {
            word(out, 0);
            word(out, u32::from(*f));
            word(out, 0);
        }
        NestedPin::Bus { side, channel } => {
            word(out, 1);
            word(out, u32::from(*side));
            word(out, u32::from(*channel));
        }
        NestedPin::Chip { slot, label } => {
            let child = alu.chips.iter().position(|c| c.slot == *slot).unwrap();
            let port = alu.chips[child]
                .ports
                .iter()
                .filter(|p| {
                    if source {
                        p.mode.outputs()
                    } else {
                        p.mode.inputs()
                    }
                })
                .position(|p| p.label == *label)
                .unwrap();
            word(out, 2);
            word(out, child as u32);
            word(out, port as u32);
        }
    }
}

pub(super) fn definitions(vm: &mut RedstoneVM) -> (Vec<u32>, Vec<u8>, Vec<u8>) {
    let mut alus: Vec<_> = vm.nested.keys().copied().collect();
    alus.sort_unstable();
    let mut routes = Vec::new();
    let mut children = Vec::new();
    if alus.is_empty() {
        return (alus, routes, children);
    }
    for &index in &alus {
        let alu = &vm.nested[&index];
        for (src, sink) in &alu.wires {
            word(&mut routes, index);
            pin_words(&mut routes, alu, src, true);
            pin_words(&mut routes, alu, sink, false);
        }
    }
    word(
        &mut children,
        vm.nested.values().map(|a| a.chips.len() as u32).sum(),
    );
    for &index in &alus {
        for child in &mut vm.nested.get_mut(&index).unwrap().chips {
            child_frame(&mut children, index, child);
        }
    }
    (alus, routes, children)
}

fn child_frame(out: &mut Vec<u8>, owner: u32, child: &mut NestedChip) {
    let vm = child.sim.vm_mut();
    let inputs: Vec<_> = child
        .ports
        .iter()
        .filter(|p| p.mode.inputs())
        .map(|p| vm.idx(p.x, p.y, p.z))
        .collect();
    let outputs: Vec<_> = child
        .ports
        .iter()
        .filter(|p| p.mode.outputs())
        .map(|p| vm.idx(p.x, p.y, p.z))
        .collect();
    let (alus, routes, descendants) = definitions(vm);
    for x in [
        owner,
        child.budget,
        vm.size,
        vm.active.len() as u32,
        inputs.len() as u32,
        outputs.len() as u32,
        u32::from(vm.tick != 0),
        u32::from(vm.quiet),
        alus.len() as u32,
        (routes.len() / 4) as u32,
        (descendants.len() / 4) as u32,
    ] {
        word(out, x);
    }
    for &index in &vm.active {
        word(out, index);
    }
    cell_state(out, vm);
    for index in inputs.into_iter().chain(outputs) {
        word(out, index);
    }
    for index in alus {
        word(out, index);
    }
    out.extend(routes);
    out.extend(descendants);
}

pub(super) fn child_state(out: &mut Vec<u8>, child: &mut NestedChip, pending: bool) {
    let settled = child.settled_on.sample();
    let inputs = settled.unwrap_or_default();
    let vm = child.sim.vm_mut();
    word(out, (4 + inputs.len() + 2 + vm.active.len() * 8) as u32);
    for x in [
        child.left,
        u32::from(pending),
        u32::from(settled.is_some()),
        inputs.len() as u32,
    ] {
        word(out, x);
    }
    for &level in inputs {
        word(out, u32::from(level));
    }
    word(out, u32::from(vm.quiet));
    word(out, u32::from(vm.tick != 0));
    cell_state(out, vm);
}

fn serialize(out: &mut Vec<u8>, mut vm: RedstoneVM, case: u32) {
    word(out, SIZE);
    word(out, vm.active.len() as u32);
    for &index in &vm.active {
        word(out, index);
    }
    cell_state(out, &vm);
    let mut alus: Vec<_> = vm.nested.keys().copied().collect();
    alus.sort_unstable();
    word(out, alus.len() as u32);
    for &i in &alus {
        word(out, i);
    }
    word(out, vm.nested.values().map(|a| a.wires.len() as u32).sum());
    for &index in &alus {
        let alu = &vm.nested[&index];
        for (src, sink) in &alu.wires {
            word(out, index);
            pin_words(out, alu, src, true);
            pin_words(out, alu, sink, false);
        }
    }
    let mut children = Vec::new();
    word(
        &mut children,
        vm.nested.values().map(|a| a.chips.len() as u32).sum(),
    );
    for &index in &alus {
        for child in &mut vm.nested.get_mut(&index).unwrap().chips {
            child_frame(&mut children, index, child);
        }
    }
    word(out, (children.len() / 4) as u32);
    out.extend(children);
    let channels = [0, 6, 7, u16::MAX];
    word(out, channels.len() as u32);
    for channel in channels {
        word(out, u32::from(channel));
    }
    let inputs: Vec<_> = vm
        .active
        .iter()
        .copied()
        .filter(|&i| matches!(vm.get(i).block, BlockType::Port(PortMode::Input)))
        .collect();
    word(out, 72);
    for tick in 0..72 {
        let new_tick = tick % (1 + case % 5) == 0;
        word(out, u32::from(new_tick));
        if new_tick {
            vm.new_tick();
        }
        word(out, inputs.len() as u32);
        for (p, &index) in inputs.iter().enumerate() {
            let (x, y, z) = vm.pos(index);
            let power = match (tick / 3 + p as u32 + case) % 6 {
                0..=1 => 15,
                2 => 6,
                _ => 0,
            };
            vm.set_port_input(x, y, z, power);
            word(out, index);
            word(out, u32::from(power));
        }
        vm.step();
        cell_state(out, &vm);
        bus_state(out, &vm, &alus, &channels);
        for &index in &alus {
            word(out, u32::from(vm.unstable.contains(&index)));
            let alu = vm.nested.get_mut(&index).unwrap();
            word(out, alu.chips.len() as u32);
            for (child, &pending) in alu.chips.iter_mut().zip(&alu.pending) {
                child_state(out, child, pending);
            }
        }
    }
}

#[test]
#[ignore = "local generated JVM nested leaf chip fixture"]
fn export_native_nested_children() {
    let path = std::env::var_os("VLSI_NESTED_CHILDREN").expect("output path");
    let mut out = Vec::new();
    word(&mut out, 0x434c5356);
    word(&mut out, 1);
    for case in 0..48 {
        serialize(&mut out, circuit(case), case);
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn nested_leaf_budget_is_not_replenished_by_outer_steps() {
    let mut vm = circuit(1); // first child has exactly one step per server tick
    let index = vm.idx(2, 2, 3);
    vm.new_tick();
    vm.set_port_input(1, 2, 3, 15);
    vm.step();
    let child = &mut vm.nested.get_mut(&index).unwrap().chips[0];
    assert_eq!(child.left, 0);
    let ticks = child.sim.vm_mut().tick;
    for _ in 0..8 {
        vm.step();
    }
    let child = &mut vm.nested.get_mut(&index).unwrap().chips[0];
    assert_eq!(child.left, 0);
    assert_eq!(child.sim.vm_mut().tick, ticks);
    vm.new_tick();
    assert_eq!(vm.nested[&index].chips[0].left, 1);

    let mut zero = circuit(0);
    let index = zero.idx(2, 2, 3);
    zero.new_tick();
    zero.set_port_input(1, 2, 3, 15);
    zero.step();
    let alu = zero.nested.get_mut(&index).unwrap();
    assert!(alu.pending[0]);
    assert_eq!(alu.chips[0].left, 0);
    assert_eq!(alu.chips[0].sim.vm_mut().cell(0, 0, 0).port_in, 15);
}
