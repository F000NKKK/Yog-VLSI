fn main() {
    let source = include_str!("../fixtures/WirePropagation.ys");
    let checked = yog_script_analyze::check("WirePropagation.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("WirePropagation.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
