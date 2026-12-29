fn main() {
    let source = concat!(
        include_str!("../fixtures/WirePropagation.ys"),
        "\n",
        include_str!("../../../src/simulation/wires/models/WireTopology.ys"),
        "\n",
        include_str!("../../../src/simulation/cells/models/BoardGeometry.ys"),
        "\n",
        include_str!("../../../src/simulation/components/systems/CellElectrical.ys"),
        "\n",
        include_str!("../../../src/simulation/cells/models/BlockCode.ys"),
        "\n",
        include_str!("../../../src/simulation/cells/models/FaceDirection.ys"),
        "\n",
        include_str!("../../../src/simulation/wires/systems/WireScratch.ys"),
        "\n",
        include_str!("../../../src/simulation/wires/systems/WireWorkspace.ys")
    );
    let checked = yog_script_analyze::check("WirePropagation.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("WirePropagation.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
