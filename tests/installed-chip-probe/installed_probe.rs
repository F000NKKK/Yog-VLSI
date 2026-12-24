//! Test-only hook copied into a disposable VLSI source tree, never registered
//! by the shipping mod. Exercises the root Installed constructor on a real host.
use super::{
    chip_simulation::{BackendPreference, BoardChipSimulation},
    Installed,
};
use crate::chip::{ChipMeta, CircuitBlock, CircuitData, Port};
use crate::content::Tier;
use crate::vm::{resident::inventory_checkpoint, PortMode};
use std::time::{Duration, Instant};

fn block(x: u32, y: u32, z: u32, state: &str, items: Vec<(u8, String, u8)>) -> CircuitBlock {
    CircuitBlock {
        x,
        y,
        z,
        state: state.into(),
        items,
        redstone_port: None,
    }
}

fn circuit() -> CircuitData {
    CircuitData {
        size: 8,
        blocks: vec![
            block(
                1,
                0,
                0,
                "minecraft:sticky_piston[facing=east,extended=false]",
                vec![],
            ),
            block(2, 0, 0, "minecraft:stone", vec![]),
            block(3, 0, 0, "minecraft:redstone_wire", vec![]),
            block(
                5,
                0,
                1,
                "minecraft:dropper[facing=south,triggered=false]",
                vec![
                    (0, "minecraft:egg".into(), 5),
                    (1, "minecraft:stone".into(), 7),
                ],
            ),
            block(
                5,
                0,
                2,
                "minecraft:hopper[facing=east]",
                vec![(0, "minecraft:egg".into(), 2)],
            ),
            block(6, 0, 2, "minecraft:chest[type=single]", vec![]),
            block(
                6,
                0,
                3,
                "minecraft:comparator[mode=compare,facing=north]",
                vec![],
            ),
        ],
        ports: vec![
            Port {
                label: "Piston".into(),
                x: 0,
                y: 0,
                z: 0,
                dir: PortMode::Input,
            },
            Port {
                label: "Dropper".into(),
                x: 4,
                y: 0,
                z: 1,
                dir: PortMode::Input,
            },
            Port {
                label: "Fill".into(),
                x: 6,
                y: 0,
                z: 4,
                dir: PortMode::Output,
            },
        ],
        alus: vec![],
    }
}

pub(in crate::board) fn verify() -> bool {
    let circuit = circuit();
    let meta = ChipMeta {
        id: "installed-probe-only".into(),
        tier: Tier::Wood,
        name: "Installed probe".into(),
        ports: circuit.ports.clone(),
    };
    let mut native = circuit.vm();
    let mut installed = Installed::new(meta, circuit, native.clone());
    let script = BackendPreference::configured() == BackendPreference::Script;
    if script != matches!(&installed.sim, BoardChipSimulation::Resident(r) if r.live()) {
        return false;
    }
    if !script && !matches!(&installed.sim, BoardChipSimulation::Native(_)) {
        return false;
    }
    for batch in 0usize..24 {
        let level = if (batch / 3).is_multiple_of(2) { 15 } else { 0 };
        if batch.is_multiple_of(5) {
            installed.sim.set_input(0, 0, 0, 15 - level);
            native.set_port_input(0, 0, 0, 15 - level);
        }
        installed.sim.set_input(0, 0, 0, level);
        installed.sim.set_input(4, 0, 1, level);
        native.set_port_input(0, 0, 0, level);
        native.set_port_input(4, 0, 1, level);
        installed.sim.new_tick();
        native.new_tick();
        let budget = [0, 1, 2, 4, 8, 32][batch % 6].min(installed.meta.tier.steps_per_tick());
        let deadline = Instant::now() + Duration::from_secs(30);
        if installed.sim.settle_until(budget, deadline) != native.settle_until(budget, deadline)
            || installed.sim.output(6, 0, 4) != native.get_port_output(6, 0, 4)
        {
            return false;
        }
        if script && !matches!(&installed.sim, BoardChipSimulation::Resident(r) if r.live()) {
            return false;
        }
    }
    let identical = match installed.sim {
        BoardChipSimulation::Resident(mut sim) => {
            if !sim.verify_checkpoint() {
                return false;
            }
            let actual = sim.into_native();
            native.tick == actual.tick
                && inventory_checkpoint(&native) == inventory_checkpoint(&actual)
        }
        BoardChipSimulation::Native(mut sim) => {
            let actual = sim.vm_mut();
            native.tick == actual.tick
                && inventory_checkpoint(&native) == inventory_checkpoint(actual)
        }
    };
    if identical {
        if script {
            yog_api::info!(
                "VLSI-INSTALLED SCRIPT PASS: actual Installed constructor, JNI, 24 native comparisons"
            );
        } else {
            yog_api::info!(
                "VLSI-INSTALLED NATIVE PASS: actual Installed constructor, default native route"
            );
        }
    }
    identical
}
