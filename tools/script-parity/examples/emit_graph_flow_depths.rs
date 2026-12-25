fn main() {
    let name = "GraphFlowDepths.ys";
    let source = include_str!("../../../src/Alu/Models/GraphFlowDepths.ys");
    let checked = yog_script_analyze::check_in(name, source, Default::default());
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let target = yog_script_java::Target {
        package: "vlsi.parity",
        mod_id: Some("yog-vlsi"),
        others: &[],
    };
    let java = yog_script_java::compile_in((name, source), &checked, &target)
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
