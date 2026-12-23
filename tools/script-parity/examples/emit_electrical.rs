fn main() {
    let source = concat!(
        include_str!("../../../src/Simulation/CellElectrical.ys"),
        "\n",
        include_str!("../../../src/Simulation/BlockCode.ys"),
        "\n",
        include_str!("../../../src/Simulation/FaceDirection.ys"),
        "\n",
        include_str!("../../../src/Simulation/NeighborhoodLayout.ys"),
        "\n",
        include_str!("../../../src/Simulation/WireShape.ys"),
        "\n",
        include_str!("../../../src/Simulation/PowerBeforeWire.ys"),
        "\n",
        include_str!("../../../src/Simulation/ElectricalLayout.ys"),
        "\n",
        include_str!("../../../src/Simulation/Systems/PowerReception.ys")
    );
    let checked = yog_script_analyze::check("CellElectrical.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("CellElectrical.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    print!("{}", java.source);
}
