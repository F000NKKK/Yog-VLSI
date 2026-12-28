use super::*;

fn target() -> DisplayEdit {
    DisplayEdit {
        dimension: "minecraft:overworld".into(),
        pos: (1, 64, 2),
        size: 8,
        channel: 1,
    }
}

#[test]
fn normalizes_the_entire_channel_range_without_overflow() {
    let edit = target();
    for (input, expected) in [
        ("", 1),
        ("x", 1),
        ("-0", 1),
        ("0", 1),
        ("+25", 25),
        (" 239 ", 239),
        ("240", 239),
        ("65535", 239),
        ("65536", 1),
    ] {
        let out = edit.with_fields("8", input);
        assert_eq!(out.channel, expected);
        assert!(out.channel + CHANNELS - 1 <= BUS_CHANNELS);
        assert!(out.valid_fields());
    }
    for (input, expected) in [
        ("", 8),
        ("-1", 8),
        ("0", 1),
        ("1024", 1024),
        ("1025", 1024),
        ("65535", 1024),
        ("65536", 8),
    ] {
        assert_eq!(edit.with_fields(input, "1").size, expected);
    }
}

#[test]
fn requires_the_opened_display_and_current_settings() {
    let expected = target();
    let mut current = display::Display::new(display::Facing::S);
    let valid = expected.with_fields("12", "239");
    assert!(valid_submission(
        &valid,
        &expected,
        Blocks::DISPLAY,
        Some(&current)
    ));
    assert!(!valid_submission(
        &valid,
        &expected,
        Blocks::DISPLAY_PART,
        Some(&current)
    ));
    assert!(!valid_submission(&valid, &expected, Blocks::DISPLAY, None));
    for edit in [
        DisplayEdit {
            dimension: "minecraft:the_nether".into(),
            ..valid.clone()
        },
        DisplayEdit {
            pos: (1, 65, 2),
            ..valid.clone()
        },
        DisplayEdit {
            channel: 240,
            ..valid.clone()
        },
        DisplayEdit {
            channel: 0,
            ..valid.clone()
        },
        DisplayEdit {
            size: 0,
            ..valid.clone()
        },
        DisplayEdit {
            size: 1025,
            ..valid.clone()
        },
    ] {
        assert!(!valid_submission(
            &edit,
            &expected,
            Blocks::DISPLAY,
            Some(&current)
        ));
    }
    current.channel = 2;
    assert!(!valid_submission(
        &valid,
        &expected,
        Blocks::DISPLAY,
        Some(&current)
    ));
    current.channel = 1;
    current.size = 9;
    assert!(!valid_submission(
        &valid,
        &expected,
        Blocks::DISPLAY,
        Some(&current)
    ));
}

#[test]
fn preserves_the_existing_display_packet_schema() {
    let edit = target().with_fields("1024", "239");
    let bytes = yog_api::yog_data::to_bytes(&edit);
    assert_eq!(
        yog_api::yog_data::read_bytes::<DisplayEdit>(&bytes).unwrap(),
        edit
    );
}
