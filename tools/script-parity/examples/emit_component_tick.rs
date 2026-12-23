fn main() {
    let source = concat!(
        include_str!("../fixtures/CellElectrical.ys"),
        "\n",
        include_str!("../fixtures/ComponentTick.ys")
    );
    let checked = yog_script_analyze::check("ComponentTick.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("ComponentTick.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
