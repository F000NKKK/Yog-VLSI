fn main() {
    let source = concat!(
        include_str!("../fixtures/WirePropagation.ys"),
        "\n",
        include_str!("../../../src/Simulation/Models/WireTopology.ys"),
        "\n",
        include_str!("../../../src/Simulation/Models/BoardGeometry.ys"),
        "\n",
        include_str!("../../../src/Simulation/Systems/CellElectrical.ys"),
        "\n",
        include_str!("../../../src/Simulation/BlockCode.ys"),
        "\n",
        include_str!("../../../src/Simulation/FaceDirection.ys"),
        "\n",
        include_str!("../../../src/Simulation/Systems/WireScratch.ys"),
        "\n",
        include_str!("../../../src/Simulation/Systems/WireWorkspace.ys")
    );
    let checked = yog_script_analyze::check("WirePropagation.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("WirePropagation.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
