use super::*;

#[test]
fn persisted_port_channels_preserve_exact_pipes_address() {
    // Includes every legacy and valid persisted u16 value, including
    // out-of-range values clamped to the last of the 256 bus channels.
    for channel in 0..=u16::MAX {
        let link = yog_script_native::YsRedstonePortLink::new(i32::from(channel));
        let expected = if channel == 0 {
            (ANALOG, SIDE_CHANNEL)
        } else {
            (DIGITAL, (channel.min(BUS_CHANNELS) - 1) as u8)
        };
        assert_eq!(
            (
                if link.ys_Digital() { DIGITAL } else { ANALOG },
                link.ys_Index(i32::from(BUS_CHANNELS), i32::from(SIDE_CHANNEL)) as u8
            ),
            expected,
            "persisted channel {channel}",
        );
    }
}

#[test]
fn cable_face_offsets_preserve_downward_fallback_and_signed_coordinates() {
    let choices = [
        ("N", (0, 0, -1)),
        ("S", (0, 0, 1)),
        ("E", (1, 0, 0)),
        ("W", (-1, 0, 0)),
        ("U", (0, 1, 0)),
        ("D", (0, -1, 0)),
        ("", (0, -1, 0)),
        ("n", (0, -1, 0)),
        ("North", (0, -1, 0)),
        (" N", (0, -1, 0)),
        ("🌍", (0, -1, 0)),
    ];
    for x in [-30_000_000, -1, 0, 1, 30_000_000] {
        for y in [-64, -1, 0, 1, 319] {
            for z in [-30_000_000, -1, 0, 1, 30_000_000] {
                for (side, (dx, dy, dz)) in choices {
                    assert_eq!(
                        beside((x, y, z), side),
                        BlockPos {
                            x: x + dx,
                            y: y + dy,
                            z: z + dz
                        },
                        "{side} at {x},{y},{z}"
                    );
                }
            }
        }
    }
}

#[test]
fn authored_signal_level_preserves_all_byte_inputs() {
    for level in 0..=u8::MAX {
        assert_eq!(yog_script_native::ys_SignalLevel(level), level.min(15));
    }
}

#[test]
fn forgotten_port_invalidates_first_seen_state() {
    let dim = "test:forgotten-port";
    let pos = BlockPos::new(1, 2, 3);
    let key = (dim.to_string(), pos.x, pos.y, pos.z);
    PORTS.lock().insert(key.clone(), RedstonePort::new());
    PORTS_SEEN.lock().insert(key.clone());
    forget_port(dim, pos);
    assert!(!PORTS.lock().contains_key(&key));
    assert!(!PORTS_SEEN.lock().contains(&key));
    assert!(PORTS_SEEN.lock().insert(key.clone()));
    PORTS_SEEN.lock().remove(&key);
}

#[test]
fn cable_block_lifecycle_preserves_world_event_policy() {
    use std::cell::RefCell;

    let analog = Blocks::ANALOG_CABLE;
    let digital = Blocks::DIGITAL_CABLE;
    let port = Blocks::REDSTONE_PORT;
    for block in [
        analog,
        digital,
        port,
        Blocks::DISPLAY,
        "minecraft:air",
        "",
        "🚧",
    ] {
        for before in [true, false] {
            let calls = RefCell::new(Vec::new());
            yog_script_native::ys_PlaceCableBlock(
                before,
                block,
                analog,
                digital,
                port,
                || calls.borrow_mut().push("create"),
                || calls.borrow_mut().push("changed"),
            );
            let expected: &[_] = if before && block == port {
                &["create"]
            } else if !before && (block == analog || block == digital) {
                &["changed"]
            } else {
                &[]
            };
            assert_eq!(
                calls.borrow().as_slice(),
                expected,
                "place {before} {block}"
            );
            calls.borrow_mut().clear();
            yog_script_native::ys_BreakCableBlock(
                before,
                block,
                analog,
                digital,
                port,
                || calls.borrow_mut().push("forget"),
                || calls.borrow_mut().push("changed"),
            );
            let expected: &[_] = if !before && block == port {
                &["forget"]
            } else if !before && (block == analog || block == digital) {
                &["changed"]
            } else {
                &[]
            };
            assert_eq!(
                calls.borrow().as_slice(),
                expected,
                "break {before} {block}"
            );
        }
    }
}
