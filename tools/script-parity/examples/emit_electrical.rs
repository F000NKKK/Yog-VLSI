fn main() {
    let source = concat!(
        include_str!("../../../src/Simulation/Components/Systems/CellElectrical.ys"),
        "\n",
        include_str!("../../../src/Simulation/Cells/Models/BlockCode.ys"),
        "\n",
        include_str!("../../../src/Simulation/Cells/Models/FaceDirection.ys"),
        "\n",
        include_str!("../../../src/Simulation/Cells/Models/BoardGeometry.ys"),
        "\n",
        include_str!("../../../src/Simulation/Wires/Models/WireTopology.ys"),
        "\n",
        include_str!("../fixtures/WireTopologyFixture.ys"),
        "\n",
        include_str!("../../../src/Simulation/Wires/Models/WireShape.ys"),
        "\n",
        include_str!("../../../src/Simulation/Wires/Models/WireSignal.ys"),
        "\n",
        include_str!("../../../src/Simulation/Components/Systems/PowerBeforeWire.ys"),
        "\n",
        include_str!("../../../src/Simulation/Components/Systems/PowerReception.ys")
    );
    let checked = yog_script_analyze::check("CellElectrical.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("CellElectrical.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
