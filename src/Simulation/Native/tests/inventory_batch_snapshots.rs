//! Real native settle budget, including native timer skipping and quiet.
use super::inventory_snapshots::{cable_circuit, full_state, mixed_circuit, powered_circuit, word};
use super::*;

const BUDGETS: [u32; 6] = [0, 1, 2, 4, 8, 32];

pub(crate) fn initial(case: u32) -> RedstoneVM {
    let mut vm = if case < 24 {
        powered_circuit(case)
    } else if case < 48 {
        mixed_circuit(case)
    } else {
        cable_circuit(case)
    };
    // Only reachable inter-tick dropper timers; native count_down lists a
    // dropper twice, but no skip occurs while its single step is pending.
    let ids = vm.active.clone();
    for index in ids {
        if matches!(vm.get(index).block, BlockType::Dropper { .. }) {
            vm.get_mut(index).timer = 0;
        }
    }
    vm
}

fn write_case(out: &mut Vec<u8>, mut vm: RedstoneVM, case: u32) {
    word(out, vm.size);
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
    for batch in 0u32..36 {
        let budget = BUDGETS[(batch as usize + case as usize) % BUDGETS.len()];
        word(out, budget);
        if batch.is_multiple_of(3) {
            word(out, inputs.len() as u32);
            for (p, &index) in inputs.iter().enumerate() {
                let (x, y, z) = vm.pos(index);
                let power = match (batch / 3 + p as u32 + case) % 4 {
                    0 => 15,
                    1 => 8,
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
        full_state(out, &vm);
    }
}

#[test]
#[ignore = "local JVM inventory checkpoint parity fixture"]
fn export_native_inventory_batches() {
    let path = std::env::var_os("VLSI_INVENTORY_BATCHES").expect("output path");
    let mut out = Vec::new();
    word(&mut out, 0x424e4956);
    word(&mut out, 1);
    for case in 0..72 {
        write_case(&mut out, initial(case), case);
    }
    std::fs::write(path, out).unwrap();
}
