fn main() {
    let source = concat!(
        include_str!("../../../src/Editor/Models/EditorRegion.ys"),
        "\n",
        include_str!("../../../src/Editor/Models/EditorRoom.ys"),
        "\n",
        include_str!("../../../src/Editor/Models/EditorGridAxis.ys"),
        "\n",
        include_str!("../../../src/Editor/Models/EditorGridFace.ys"),
        "\n",
        include_str!("../../../src/Editor/Models/EditorSkinGrid.ys")
    );
    let checked = yog_script_analyze::check("EditorSkinGrid.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("EditorSkinGrid.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
