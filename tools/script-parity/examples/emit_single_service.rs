use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().expect("VLSI root"));
    let output = PathBuf::from(args.next().expect("Java output directory"));
    let relative = PathBuf::from(args.next().expect("authored service path"));
    let name = relative.file_name().unwrap().to_str().unwrap();
    let source = std::fs::read_to_string(root.join(&relative)).expect("production source");
    let checked = yog_script_analyze::check_in(name, &source, Default::default());
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let target = yog_script_java::Target {
        package: "vlsi.parity",
        mod_id: Some("yog-vlsi"),
        others: &[],
    };
    let java = yog_script_java::compile_in((name, &source), &checked, &target)
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    std::fs::write(output.join(format!("{}.java", java.name)), java.source).unwrap();
}
