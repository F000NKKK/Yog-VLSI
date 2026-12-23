//! Directional electrical semantics and aggregate passes on primitive arrays.
use yog_script_analyze::{check, system};
use yog_script_run::{Interp, Program, Value};

const SCRIPT: &str = concat!(
    include_str!("../../../src/Simulation/CellElectrical.ys"),
    "\n",
    include_str!("../../../src/Simulation/BlockCode.ys"),
    "\n",
    include_str!("../../../src/Simulation/FaceDirection.ys"),
    "\n",
    include_str!("../../../src/Simulation/NeighborhoodLayout.ys"),
    "\n",
    include_str!("../../../src/Simulation/Systems/PowerBeforeWire.ys"),
    "\n",
    include_str!("../../../src/Simulation/ElectricalLayout.ys"),
    "\n",
    include_str!("../../../src/Simulation/Systems/PowerReception.ys"),
    "\ni32[] Electrical(in i32[] codes, in i32[] powers, in i32[] ports, in i32[] watched) => CellElectrical.Electrical(in codes, in powers, in ports, in watched);",
    r#"
i32[] BeforeWire(in i32[] electrical, in i32[] near, in i32[] slopes) {
    let count = electrical.Length / 4;
    let mut phase = new PowerBeforeWire(count);
    if (!phase.Calculate(in electrical, in near, in slopes)) { return new i32[0]; }
    let mut result = new i32[count * 3];
    for (let mut i = 0; i < count; i += 1) {
        result[i * 3] = phase.WirePoints(i);
        result[i * 3 + 1] = phase.SolidStrong(i);
        result[i * 3 + 2] = phase.WireSource(i);
    }
    return result;
}
i32[] ReceptionFixture(in i32[] electrical, in i32[] near, in i32[] slopes, in i32[] powers) {
    let mut before = new PowerBeforeWire(powers.Length);
    if (!before.Calculate(in electrical, in near, in slopes)) { return new i32[0]; }
    let mut phase = new PowerReception(powers.Length);
    if (!phase.Calculate(in electrical, in near, in before, in powers)) { return new i32[0]; }
    // Only the test fixture flattens the typed columns for the old oracle.
    let mut result = new i32[powers.Length * 2];
    for (let mut i = 0; i < powers.Length; i += 1) {
        result[i * 2] = phase.SolidWeak(i);
        result[i * 2 + 1] = phase.Received(i);
    }
    return result;
}
"#
);

fn invoke(name: &str, arrays: &[&[i64]]) -> Vec<i64> {
    let checked = check("CellElectrical.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let program = Program::of(&[&system::DECLS, &checked.file.decls]);
    let args = arrays
        .iter()
        .map(|values| Value::list(values.iter().copied().map(Value::Int).collect()))
        .collect();
    let Value::List(result) = Interp::new(&program)
        .call(name, args)
        .expect("electrical pass")
    else {
        panic!("expected array")
    };
    result
        .borrow()
        .iter()
        .map(|value| match value {
            Value::Int(index) => *index,
            _ => panic!("expected integer"),
        })
        .collect()
}

#[test]
fn directional_emissions_and_cell_flags() {
    let code = [9 + 256 + 5 * 512, 5 + 2 * 256 + 3 * 65536, 20 + 65536, 24];
    let watched = i64::from(0xf012_3456u32 as i32);
    assert_eq!(
        invoke(
            "Electrical",
            &[&code, &[15, 7, 0, 0], &[0; 4], &[0, 0, 0, watched]]
        ),
        [
            0, 63, 0xff_ffff, 0xf0_0000, 0, 12, 0x700, 0x700, 2, 0, 0, 0, 0, 63, 0x12_3456,
            0x12_3456
        ]
    );
}

#[test]
fn source_wire_solid_and_received_faces() {
    let electrical = invoke(
        "Electrical",
        &[&[9 + 256 + 2 * 512, 3, 1], &[15, 0, 0], &[0; 3], &[0; 3]],
    );
    let near = [
        -1, -1, 1, -1, -1, -1, -1, -1, 2, 0, -1, -1, -1, -1, -1, 1, -1, -1,
    ];
    let slopes = [-1; 24];
    let before = invoke("BeforeWire", &[&electrical, &near, &slopes]);
    assert_eq!(before, [0, 0, 0, 44, 0, 15, 0, 0, 0]);
    assert_eq!(
        invoke(
            "ReceptionFixture",
            &[&electrical, &near, &slopes, &[0, 15, 0]]
        ),
        [0, 15, 0, 15, 15, 15]
    );
}

#[test]
fn malformed_arrays_are_rejected() {
    assert!(invoke("Electrical", &[&[1], &[], &[0], &[0]]).is_empty());
    assert!(invoke("Electrical", &[&[3], &[16], &[0], &[0]]).is_empty());
    assert!(invoke("BeforeWire", &[&[0, 0, 0, 0], &[], &[]]).is_empty());
    assert!(invoke("ReceptionFixture", &[&[0, 0, 0, 0], &[], &[], &[0]]).is_empty());
}

#[test]
fn generated_electrical_java_has_no_native_or_ref_calls() {
    let checked = check("CellElectrical.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("CellElectrical.ys", SCRIPT, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert!(!java.source.contains("dev.yog.script.Ref<"));
    assert!(!java.source.contains("YogServices"));
}

#[test]
fn component_tick_codegen_has_no_native_or_ref_calls() {
    let source = concat!(
        include_str!("../../../src/Simulation/CellElectrical.ys"),
        "\n",
        include_str!("../../../src/Simulation/BlockCode.ys"),
        "\n",
        include_str!("../../../src/Simulation/FaceDirection.ys"),
        "\n",
        include_str!("../../../src/Simulation/NeighborhoodLayout.ys"),
        "\n",
        include_str!("../../../src/Simulation/Systems/PowerBeforeWire.ys"),
        "\n",
        include_str!("../../../src/Simulation/ElectricalLayout.ys"),
        "\n",
        include_str!("../../../src/Simulation/Systems/PowerReception.ys"),
        "\n",
        include_str!("../../../src/Simulation/ComponentTick.ys"),
        "\n",
        include_str!("../../../src/Simulation/ComponentInputs.ys"),
        "\n",
        include_str!("../../../src/Simulation/ComponentStateLayout.ys"),
        "\n",
        include_str!("../../../src/Simulation/TorchRule.ys"),
        "\n",
        include_str!("../../../src/Simulation/RepeaterRule.ys"),
        "\n",
        include_str!("../../../src/Simulation/ComparatorRule.ys"),
        "\n",
        include_str!("../../../src/Simulation/ObserverRule.ys"),
    );
    let checked = check("ComponentTick.ys", source);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let java = yog_script_java::compile("ComponentTick.ys", source, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert!(java.source.contains("Decide"));
    assert!(!java.source.contains("dev.yog.script.Ref<"));
    assert!(!java.source.contains("YogServices"));
}
