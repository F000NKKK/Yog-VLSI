use std::path::PathBuf;

fn main() {
    let output = PathBuf::from(std::env::args_os().nth(1).expect("Java output directory"));
    let sources = [
        (
            "WirePropagation.ys",
            include_str!("../../../src/Simulation/WirePropagation.ys"),
        ),
        (
            "WireScratch.ys",
            include_str!("../../../src/Simulation/WireScratch.ys"),
        ),
        (
            "WireWorkspace.ys",
            include_str!("../../../src/Simulation/WireWorkspace.ys"),
        ),
        (
            "WireTopology.ys",
            include_str!("../../../src/Simulation/WireTopology.ys"),
        ),
        (
            "CellElectrical.ys",
            include_str!("../../../src/Simulation/CellElectrical.ys"),
        ),
        (
            "ElectricalLayout.ys",
            include_str!("../../../src/Simulation/ElectricalLayout.ys"),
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
            "NeighborhoodLayout.ys",
            include_str!("../../../src/Simulation/NeighborhoodLayout.ys"),
        ),
        (
            "WireShape.ys",
            include_str!("../../../src/Simulation/WireShape.ys"),
        ),
        (
            "PowerBeforeWire.ys",
            include_str!("../../../src/Simulation/PowerBeforeWire.ys"),
        ),
        (
            "ComponentInputs.ys",
            include_str!("../../../src/Simulation/ComponentInputs.ys"),
        ),
        (
            "ComponentStateLayout.ys",
            include_str!("../../../src/Simulation/ComponentStateLayout.ys"),
        ),
        (
            "TorchRule.ys",
            include_str!("../../../src/Simulation/TorchRule.ys"),
        ),
        (
            "RepeaterRule.ys",
            include_str!("../../../src/Simulation/RepeaterRule.ys"),
        ),
        (
            "ComparatorRule.ys",
            include_str!("../../../src/Simulation/ComparatorRule.ys"),
        ),
        (
            "ObserverRule.ys",
            include_str!("../../../src/Simulation/ObserverRule.ys"),
        ),
        (
            "ComponentTick.ys",
            include_str!("../../../src/Simulation/ComponentTick.ys"),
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
