use std::path::PathBuf;

fn main() {
    let output = PathBuf::from(std::env::args_os().nth(1).expect("Java output directory"));
    let sources = [
        (
            "WireShape.ys",
            include_str!("../../../src/simulation/wires/models/WireShape.ys"),
        ),
        (
            "WireSignal.ys",
            include_str!("../../../src/simulation/wires/models/WireSignal.ys"),
        ),
        (
            "ComparatorSignal.ys",
            include_str!("../../../src/simulation/components/models/ComparatorSignal.ys"),
        ),
        (
            "DropperTransition.ys",
            include_str!("../../../src/simulation/inventory/models/DropperTransition.ys"),
        ),
        (
            "ObserverFingerprint.ys",
            include_str!("../../../src/simulation/components/models/ObserverFingerprint.ys"),
        ),
        (
            "ObserverTransition.ys",
            include_str!("../../../src/simulation/components/models/ObserverTransition.ys"),
        ),
        (
            "AnalogCableRange.ys",
            include_str!("../../../src/simulation/cables/models/AnalogCableRange.ys"),
        ),
        (
            "AnalogCableRun.ys",
            include_str!("../../../src/simulation/cables/models/AnalogCableRun.ys"),
        ),
        (
            "AnalogCableFace.ys",
            include_str!("../../../src/simulation/cables/models/AnalogCableFace.ys"),
        ),
        (
            "CellRankColumn.ys",
            include_str!("../../../src/simulation/cells/models/CellRankColumn.ys"),
        ),
        (
            "AnalogCableFaceColumn.ys",
            include_str!("../../../src/simulation/cables/models/AnalogCableFaceColumn.ys"),
        ),
        (
            "NestedCheckpoint.ys",
            include_str!("../../../src/simulation/nested/models/NestedCheckpoint.ys"),
        ),
        (
            "NestedChipFrame.ys",
            include_str!("../../../src/simulation/nested/models/NestedChipFrame.ys"),
        ),
        (
            "NestedChildOutcome.ys",
            include_str!("../../../src/simulation/nested/models/NestedChildOutcome.ys"),
        ),
        (
            "NestedChildStepPolicy.ys",
            include_str!("../../../src/simulation/nested/services/NestedChildStepPolicy.ys"),
        ),
        (
            "NestedChipInstance.ys",
            include_str!("../../../src/simulation/nested/models/NestedChipInstance.ys"),
        ),
        (
            "DigitalBusTopology.ys",
            include_str!("../../../src/simulation/cables/models/DigitalBusTopology.ys"),
        ),
        (
            "DigitalBusChannels.ys",
            include_str!("../../../src/simulation/cables/models/DigitalBusChannels.ys"),
        ),
        (
            "NestedAluSystem.ys",
            include_str!("../../../src/simulation/nested/systems/NestedAluSystem.ys"),
        ),
        (
            "AnalogCableTopology.ys",
            include_str!("../../../src/simulation/cables/models/AnalogCableTopology.ys"),
        ),
        (
            "AnalogCableSystem.ys",
            include_str!("../../../src/simulation/cables/systems/AnalogCableSystem.ys"),
        ),
        (
            "WireScratch.ys",
            include_str!("../../../src/simulation/wires/systems/WireScratch.ys"),
        ),
        (
            "WireWorkspace.ys",
            include_str!("../../../src/simulation/wires/systems/WireWorkspace.ys"),
        ),
        (
            "WireTopology.ys",
            include_str!("../../../src/simulation/wires/models/WireTopology.ys"),
        ),
        (
            "CellElectrical.ys",
            include_str!("../../../src/simulation/components/systems/CellElectrical.ys"),
        ),
        (
            "PowerReception.ys",
            include_str!("../../../src/simulation/components/systems/PowerReception.ys"),
        ),
        (
            "BlockCode.ys",
            include_str!("../../../src/simulation/cells/models/BlockCode.ys"),
        ),
        (
            "FaceDirection.ys",
            include_str!("../../../src/simulation/cells/models/FaceDirection.ys"),
        ),
        (
            "BoardGeometry.ys",
            include_str!("../../../src/simulation/cells/models/BoardGeometry.ys"),
        ),
        (
            "PowerBeforeWire.ys",
            include_str!("../../../src/simulation/components/systems/PowerBeforeWire.ys"),
        ),
        (
            "RepeaterState.ys",
            include_str!("../../../src/simulation/components/models/RepeaterState.ys"),
        ),
        (
            "ComponentTick.ys",
            include_str!("../../../src/simulation/components/systems/ComponentTick.ys"),
        ),
        (
            "SettleHistory.ys",
            include_str!("../../../src/simulation/services/SettleHistory.ys"),
        ),
        (
            "RedstoneSimulationService.ys",
            include_str!("../../../src/simulation/services/RedstoneSimulationService.ys"),
        ),
        (
            "RedstoneWorkspace.ys",
            include_str!("../../../src/simulation/services/RedstoneWorkspace.ys"),
        ),
        (
            "ResidentLeaseState.ys",
            include_str!("../../../src/simulation/resident/models/ResidentLeaseState.ys"),
        ),
        (
            "ResidentLease.ys",
            include_str!("../../../src/simulation/resident/services/ResidentLease.ys"),
        ),
        (
            "ResidentSessions.ys",
            include_str!("../../../src/simulation/resident/services/ResidentSessions.ys"),
        ),
        (
            "ResidentSimulationService.ys",
            include_str!("../../../src/simulation/resident/services/ResidentSimulationService.ys"),
        ),
        (
            "CellState.ys",
            include_str!("../../../src/simulation/cells/models/CellState.ys"),
        ),
        (
            "CellColumns.ys",
            include_str!("../../../src/simulation/cells/models/CellColumns.ys"),
        ),
        (
            "CellBoard.ys",
            include_str!("../../../src/simulation/cells/models/CellBoard.ys"),
        ),
        (
            "CellChange.ys",
            include_str!("../../../src/simulation/cells/models/CellChange.ys"),
        ),
        (
            "CellChanges.ys",
            include_str!("../../../src/simulation/cells/models/CellChanges.ys"),
        ),
        (
            "PushReaction.ys",
            include_str!("../../../src/simulation/pistons/models/PushReaction.ys"),
        ),
        (
            "PistonMotionSystem.ys",
            include_str!("../../../src/simulation/pistons/systems/PistonMotionSystem.ys"),
        ),
        (
            "PistonMovementPlanner.ys",
            include_str!("../../../src/simulation/pistons/systems/PistonMovementPlanner.ys"),
        ),
        (
            "InventoryCheckpoint.ys",
            include_str!("../../../src/simulation/inventory/models/InventoryCheckpoint.ys"),
        ),
        (
            "InventoryLayout.ys",
            include_str!("../../../src/simulation/inventory/models/InventoryLayout.ys"),
        ),
        (
            "InventoryImportMode.ys",
            include_str!("../../../src/simulation/inventory/models/InventoryImportMode.ys"),
        ),
        (
            "InventoryStorage.ys",
            include_str!("../../../src/simulation/inventory/models/InventoryStorage.ys"),
        ),
        (
            "ItemTransferSystem.ys",
            include_str!("../../../src/simulation/inventory/systems/ItemTransferSystem.ys"),
        ),
        (
            "InventoryFixture.ys",
            include_str!("../fixtures/inventory/InventoryFixture.ys"),
        ),
    ];
    // Match the loader's actual per-file project compilation. Never concatenate
    // files: cross-file declarations and generated imports must work too.
    let decls: Vec<_> = sources
        .iter()
        .map(|(name, source)| yog_script_analyze::declarations(name, source, Default::default()))
        .collect();
    for (i, (name, source)) in sources.iter().enumerate() {
        let others: Vec<_> = decls
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, d)| d.as_slice())
            .collect();
        let checked = yog_script_analyze::check_in(
            name,
            source,
            yog_script_analyze::Env {
                others: &others,
                ..Default::default()
            },
        );
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        let named: Vec<_> = sources
            .iter()
            .zip(&decls)
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, ((name, _), decl))| (*name, decl.as_slice()))
            .collect();
        let target = yog_script_java::Target {
            package: "vlsi.parity",
            mod_id: Some("yog-vlsi"),
            others: &named,
        };
        let java = yog_script_java::compile_in((name, source), &checked, &target)
            .unwrap_or_else(|problems| panic!("{problems:#?}"));
        std::fs::write(output.join(format!("{}.java", java.name)), java.source).unwrap();
    }
}
