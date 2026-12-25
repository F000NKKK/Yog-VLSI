use std::path::PathBuf;

fn main() {
    let output = PathBuf::from(std::env::args_os().nth(1).expect("Java output directory"));
    let sources = [
        (
            "GraphPoint.ys",
            include_str!("../../../src/Alu/Models/GraphPoint.ys"),
        ),
        (
            "GraphCameraState.ys",
            include_str!("../../../src/Alu/Models/GraphCameraState.ys"),
        ),
        (
            "GraphCamera.ys",
            include_str!("../../../src/Alu/Models/GraphCamera.ys"),
        ),
    ];
    let declarations: Vec<_> = sources
        .iter()
        .map(|(name, source)| yog_script_analyze::declarations(name, source, Default::default()))
        .collect();
    for (index, (name, source)) in sources.iter().enumerate() {
        let others: Vec<_> = declarations
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, declarations)| declarations.as_slice())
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
            .zip(&declarations)
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, ((name, _), declarations))| (*name, declarations.as_slice()))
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
