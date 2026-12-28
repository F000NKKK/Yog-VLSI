use super::*;

#[test]
fn persisted_port_channels_preserve_exact_pipes_address() {
    // Includes every legacy and valid persisted u16 value, including
    // out-of-range values clamped to the last of the 256 bus channels.
    for channel in 0..=u16::MAX {
        let port = RedstonePort {
            channel,
            ..RedstonePort::new()
        };
        let expected = if channel == 0 {
            (ANALOG, SIDE_CHANNEL)
        } else {
            (DIGITAL, (channel.min(BUS_CHANNELS) - 1) as u8)
        };
        assert_eq!(port.link(), expected, "persisted channel {channel}");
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
