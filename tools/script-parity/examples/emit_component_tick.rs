use std::path::PathBuf;

fn main() {
    let output = PathBuf::from(std::env::args_os().nth(1).expect("Java output directory"));
    let sources = [
        (
            "WireShape.ys",
            include_str!("../../../src/Simulation/Models/WireShape.ys"),
        ),
        (
            "WireSignal.ys",
            include_str!("../../../src/Simulation/Models/WireSignal.ys"),
        ),
        (
            "ComparatorSignal.ys",
            include_str!("../../../src/Simulation/Models/ComparatorSignal.ys"),
        ),
        (
            "DropperTransition.ys",
            include_str!("../../../src/Simulation/Models/DropperTransition.ys"),
        ),
        (
            "ObserverFingerprint.ys",
            include_str!("../../../src/Simulation/Models/ObserverFingerprint.ys"),
        ),
        (
            "ObserverTransition.ys",
            include_str!("../../../src/Simulation/Models/ObserverTransition.ys"),
        ),
        (
            "AnalogCableRange.ys",
            include_str!("../../../src/Simulation/Models/AnalogCableRange.ys"),
        ),
        (
            "AnalogCableRun.ys",
            include_str!("../../../src/Simulation/Models/AnalogCableRun.ys"),
        ),
        (
            "AnalogCableFace.ys",
            include_str!("../../../src/Simulation/Models/AnalogCableFace.ys"),
        ),
        (
            "CellRankColumn.ys",
            include_str!("../../../src/Simulation/Models/CellRankColumn.ys"),
        ),
        (
            "AnalogCableFaceColumn.ys",
            include_str!("../../../src/Simulation/Models/AnalogCableFaceColumn.ys"),
        ),
        (
            "NestedCheckpoint.ys",
            include_str!("../../../src/Simulation/Models/NestedCheckpoint.ys"),
        ),
        (
            "NestedChipFrame.ys",
            include_str!("../../../src/Simulation/Models/NestedChipFrame.ys"),
        ),
        (
            "NestedChipInstance.ys",
            include_str!("../../../src/Simulation/Models/NestedChipInstance.ys"),
        ),
        (
            "DigitalBusTopology.ys",
            include_str!("../../../src/Simulation/Models/DigitalBusTopology.ys"),
        ),
        (
            "DigitalBusChannels.ys",
            include_str!("../../../src/Simulation/Models/DigitalBusChannels.ys"),
        ),
        (
            "NestedAluSystem.ys",
            include_str!("../../../src/Simulation/Systems/NestedAluSystem.ys"),
        ),
        (
            "AnalogCableTopology.ys",
            include_str!("../../../src/Simulation/Models/AnalogCableTopology.ys"),
        ),
        (
            "AnalogCableSystem.ys",
            include_str!("../../../src/Simulation/Systems/AnalogCableSystem.ys"),
        ),
        (
            "WireScratch.ys",
            include_str!("../../../src/Simulation/Systems/WireScratch.ys"),
        ),
        (
            "WireWorkspace.ys",
            include_str!("../../../src/Simulation/Systems/WireWorkspace.ys"),
        ),
        (
            "WireTopology.ys",
            include_str!("../../../src/Simulation/Models/WireTopology.ys"),
        ),
        (
            "CellElectrical.ys",
            include_str!("../../../src/Simulation/Systems/CellElectrical.ys"),
        ),
        (
            "PowerReception.ys",
            include_str!("../../../src/Simulation/Systems/PowerReception.ys"),
        ),
        (
            "BlockCode.ys",
            include_str!("../../../src/Simulation/BlockCode.ys"),
        ),
        (
            "FaceDirection.ys",
            include_str!("../../../src/Simulation/FaceDirection.ys"),
        ),
        (
            "BoardGeometry.ys",
            include_str!("../../../src/Simulation/Models/BoardGeometry.ys"),
        ),
        (
            "PowerBeforeWire.ys",
            include_str!("../../../src/Simulation/Systems/PowerBeforeWire.ys"),
        ),
        (
            "RepeaterState.ys",
            include_str!("../../../src/Simulation/Models/RepeaterState.ys"),
        ),
        (
            "ComponentTick.ys",
            include_str!("../../../src/Simulation/Systems/ComponentTick.ys"),
        ),
        (
            "SettleHistory.ys",
            include_str!("../../../src/Simulation/SettleHistory.ys"),
        ),
        (
            "RedstoneSimulationService.ys",
            include_str!("../../../src/Simulation/RedstoneSimulationService.ys"),
        ),
        (
            "RedstoneWorkspace.ys",
            include_str!("../../../src/Simulation/RedstoneWorkspace.ys"),
        ),
        (
            "ResidentLeaseState.ys",
            include_str!("../../../src/Simulation/Models/ResidentLeaseState.ys"),
        ),
        (
            "ResidentLease.ys",
            include_str!("../../../src/Simulation/ResidentLease.ys"),
        ),
        (
            "ResidentSessions.ys",
            include_str!("../../../src/Simulation/ResidentSessions.ys"),
        ),
        (
            "ResidentSimulationService.ys",
            include_str!("../../../src/Simulation/ResidentSimulationService.ys"),
        ),
        (
            "CellState.ys",
            include_str!("../../../src/Simulation/Models/CellState.ys"),
        ),
        (
            "CellColumns.ys",
            include_str!("../../../src/Simulation/Models/CellColumns.ys"),
        ),
        (
            "CellBoard.ys",
            include_str!("../../../src/Simulation/Models/CellBoard.ys"),
        ),
        (
            "CellChange.ys",
            include_str!("../../../src/Simulation/Models/CellChange.ys"),
        ),
        (
            "CellChanges.ys",
            include_str!("../../../src/Simulation/Models/CellChanges.ys"),
        ),
        (
            "PushReaction.ys",
            include_str!("../../../src/Simulation/Models/PushReaction.ys"),
        ),
        (
            "PistonMotionSystem.ys",
            include_str!("../../../src/Simulation/Systems/PistonMotionSystem.ys"),
        ),
        (
            "PistonMovementPlanner.ys",
            include_str!("../../../src/Simulation/Systems/PistonMovementPlanner.ys"),
        ),
        (
            "InventoryCheckpoint.ys",
            include_str!("../../../src/Simulation/Models/InventoryCheckpoint.ys"),
        ),
        (
            "InventoryLayout.ys",
            include_str!("../../../src/Simulation/Models/InventoryLayout.ys"),
        ),
        (
            "InventoryImportMode.ys",
            include_str!("../../../src/Simulation/Models/InventoryImportMode.ys"),
        ),
        (
            "InventoryStorage.ys",
            include_str!("../../../src/Simulation/Models/InventoryStorage.ys"),
        ),
        (
            "ItemTransferSystem.ys",
            include_str!("../../../src/Simulation/Systems/ItemTransferSystem.ys"),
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
