fn main() {
    let source = include_str!("../fixtures/GpuRaster2D.ys");
    let checked = yog_script_analyze::check("GpuRaster2D.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("GpuRaster2D.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
