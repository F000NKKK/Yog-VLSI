fn main() {
    let source = concat!(
        include_str!("../../../src/Simulation/Wires/Models/WireTopology.ys"),
        "\n",
        include_str!("../fixtures/WireTopologyFixture.ys"),
        "\n",
        include_str!("../../../src/Simulation/Wires/Systems/WireScratch.ys"),
        "\n",
        include_str!("../../../src/Simulation/Wires/Systems/WireWorkspace.ys"),
        "\n",
        include_str!("../../../src/Simulation/Cells/Models/BoardGeometry.ys"),
        "\n",
        include_str!("../../../src/Simulation/Components/Systems/CellElectrical.ys"),
        "\n",
        include_str!("../../../src/Simulation/Cells/Models/BlockCode.ys"),
        "\n",
        include_str!("../../../src/Simulation/Cells/Models/FaceDirection.ys")
    );
    let checked = yog_script_analyze::check("WireTopology.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("WireTopology.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
