//! Native settle budgets on fixed recursive boards, with a full diagnostic
//! tree (not a save or restart format). All ChipSim instances run their VM.
use super::inventory_snapshots::word;
use super::nested_child_snapshots::{child_state, circuit, definitions};
use super::nested_wire_snapshots::cell_state;
use super::*;
use crate::compile::ChipSim;

const CHANNELS: [u16; 5] = [0, 3, 6, 7, u16::MAX];
const BUDGETS: [u32; 7] = [0, 1, 2, 4, 8, 16, 32];

fn wrapper(child_vm: RedstoneVM, budget: u32) -> RedstoneVM {
    let ports = vec![
        NestedPort {
            label: "IN".into(),
            x: 1,
            y: 2,
            z: 3,
            mode: PortMode::Input,
        },
        NestedPort {
            label: "AUX".into(),
            x: 2,
            y: 2,
            z: 2,
            mode: PortMode::Input,
        },
        NestedPort {
            label: "OUT".into(),
            x: 8,
            y: 2,
            z: 3,
            mode: PortMode::Output,
        },
        NestedPort {
            label: "SIDE".into(),
            x: 2,
            y: 2,
            z: 4,
            mode: PortMode::Output,
        },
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
    let chip = NestedChip {
        slot: 9,
        ports,
        budget,
        sim: ChipSim::new(child_vm, ins, outs, None),
        left: budget,
        settled_on: Default::default(),
    };
    let pin = |label: &str| NestedPin::Chip {
        slot: 9,
        label: label.to_owned(),
    };
    let face = |f: Facing| f.index() as u8;
    let routes = vec![
        (NestedPin::In(face(Facing::West)), pin("IN")),
        (NestedPin::In(face(Facing::North)), pin("AUX")),
        (pin("OUT"), NestedPin::Out(face(Facing::East))),
        (pin("SIDE"), NestedPin::Out(face(Facing::South))),
    ];
    let mut vm = RedstoneVM::new(16);
    vm.set_block(1, 2, 3, BlockType::Port(PortMode::Input));
    vm.set_block(2, 2, 2, BlockType::Port(PortMode::Input));
    vm.set_block(2, 2, 4, BlockType::Port(PortMode::Output));
    vm.set_block(2, 2, 3, BlockType::Alu);
    for x in 3..=6 {
        vm.set_block(x, 2, 3, BlockType::Cable);
    }
    vm.set_block(7, 2, 3, BlockType::RedstonePort { output: true });
    vm.set_block(8, 2, 3, BlockType::Port(PortMode::Output));
    vm.set_nested(2, 2, 3, NestedAlu::new(vec![chip], routes));
    vm
}

fn simple_leaf() -> RedstoneVM {
    let mut vm = RedstoneVM::new(16);
    vm.set_block(1, 2, 3, BlockType::Port(PortMode::Input));
    vm.set_block(2, 2, 2, BlockType::Port(PortMode::Input));
    for x in 2..=7 {
        vm.set_block(x, 2, 3, BlockType::RedstoneWire);
    }
    vm.set_block(2, 2, 4, BlockType::Port(PortMode::Output));
    vm.set_block(8, 2, 3, BlockType::Port(PortMode::Output));
    vm
}

pub(crate) fn board(case: u32) -> RedstoneVM {
    if case >= 48 {
        // All-positive tier budgets make deep quiescence observable rather
        // than testing only circuits with indefinitely exhausted children.
        let mut vm = simple_leaf();
        for _ in 0..2 + case % 2 {
            vm = wrapper(vm, 16);
        }
        return vm;
    }
    let mut vm = circuit(case);
    // Keep an actual leaf-only case and exercise two and three levels.
    let budgets = [0, 1, 2, 4, 8];
    for depth in 0..case % 3 {
        vm = wrapper(
            vm,
            budgets[(case as usize + depth as usize) % budgets.len()],
        );
    }
    vm
}

pub(crate) fn keyed_board(table_capable: bool) -> RedstoneVM {
    fn install_keys(vm: &mut RedstoneVM, prefix: &str, table_capable: bool) {
        for (&index, alu) in vm.nested.iter_mut() {
            for child in &mut alu.chips {
                let key = format!("{prefix}:{index}:{}", child.slot);
                let mut definition = child.sim.vm_mut().clone();
                if definition.nested.is_empty() && !table_capable {
                    // Otherwise the simple leaf can adopt a lookup table.
                    definition.set_block(
                        3,
                        2,
                        3,
                        BlockType::Observer {
                            facing: Facing::West,
                        },
                    );
                }
                install_keys(&mut definition, &key, table_capable);
                *child = NestedChip::new(
                    child.slot,
                    child.ports.clone(),
                    child.budget,
                    definition,
                    &key,
                );
            }
        }
    }
    let mut vm = board(49);
    install_keys(
        &mut vm,
        if table_capable {
            "nested:tabular"
        } else {
            "nested:stepped"
        },
        table_capable,
    );
    vm
}

fn inspect_tree(out: &mut Vec<u8>, vm: &mut RedstoneVM) {
    if vm.nested.is_empty() {
        return;
    }
    let mut alus: Vec<_> = vm.nested.keys().copied().collect();
    alus.sort_unstable();
    word(out, alus.len() as u32);
    for &index in &alus {
        word(out, index);
        word(out, u32::from(vm.dirty.contains(&index)));
        word(out, u32::from(vm.unstable.contains(&index)));
        for f in Facing::ALL {
            for channel in CHANNELS {
                let level = vm
                    .buses
                    .as_ref()
                    .and_then(|b| {
                        let run = b.alu_runs.get(&index)?[f.index()]?;
                        b.levels[run].get(channel as usize).copied()
                    })
                    .unwrap_or(0);
                word(out, u32::from(level));
            }
        }
    }
    word(out, vm.nested.values().map(|a| a.chips.len() as u32).sum());
    for index in alus {
        let alu = vm.nested.get_mut(&index).unwrap();
        for (child, &pending) in alu.chips.iter_mut().zip(&alu.pending) {
            child_state(out, child, pending);
            let mut subtree = Vec::new();
            inspect_tree(&mut subtree, child.sim.vm_mut());
            word(out, (subtree.len() / 4) as u32);
            out.extend(subtree);
        }
    }
}

fn serialize(out: &mut Vec<u8>, mut vm: RedstoneVM, case: u32) {
    word(out, vm.size);
    word(out, vm.active.len() as u32);
    for &index in &vm.active {
        word(out, index);
    }
    cell_state(out, &vm);
    let (alus, routes, children) = definitions(&mut vm);
    word(out, alus.len() as u32);
    for index in alus {
        word(out, index);
    }
    word(out, (routes.len() / 4) as u32);
    out.extend(routes);
    word(out, (children.len() / 4) as u32);
    out.extend(children);
    word(out, CHANNELS.len() as u32);
    for ch in CHANNELS {
        word(out, u32::from(ch));
    }
    let inputs: Vec<_> = vm
        .active
        .iter()
        .copied()
        .filter(|&i| matches!(vm.get(i).block, BlockType::Port(PortMode::Input)))
        .collect();
    word(out, 60);
    for batch in 0..60 {
        let new_tick = batch % (1 + case % 4) == 0;
        word(out, u32::from(new_tick));
        if new_tick {
            vm.new_tick();
        }
        let budget = BUDGETS[(batch as usize + case as usize) % BUDGETS.len()];
        word(out, budget);
        if batch % 3 == 0 {
            word(out, inputs.len() as u32);
            for (p, &index) in inputs.iter().enumerate() {
                let (x, y, z) = vm.pos(index);
                let power = match (batch / 3 + p as u32 + case) % 5 {
                    0..=1 => 15,
                    2 => 6,
                    _ => 0,
                };
                vm.set_port_input(x, y, z, power);
                word(out, index);
                word(out, u32::from(power));
            }
        } else {
            word(out, 0);
        }
        let steps = vm.settle(budget);
        word(out, steps);
        word(out, u32::from(vm.quiet));
        word(out, u32::from(vm.tick > 0));
        cell_state(out, &vm);
        let mut tree = Vec::new();
        inspect_tree(&mut tree, &mut vm);
        word(out, (tree.len() / 4) as u32);
        out.extend(tree);
    }
}

#[test]
#[ignore = "local generated JVM recursive settle fixture"]
fn export_native_recursive_settle() {
    let path = std::env::var_os("VLSI_NESTED_RECURSIVE").expect("output path");
    let mut out = Vec::new();
    word(&mut out, 0x52534c56);
    word(&mut out, 1);
    for case in 0..60 {
        serialize(&mut out, board(case), case);
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn three_nested_boards_settle_and_resume_after_a_changed_input() {
    let mut vm = board(49);
    for level in [15, 0] {
        vm.set_port_input(1, 2, 3, level);
        for _ in 0..16 {
            vm.new_tick();
            vm.settle(128);
            if vm.quiet {
                break;
            }
        }
        assert!(vm.quiet);
        assert_eq!(vm.get_port_output(8, 2, 3), if level == 0 { 0 } else { 10 });
        assert_eq!(vm.settle(32), 0);
    }
}

pub(in super::super) mod resident;
