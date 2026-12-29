use std::path::PathBuf;

fn main() {
    let output = PathBuf::from(std::env::args_os().nth(1).expect("Java output directory"));
    let sources = [
        (
            "WireShape.ys",
            include_str!("../../../src/Simulation/Wires/Models/WireShape.ys"),
        ),
        (
            "WireSignal.ys",
            include_str!("../../../src/Simulation/Wires/Models/WireSignal.ys"),
        ),
        (
            "ComparatorSignal.ys",
            include_str!("../../../src/Simulation/Components/Models/ComparatorSignal.ys"),
        ),
        (
            "DropperTransition.ys",
            include_str!("../../../src/Simulation/Inventory/Models/DropperTransition.ys"),
        ),
        (
            "ObserverFingerprint.ys",
            include_str!("../../../src/Simulation/Components/Models/ObserverFingerprint.ys"),
        ),
        (
            "ObserverTransition.ys",
            include_str!("../../../src/Simulation/Components/Models/ObserverTransition.ys"),
        ),
        (
            "AnalogCableRange.ys",
            include_str!("../../../src/Simulation/Cables/Models/AnalogCableRange.ys"),
        ),
        (
            "AnalogCableRun.ys",
            include_str!("../../../src/Simulation/Cables/Models/AnalogCableRun.ys"),
        ),
        (
            "AnalogCableFace.ys",
            include_str!("../../../src/Simulation/Cables/Models/AnalogCableFace.ys"),
        ),
        (
            "CellRankColumn.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellRankColumn.ys"),
        ),
        (
            "AnalogCableFaceColumn.ys",
            include_str!("../../../src/Simulation/Cables/Models/AnalogCableFaceColumn.ys"),
        ),
        (
            "NestedCheckpoint.ys",
            include_str!("../../../src/Simulation/Nested/Models/NestedCheckpoint.ys"),
        ),
        (
            "NestedChipFrame.ys",
            include_str!("../../../src/Simulation/Nested/Models/NestedChipFrame.ys"),
        ),
        (
            "NestedChildOutcome.ys",
            include_str!("../../../src/Simulation/Nested/Models/NestedChildOutcome.ys"),
        ),
        (
            "NestedChildStepPolicy.ys",
            include_str!("../../../src/Simulation/Nested/Services/NestedChildStepPolicy.ys"),
        ),
        (
            "NestedChipInstance.ys",
            include_str!("../../../src/Simulation/Nested/Models/NestedChipInstance.ys"),
        ),
        (
            "DigitalBusTopology.ys",
            include_str!("../../../src/Simulation/Cables/Models/DigitalBusTopology.ys"),
        ),
        (
            "DigitalBusChannels.ys",
            include_str!("../../../src/Simulation/Cables/Models/DigitalBusChannels.ys"),
        ),
        (
            "NestedAluSystem.ys",
            include_str!("../../../src/Simulation/Nested/Systems/NestedAluSystem.ys"),
        ),
        (
            "AnalogCableTopology.ys",
            include_str!("../../../src/Simulation/Cables/Models/AnalogCableTopology.ys"),
        ),
        (
            "AnalogCableSystem.ys",
            include_str!("../../../src/Simulation/Cables/Systems/AnalogCableSystem.ys"),
        ),
        (
            "WireScratch.ys",
            include_str!("../../../src/Simulation/Wires/Systems/WireScratch.ys"),
        ),
        (
            "WireWorkspace.ys",
            include_str!("../../../src/Simulation/Wires/Systems/WireWorkspace.ys"),
        ),
        (
            "WireTopology.ys",
            include_str!("../../../src/Simulation/Wires/Models/WireTopology.ys"),
        ),
        (
            "CellElectrical.ys",
            include_str!("../../../src/Simulation/Components/Systems/CellElectrical.ys"),
        ),
        (
            "PowerReception.ys",
            include_str!("../../../src/Simulation/Components/Systems/PowerReception.ys"),
        ),
        (
            "BlockCode.ys",
            include_str!("../../../src/Simulation/Cells/Models/BlockCode.ys"),
        ),
        (
            "FaceDirection.ys",
            include_str!("../../../src/Simulation/Cells/Models/FaceDirection.ys"),
        ),
        (
            "BoardGeometry.ys",
            include_str!("../../../src/Simulation/Cells/Models/BoardGeometry.ys"),
        ),
        (
            "PowerBeforeWire.ys",
            include_str!("../../../src/Simulation/Components/Systems/PowerBeforeWire.ys"),
        ),
        (
            "RepeaterState.ys",
            include_str!("../../../src/Simulation/Components/Models/RepeaterState.ys"),
        ),
        (
            "ComponentTick.ys",
            include_str!("../../../src/Simulation/Components/Systems/ComponentTick.ys"),
        ),
        (
            "SettleHistory.ys",
            include_str!("../../../src/Simulation/Services/SettleHistory.ys"),
        ),
        (
            "RedstoneSimulationService.ys",
            include_str!("../../../src/Simulation/Services/RedstoneSimulationService.ys"),
        ),
        (
            "RedstoneWorkspace.ys",
            include_str!("../../../src/Simulation/Services/RedstoneWorkspace.ys"),
        ),
        (
            "ResidentLeaseState.ys",
            include_str!("../../../src/Simulation/Resident/Models/ResidentLeaseState.ys"),
        ),
        (
            "ResidentLease.ys",
            include_str!("../../../src/Simulation/Resident/Services/ResidentLease.ys"),
        ),
        (
            "ResidentSessions.ys",
            include_str!("../../../src/Simulation/Resident/Services/ResidentSessions.ys"),
        ),
        (
            "ResidentSimulationService.ys",
            include_str!("../../../src/Simulation/Resident/Services/ResidentSimulationService.ys"),
        ),
        (
            "CellState.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellState.ys"),
        ),
        (
            "CellColumns.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellColumns.ys"),
        ),
        (
            "CellBoard.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellBoard.ys"),
        ),
        (
            "CellChange.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellChange.ys"),
        ),
        (
            "CellChanges.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellChanges.ys"),
        ),
        (
            "PushReaction.ys",
            include_str!("../../../src/Simulation/Pistons/Models/PushReaction.ys"),
        ),
        (
            "PistonMotionSystem.ys",
            include_str!("../../../src/Simulation/Pistons/Systems/PistonMotionSystem.ys"),
        ),
        (
            "PistonMovementPlanner.ys",
            include_str!("../../../src/Simulation/Pistons/Systems/PistonMovementPlanner.ys"),
        ),
        (
            "InventoryCheckpoint.ys",
            include_str!("../../../src/Simulation/Inventory/Models/InventoryCheckpoint.ys"),
        ),
        (
            "InventoryLayout.ys",
            include_str!("../../../src/Simulation/Inventory/Models/InventoryLayout.ys"),
        ),
        (
            "InventoryImportMode.ys",
            include_str!("../../../src/Simulation/Inventory/Models/InventoryImportMode.ys"),
        ),
        (
            "InventoryStorage.ys",
            include_str!("../../../src/Simulation/Inventory/Models/InventoryStorage.ys"),
        ),
        (
            "ItemTransferSystem.ys",
            include_str!("../../../src/Simulation/Inventory/Systems/ItemTransferSystem.ys"),
        ),
        (
            "InventoryFixture.ys",
            include_str!("../fixtures/Inventory/InventoryFixture.ys"),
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
