use std::path::PathBuf;

fn main() {
    let output = PathBuf::from(std::env::args_os().nth(1).expect("Java output directory"));
    let sources = [
        (
            "BoardGeometry.ys",
            include_str!("../../../src/Simulation/Cells/Models/BoardGeometry.ys"),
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
            "PushReaction.ys",
            include_str!("../../../src/Simulation/Pistons/Models/PushReaction.ys"),
        ),
        (
            "PistonMovementPlanner.ys",
            include_str!("../../../src/Simulation/Pistons/Systems/PistonMovementPlanner.ys"),
        ),
        (
            "CellState.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellState.ys"),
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
            "CellColumns.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellColumns.ys"),
        ),
        (
            "CellBoard.ys",
            include_str!("../../../src/Simulation/Cells/Models/CellBoard.ys"),
        ),
        (
            "PistonMotionSystem.ys",
            include_str!("../../../src/Simulation/Pistons/Systems/PistonMotionSystem.ys"),
        ),
        (
            "PistonMotionFixture.ys",
            include_str!("../fixtures/Pistons/PistonMotionFixture.ys"),
        ),
    ];
    // Match the loader's actual per-file project compiler rather than
    // concatenating declarations and hiding cross-file failures.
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
