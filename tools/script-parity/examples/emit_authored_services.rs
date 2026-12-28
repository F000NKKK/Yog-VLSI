use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().expect("VLSI root"));
    let output = PathBuf::from(args.next().expect("Java output directory"));
    let sources: Vec<_> = args
        .map(PathBuf::from)
        .map(|relative| {
            let name = relative.file_name().unwrap().to_str().unwrap().to_owned();
            let text = std::fs::read_to_string(root.join(relative)).expect("production source");
            (name, text)
        })
        .collect();
    assert!(!sources.is_empty(), "at least one authored source");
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
            .map(|(_, ((name, _), declarations))| (name.as_str(), declarations.as_slice()))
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
