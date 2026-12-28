use super::*;

fn target(redstone: bool) -> PortEdit {
    PortEdit {
        dimension: "minecraft:overworld".into(),
        pos: (-8, 64, 21),
        label: "original".into(),
        mode: PortMode::Input,
        redstone,
        channel: 0,
    }
}

#[test]
fn legacy_and_script_fields_share_the_packet_normalization() {
    let redstone = target(true);
    for (text, expected) in [
        ("", 0),
        ("   ", 0),
        ("x", 0),
        ("-1", 0),
        ("65536", 0),
        ("+7", 7),
        ("  12 ", 12),
        ("65535", cables::BUS_CHANNELS),
        ("999", cables::BUS_CHANNELS),
    ] {
        let out = redstone.with_fields("  сигнал  ", PortMode::Output, text);
        assert_eq!(out.channel, expected);
        assert_eq!(out.label, "сигнал");
        assert!(out.same_target(&redstone));
        assert!(valid_submission(&out, &redstone, Blocks::REDSTONE_PORT));
        let bytes = yog_api::yog_data::to_bytes(&out);
        assert_eq!(
            yog_api::yog_data::read_bytes::<PortEdit>(&bytes).unwrap(),
            out
        );
    }
    let chip = target(false);
    for mode in [PortMode::Input, PortMode::Output, PortMode::Bidirectional] {
        let edit = chip.with_fields("name", mode, "120");
        assert_eq!(edit.channel, 0);
        assert!(valid_submission(&edit, &chip, PORT_INPUT));
    }
}

#[test]
fn forged_position_dimension_block_modes_and_fields_are_rejected() {
    let expected = target(true);
    let valid = expected.with_fields("valid", PortMode::Output, "256");
    assert!(valid_submission(&valid, &expected, Blocks::REDSTONE_PORT));
    let mut cases = Vec::new();
    let mut invalid = valid.clone();
    invalid.pos.0 += 1;
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid.dimension = "minecraft:the_nether".into();
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid.redstone = false;
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid.mode = PortMode::Bidirectional;
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid.channel = cables::BUS_CHANNELS + 1;
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid.label = "я".repeat(25);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid.label = "a\nb".into();
    cases.push(invalid);
    for invalid in cases {
        assert!(
            !valid_submission(&invalid, &expected, Blocks::REDSTONE_PORT),
            "{invalid:?}"
        );
    }
    assert!(!valid_submission(&valid, &expected, PORT_INPUT));
    let chip = target(false);
    assert!(!valid_submission(&chip, &chip, PORT_OUTPUT));
    let mut invalid = chip.clone();
    invalid.channel = 1;
    assert!(!valid_submission(&invalid, &chip, PORT_INPUT));
    assert_eq!(mode_from_wire(-1), None);
    assert_eq!(mode_from_wire(3), None);
    assert_eq!(mode_from_wire(0), Some(PortMode::Input));
    assert_eq!(mode_from_wire(1), Some(PortMode::Output));
    assert_eq!(mode_from_wire(2), Some(PortMode::Bidirectional));
}
