//! Test-only hook copied into a disposable VLSI source tree, never registered
//! by the shipping mod. Exercises the root Installed constructor on a real host.
use super::{
    chip_simulation::{BackendPreference, BoardChipSimulation},
    Installed,
};
use crate::chip::{ChipMeta, CircuitBlock, CircuitData, Port, SavedAlu};
use crate::content::Tier;
use crate::vm::{resident::inventory_checkpoint, Facing, NestedPin, PortMode};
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
    identical && verify_nested()
}

fn chip_meta(id: &str, circuit: &CircuitData) -> ChipMeta {
    ChipMeta {
        id: id.into(),
        tier: Tier::Wood,
        name: id.into(),
        ports: circuit.ports.clone(),
    }
}

fn nested_wrapper(child: ChipMeta) -> CircuitData {
    CircuitData {
        size: 8,
        blocks: vec![block(1, 0, 0, Tier::Wood.alu(), vec![])],
        ports: vec![
            Port {
                label: "IN".into(),
                x: 0,
                y: 0,
                z: 0,
                dir: PortMode::Input,
            },
            Port {
                label: "OUT".into(),
                x: 2,
                y: 0,
                z: 0,
                dir: PortMode::Output,
            },
        ],
        alus: vec![SavedAlu {
            x: 1,
            y: 0,
            z: 0,
            tier: Tier::Wood,
            chips: vec![(0, child)],
            wires: vec![
                (
                    NestedPin::In(Facing::West.index() as u8),
                    NestedPin::Chip {
                        slot: 0,
                        label: "IN".into(),
                    },
                ),
                (
                    NestedPin::Chip {
                        slot: 0,
                        label: "OUT".into(),
                    },
                    NestedPin::Out(Facing::East.index() as u8),
                ),
            ],
        }],
    }
}

fn verify_nested() -> bool {
    // All real children have chip keys, and the leaf is not tabulable.
    let leaf = CircuitData {
        size: 8,
        blocks: vec![
            block(1, 0, 0, "minecraft:redstone_wire", vec![]),
            block(
                2,
                0,
                0,
                "minecraft:observer[facing=west,powered=false]",
                vec![],
            ),
        ],
        ports: vec![
            Port {
                label: "IN".into(),
                x: 0,
                y: 0,
                z: 0,
                dir: PortMode::Input,
            },
            Port {
                label: "OUT".into(),
                x: 3,
                y: 0,
                z: 0,
                dir: PortMode::Output,
            },
        ],
        alus: vec![],
    };
    let mid = nested_wrapper(chip_meta("nested-probe-leaf", &leaf));
    let root = nested_wrapper(chip_meta("nested-probe-mid", &mid));
    let load = |id: &str| match id {
        "nested-probe-leaf" => Some(leaf.clone()),
        "nested-probe-mid" => Some(mid.clone()),
        _ => None,
    };
    let mut native = root.vm_with(&load, 0);
    let mut installed = Installed::new(chip_meta("nested-probe-root", &root), root, native.clone());
    let script = BackendPreference::configured() == BackendPreference::Script;
    if script != matches!(&installed.sim, BoardChipSimulation::Resident(r) if r.live()) {
        yog_api::error!("VLSI-NESTED FAIL: installed backend");
        return false;
    }
    for batch in 0..60 {
        let level = if (batch / 3) % 2 == 0 { 15 } else { 0 };
        if batch % 2 == 0 {
            installed.sim.new_tick();
            native.new_tick();
        }
        installed.sim.set_input(0, 0, 0, level);
        native.set_port_input(0, 0, 0, level);
        let budget = [0, 1, 2, 4, 8, 16][batch % 6].min(installed.meta.tier.steps_per_tick());
        let deadline = Instant::now() + Duration::from_secs(30);
        if installed.sim.settle_until(budget, deadline) != native.settle_until(budget, deadline)
            || installed.sim.output(2, 0, 0) != native.get_port_output(2, 0, 0)
            || (script && !matches!(&installed.sim, BoardChipSimulation::Resident(r) if r.live()))
        {
            yog_api::error!("VLSI-NESTED FAIL: batch {}", batch);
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
                && native.get_port_output(2, 0, 0) == actual.get_port_output(2, 0, 0)
        }
        BoardChipSimulation::Native(mut sim) => {
            let actual = sim.vm_mut();
            native.tick == actual.tick
                && native.get_port_output(2, 0, 0) == actual.get_port_output(2, 0, 0)
        }
    };
    if identical {
        yog_api::info!(
            "VLSI-NESTED {} PASS: actual keyed Installed, 60 native comparisons",
            if script { "SCRIPT" } else { "NATIVE" }
        );
    }
    identical
        && (std::env::var("VLSI_NESTED_BENCH").as_deref() != Ok("1")
            || benchmark_nested(&mid, &load))
}

fn benchmark_nested(mid: &CircuitData, load: &dyn Fn(&str) -> Option<CircuitData>) -> bool {
    const WARMUP: usize = 64;
    const SAMPLES: usize = 512;
    for units in [1u32, 16, 64] {
        let mut circuit = CircuitData {
            size: 16,
            ..Default::default()
        };
        for unit in 0..units {
            let y = 1 + (unit / 8) * 2;
            let z = 1 + (unit % 8) * 2;
            let wrapper = nested_wrapper(chip_meta("nested-probe-mid", mid));
            for mut block in wrapper.blocks {
                block.y = y;
                block.z = z;
                circuit.blocks.push(block);
            }
            for mut port in wrapper.ports {
                port.y = y;
                port.z = z;
                port.label = format!("{}-{unit}", port.label);
                circuit.ports.push(port);
            }
            for mut alu in wrapper.alus {
                alu.y = y;
                alu.z = z;
                circuit.alus.push(alu);
            }
        }
        let vm = circuit.vm_with(load, 0);
        let inputs: Vec<_> = circuit
            .ports
            .iter()
            .filter(|p| p.dir.inputs())
            .map(|p| (p.x, p.y, p.z))
            .collect();
        let outputs: Vec<_> = circuit
            .ports
            .iter()
            .filter(|p| p.dir.outputs())
            .map(|p| (p.x, p.y, p.z))
            .collect();
        let mut native = BoardChipSimulation::select(
            vm.clone(),
            inputs.clone(),
            outputs.clone(),
            &format!("benchmark-native-{units}"),
            8,
            BackendPreference::Native,
            crate::vm::resident::GameBus,
        );
        let mut script = BoardChipSimulation::select(
            vm,
            inputs.clone(),
            outputs.clone(),
            &format!("benchmark-script-{units}"),
            8,
            BackendPreference::Script,
            crate::vm::resident::GameBus,
        );
        let mut native_times = Vec::with_capacity(SAMPLES);
        let mut script_times = Vec::with_capacity(SAMPLES);
        for batch in 0..WARMUP + SAMPLES {
            let (n, s) = if batch % 2 == 0 {
                let n = sample_nested(&mut native, &inputs, &outputs, batch);
                let s = sample_nested(&mut script, &inputs, &outputs, batch);
                (n, s)
            } else {
                let s = sample_nested(&mut script, &inputs, &outputs, batch);
                let n = sample_nested(&mut native, &inputs, &outputs, batch);
                (n, s)
            };
            if n.0 != s.0
                || n.1 != s.1
                || !matches!(&script, BoardChipSimulation::Resident(r) if r.live())
            {
                yog_api::error!("VLSI-NESTED BENCH FAIL: {units}/{batch}");
                return false;
            }
            if batch >= WARMUP {
                native_times.push(n.2);
                script_times.push(s.2);
            }
        }
        let BoardChipSimulation::Resident(mut owner) = script else {
            return false;
        };
        if !owner.verify_checkpoint() {
            return false;
        }
        native_times.sort_unstable();
        script_times.sort_unstable();
        let stats = |t: &[u128]| {
            (
                t[SAMPLES / 2],
                t[SAMPLES * 95 / 100],
                t.iter().sum::<u128>() / SAMPLES as u128,
            )
        };
        let (np50, np95, navg) = stats(&native_times);
        let (sp50, sp95, savg) = stats(&script_times);
        yog_api::info!(
            "VLSI-NESTED BENCH PASS units={units} warmup={WARMUP} samples={SAMPLES} native_ns_p50={np50} native_ns_p95={np95} native_ns_avg={navg} script_ns_p50={sp50} script_ns_p95={sp95} script_ns_avg={savg}"
        );
    }
    true
}

fn sample_nested(
    sim: &mut BoardChipSimulation,
    inputs: &[(u32, u32, u32)],
    outputs: &[(u32, u32, u32)],
    batch: usize,
) -> (u32, Vec<u8>, u128) {
    let start = Instant::now();
    sim.new_tick();
    for (i, &(x, y, z)) in inputs.iter().enumerate() {
        let level = if (batch / 3 + i) % 2 == 0 { 15 } else { 0 };
        sim.set_input(x, y, z, level);
    }
    let steps = sim.settle_until(8, start + Duration::from_secs(30));
    let levels = outputs
        .iter()
        .map(|&(x, y, z)| sim.output(x, y, z))
        .collect();
    (steps, levels, start.elapsed().as_nanos())
}
