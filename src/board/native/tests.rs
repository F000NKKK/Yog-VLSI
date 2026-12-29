use super::*;
use crate::chip::Port;

fn chip(slot: u8, ports: &[(&str, PortMode)]) -> (u8, Installed) {
    let ports: Vec<Port> = ports
        .iter()
        .enumerate()
        .map(|(i, (l, d))| Port {
            label: l.to_string(),
            x: i as u32,
            y: 0,
            z: 0,
            dir: *d,
        })
        .collect();
    let circuit = CircuitData {
        size: 16,
        blocks: Vec::new(),
        ports: ports.clone(),
        alus: Vec::new(),
    };
    let meta = ChipMeta {
        id: format!("c{slot}"),
        tier: Tier::ALL[0],
        name: "Chip".into(),
        ports,
    };
    (slot, Installed::new(meta, circuit.clone(), circuit.vm()))
}

fn board() -> Board {
    let mut b = Board::new(Tier::ALL[0]);
    for (slot, c) in [
        chip(0, &[("A", PortMode::Input), ("Q", PortMode::Output)]),
        chip(1, &[("D", PortMode::Bidirectional)]),
    ] {
        b.chips[slot as usize] = Some(c);
    }
    b
}

fn connect(b: &mut Board, from: Pin, to: Pin) -> Result<(), String> {
    let alu = AluId {
        dimension: String::new(),
        x: 0,
        y: 0,
        z: 0,
    };
    b.apply(Request::Connect { alu, from, to })
}

#[test]
fn wires_run_from_sources_to_sinks() {
    let mut b = board();
    assert!(
        connect(
            &mut b,
            Pin::new(Node::Chip(0), "Q"),
            Pin::new(Node::Chip(1), "D")
        )
        .is_ok()
    );
    assert!(
        connect(
            &mut b,
            Pin::new(Node::Chip(1), "D"),
            Pin::new(Node::Chip(0), "A")
        )
        .is_ok(),
        "bidi is both"
    );
    assert!(
        connect(
            &mut b,
            Pin::new(Node::Chip(0), "A"),
            Pin::new(Node::Out, "N")
        )
        .is_err(),
        "A is an input"
    );
    assert!(
        connect(&mut b, Pin::new(Node::In, "N"), Pin::new(Node::Out, "X")).is_err(),
        "no side X"
    );
    assert_eq!(b.saved.wires.len(), 2);
}

#[test]
fn a_sink_takes_one_wire() {
    let mut b = board();
    connect(
        &mut b,
        Pin::new(Node::In, "N"),
        Pin::new(Node::Chip(0), "A"),
    )
    .unwrap();
    connect(
        &mut b,
        Pin::new(Node::In, "S"),
        Pin::new(Node::Chip(0), "A"),
    )
    .unwrap();
    assert_eq!(
        b.saved.wires,
        [Wire {
            from: Pin::new(Node::In, "S"),
            to: Pin::new(Node::Chip(0), "A")
        }]
    );
}

#[test]
fn a_side_is_an_input_or_an_output() {
    let mut b = board();
    connect(
        &mut b,
        Pin::new(Node::In, "N"),
        Pin::new(Node::Chip(0), "A"),
    )
    .unwrap();
    connect(
        &mut b,
        Pin::new(Node::Chip(0), "Q"),
        Pin::new(Node::Out, "N"),
    )
    .unwrap();
    assert_eq!(b.saved.wires.len(), 1, "In:N went dark");
    assert!(
        connect(
            &mut b,
            Pin::new(Node::In, "N"),
            Pin::new(Node::Chip(1), "D")
        )
        .is_err()
    );
}

#[test]
fn chips_past_the_tier_limit_sleep() {
    let mut b = board();
    let max = b.saved.tier.max_chips() as u8;
    let (_, c) = chip(max, &[("Z", PortMode::Output)]);
    b.chips[max as usize] = Some(c);
    assert!(
        connect(
            &mut b,
            Pin::new(Node::Chip(max), "Z"),
            Pin::new(Node::Chip(0), "A")
        )
        .is_err()
    );
}

#[test]
fn a_bus_has_as_many_channels_as_the_tier_sees_each_both_ways() {
    let mut b = Board::new(Tier::Wood);
    let ch = |n: &str| Pin::new(Node::Bus(2), n);
    assert!(!b.is_source(&ch("1")), "no digital cable on E yet");
    b.cables[2] = Some(cables::DIGITAL);
    assert_eq!(b.bus_channels(), 32, "wood: 8 × 4 colors");
    assert!(b.is_source(&ch("1")) && b.is_sink(&ch("1")));
    assert!(b.is_sink(&ch("32")) && !b.is_sink(&ch("33")) && !b.is_source(&ch("0")));
    assert_eq!(
        b.bus_channel(2, "32"),
        Some(31),
        "pins count from 1, Pipes' channels from 0"
    );
    assert_eq!(b.bus_rows(2), BUS_ROWS);
    b.apply(Request::BusRows {
        alu: AluId {
            dimension: String::new(),
            x: 0,
            y: 0,
            z: 0,
        },
        side: 2,
        rows: 500,
    })
    .unwrap();
    assert_eq!(b.bus_rows(2), 32, "no more rows than channels");
    // An In side straight onto a bus channel: a bus takes the sides' signals.
    let alu = AluId {
        dimension: String::new(),
        x: 0,
        y: 0,
        z: 0,
    };
    assert!(
        b.apply(Request::Connect {
            alu,
            from: Pin::new(Node::In, "N"),
            to: ch("5")
        })
        .is_ok()
    );
}

#[test]
fn reconnect_protocol_changes_only_the_expected_wire_atomically() {
    let mut b = board();
    let alu = AluId {
        dimension: String::new(),
        x: 0,
        y: 0,
        z: 0,
    };
    let from = Pin::new(Node::In, "N");
    let old = Pin::new(Node::Chip(0), "A");
    let dest = Pin::new(Node::Chip(1), "D");
    connect(&mut b, from.clone(), old.clone()).unwrap();
    connect(&mut b, Pin::new(Node::In, "S"), dest.clone()).unwrap();
    let original = b.saved.wires.clone();
    let send = |b: &mut Board, from: Pin, to: Pin| {
        let request = Request::Reconnect {
            alu: alu.clone(),
            from,
            old_to: old.clone(),
            to,
        };
        let request =
            yog_api::yog_data::read_bytes::<Request>(&yog_api::yog_data::to_bytes(&request))
                .unwrap();
        b.apply(request)
    };
    assert!(send(&mut b, from.clone(), Pin::new(Node::Chip(0), "Q")).is_err());
    assert_eq!(b.saved.wires, original);
    assert!(send(&mut b, Pin::new(Node::In, "S"), dest.clone()).is_err());
    assert_eq!(b.saved.wires, original);
    assert!(send(&mut b, from.clone(), old.clone()).is_ok());
    assert_eq!(b.saved.wires, original);
    assert!(send(&mut b, from.clone(), dest.clone()).is_ok());
    assert_eq!(
        b.saved.wires,
        [Wire {
            from: from.clone(),
            to: dest.clone()
        }]
    );
    // A duplicated or delayed move does not cut the replacement.
    assert!(send(&mut b, from.clone(), Pin::new(Node::Out, "E")).is_err());
    assert_eq!(b.saved.wires, [Wire { from, to: dest }]);
}

#[test]
fn bus_drives_match_previous_hashmap_transitions() {
    use std::collections::BTreeMap;

    let mut model = yog_script_native::YsBoardBusDrives::new();
    let mut previous = HashMap::<(u8, u8), u8>::new();
    let mut seed = 0x6a09_e667_f3bc_c909u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed >> 32
    };
    for frame in 0..1024 {
        let mut current = HashMap::new();
        // Full channel address space, duplicate aliases, empty frames and
        // repeated unchanged frames. Every raw u8 signal is preserved.
        let writes = if frame % 17 == 0 {
            0
        } else {
            (next() % 3072) as usize
        };
        for _ in 0..writes {
            let side = (next() % 6) as u8;
            let channel = next() as u8;
            let level = next() as u8;
            current.insert((side, channel), level);
            model.ys_Stage(side, channel, level);
        }
        let updates: BTreeMap<_, _> = current
            .iter()
            .filter(|(key, value)| previous.get(key) != Some(value))
            .map(|(&key, &value)| (key, value))
            .collect();
        let removals: BTreeMap<_, _> = previous
            .keys()
            .filter(|key| !current.contains_key(key))
            .map(|&key| (key, 0))
            .collect();
        let mut actual = Vec::new();
        model.ys_Commit(|s, ch, value| actual.push(((s, ch), value)));
        assert_eq!(
            actual.len(),
            updates.len() + removals.len(),
            "frame {frame}"
        );
        let (actual_updates, actual_removals) = actual.split_at(updates.len());
        assert_eq!(
            actual_updates.iter().copied().collect::<BTreeMap<_, _>>(),
            updates
        );
        assert_eq!(
            actual_removals.iter().copied().collect::<BTreeMap<_, _>>(),
            removals
        );
        previous = current;
    }
}

#[test]
fn generated_bus_drive_boundary_uses_unsigned_bytes() {
    use yog_script_native::YsBoardBusDriveState;

    let mut face = YsBoardBusDriveState::new();
    let stage: fn(&mut YsBoardBusDriveState, u8, u8) = YsBoardBusDriveState::ys_Stage;
    let channel: fn(&YsBoardBusDriveState, i32) -> u8 = YsBoardBusDriveState::ys_Channel;
    let level: fn(&YsBoardBusDriveState, i32) -> u8 = YsBoardBusDriveState::ys_Level;

    stage(&mut face, u8::MAX, u8::MAX);
    stage(&mut face, 0, 0);
    face.ys_Commit();
    assert_eq!((face.ys_Updates(), face.ys_Changes()), (2, 2));
    assert_eq!((channel(&face, 0), level(&face, 0)), (255, 255));
    assert_eq!((channel(&face, 1), level(&face, 1)), (0, 0));

    stage(&mut face, u8::MAX, 0);
    face.ys_Commit();
    assert_eq!((face.ys_Updates(), face.ys_Changes()), (1, 2));
    assert_eq!((channel(&face, 0), level(&face, 0)), (255, 0));
    assert_eq!((channel(&face, 1), level(&face, 1)), (0, 0));
}

#[test]
fn all_bus_channels_distinguish_zero_presence_and_last_write() {
    let mut drives = yog_script_native::YsBoardBusDrives::new();
    let mut emitted = Vec::new();
    for level in 0..=u8::MAX {
        // Every level and all 256 channels. First write is overwritten,
        // never published as a transient; repeated frames stay silent.
        for channel in 0..=u8::MAX {
            drives.ys_Stage(5, channel, level.wrapping_add(1));
            drives.ys_Stage(5, channel, level);
        }
        drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
        assert_eq!(emitted.len(), 256);
        assert!(
            emitted
                .iter()
                .enumerate()
                .all(|(ch, &out)| out == (5, ch as u8, level))
        );
        emitted.clear();
        for channel in 0..=u8::MAX {
            drives.ys_Stage(5, channel, level);
        }
        drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
        assert!(emitted.is_empty());
    }
    drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert_eq!(emitted.len(), 256);
    assert!(
        emitted
            .iter()
            .enumerate()
            .all(|(ch, &out)| out == (5, ch as u8, 0))
    );
    emitted.clear();
    drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert!(emitted.is_empty());
}

#[test]
fn full_bus_faces_reuse_channel_storage_without_reordering_deltas() {
    let mut drives = yog_script_native::YsBoardBusDrives::new();
    let mut emitted = Vec::new();
    for side in 0..6 {
        for channel in 0..=u8::MAX {
            drives.ys_Stage(side, channel, channel);
        }
    }
    drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    let full: Vec<_> = (0..6)
        .flat_map(|side| (0..=u8::MAX).map(move |channel| (side, channel, channel)))
        .collect();
    assert_eq!(emitted, full);

    emitted.clear();
    let changed: Vec<_> = full
        .iter()
        .filter(|&&(side, channel, _)| side % 2 == 0 && channel % 2 == 0)
        .map(|&(side, channel, value)| (side, channel, value.wrapping_add(1)))
        .collect();
    for &(side, channel, level) in &changed {
        drives.ys_Stage(side, channel, level);
    }
    drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    let mut expected = changed.clone();
    expected.extend(
        full.iter()
            .filter(|&&(side, channel, _)| side % 2 != 0 || channel % 2 != 0)
            .map(|&(side, channel, _)| (side, channel, 0)),
    );
    assert_eq!(emitted, expected);

    emitted.clear();
    for &(side, channel, level) in &full {
        drives.ys_Stage(side, channel, level);
    }
    drives.ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert_eq!(emitted, full);
}

#[test]
fn board_bus_staging_uses_valid_channels_and_clears_disconnected_cables() {
    let mut board = Board::new(Tier::Wood);
    board.cables[2] = Some(cables::DIGITAL);
    let from = Pin::new(Node::In, "N");
    let last = Pin::new(Node::In, "S");
    board.saved.wires = vec![
        Wire {
            from: from.clone(),
            to: Pin::new(Node::Bus(2), "01"),
        },
        Wire {
            from: last.clone(),
            to: Pin::new(Node::Bus(2), "1"),
        },
        Wire {
            from: from.clone(),
            to: Pin::new(Node::Bus(2), "32"),
        },
        Wire {
            from: from.clone(),
            to: Pin::new(Node::Bus(2), "33"),
        },
        Wire {
            from: from.clone(),
            to: Pin::new(Node::Bus(255), "1"),
        },
        Wire {
            from: Pin::new(Node::In, "absent"),
            to: Pin::new(Node::Bus(2), "2"),
        },
    ];
    let levels = HashMap::from([(from, 15), (last, 6)]);
    let mut emitted = Vec::new();
    board.stage_bus_drives(&levels);
    board
        .bus_driven
        .ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert_eq!(emitted, [(2, 0, 6), (2, 31, 15), (2, 1, 0)]);
    emitted.clear();
    board.stage_bus_drives(&levels);
    board
        .bus_driven
        .ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert!(emitted.is_empty());
    board.cables[2] = None;
    board.stage_bus_drives(&levels);
    board
        .bus_driven
        .ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert_eq!(emitted, [(2, 0, 0), (2, 31, 0), (2, 1, 0)]);
    emitted.clear();
    board.stage_bus_drives(&levels);
    board
        .bus_driven
        .ys_Commit(|s, ch, v| emitted.push((s, ch, v)));
    assert!(emitted.is_empty());
}

#[test]
fn generated_face_roles_preserve_all_saved_topologies_and_clear_after_edits() {
    let mut b = board();
    let alu = AluId {
        dimension: String::new(),
        x: 0,
        y: 0,
        z: 0,
    };
    for input_mask in 0..64 {
        for output_mask in 0..64 {
            b.saved.wires.clear();
            for (index, side) in SIDES.iter().enumerate() {
                if input_mask & (1 << index) != 0 {
                    b.saved.wires.push(Wire {
                        from: Pin::new(Node::In, *side),
                        to: Pin::new(Node::Chip(0), "A"),
                    });
                }
                if output_mask & (1 << index) != 0 {
                    b.saved.wires.push(Wire {
                        from: Pin::new(Node::Chip(0), "Q"),
                        to: Pin::new(Node::Out, *side),
                    });
                }
            }
            // Legacy malformed endpoints still only affect exact physical
            // names; an Out used as a source is visible, not an output sink.
            b.saved.wires.push(Wire {
                from: Pin::new(Node::Out, "X"),
                to: Pin::new(Node::Out, "invalid"),
            });
            let roles = face_roles::project(&b.saved.wires);
            assert_eq!(roles.ys_AllOutputs(), output_mask == 63);
            let view = b.view(&alu);
            for (index, side) in SIDES.iter().enumerate() {
                let expected_wired = (input_mask | output_mask) & (1 << index) != 0;
                let expected_output = output_mask & (1 << index) != 0;
                assert_eq!(roles.ys_IsWired(index as i32), expected_wired);
                assert_eq!(roles.ys_IsOutput(index as i32), expected_output);
                assert_eq!(b.side_is_output(side), expected_output);
                assert_eq!(
                    view.sides
                        .iter()
                        .find(|entry| entry.side == *side)
                        .map(|entry| entry.output),
                    expected_wired.then_some(expected_output)
                );
            }
        }
    }
    b.saved.wires.clear();
    b.saved.wires.push(Wire {
        from: Pin::new(Node::Out, "N"),
        to: Pin::new(Node::Chip(0), "A"),
    });
    let roles = face_roles::project(&b.saved.wires);
    assert!(roles.ys_IsWired(0));
    assert!(!roles.ys_IsOutput(0));
    for face in [-1, 6, 32, i32::MAX] {
        assert!(!roles.ys_IsOutput(face));
        assert!(!roles.ys_IsWired(face));
    }
    b.saved.wires.clear();
    b.cables[4] = Some(cables::ANALOG);
    let view = b.view(&alu);
    assert_eq!(view.sides.len(), 1);
    assert_eq!(view.sides[0].side, "U");
    assert!(!view.sides[0].output);
}

#[test]
fn physical_bus_sampling_preserves_order_labels_and_nested_channels() {
    let labels = [
        "0", "1", "+1", "0001", "2", "32", "33", "64", "96", "128", "192", "255", "256", "257",
        "65535", "65536", "", " 1", "1 ", "-0", "١", "１", "1\0",
    ];
    for tier in Tier::ALL {
        let capacity = (tier.digital_channels() as u16 * 4).min(cables::BUS_CHANNELS);
        let mut b = Board::new(tier);
        assert_eq!(b.bus_channels(), capacity);
        for side in 0..6u8 {
            b.cables = [None; 6];
            b.cables[side as usize] = Some(cables::DIGITAL);
            let wrong_side = (side + 1) % 6;
            b.saved.wires = labels
                .iter()
                .flat_map(|label| {
                    [
                        Node::Bus(wrong_side),
                        Node::Chip(0),
                        Node::Bus(side),
                        Node::Bus(side),
                    ]
                    .into_iter()
                    .map(move |node| Wire {
                        from: Pin::new(node, *label),
                        to: Pin::new(Node::Out, "N"),
                    })
                })
                .collect();
            for rows in [0, 1, 4, capacity, capacity + 1, u16::MAX] {
                b.saved.bus_rows = vec![(side, rows), (side, 2)];
                let expected_rows = rows.clamp(1, capacity);
                assert_eq!(b.bus_rows(side), expected_rows);
                let expected: Vec<_> = (1..=expected_rows)
                    .map(|n| n.to_string())
                    .chain(
                        b.saved
                            .wires
                            .iter()
                            .filter(|w| w.from.node == Node::Bus(side))
                            .map(|w| w.from.name.clone()),
                    )
                    .filter_map(|name| {
                        let n: u16 = name.parse().ok()?;
                        (1..=capacity)
                            .contains(&n)
                            .then(|| (Pin::new(Node::Bus(side), name), (n - 1) as u8))
                    })
                    .collect();
                let mut actual = Vec::new();
                b.sample_bus_sources(side, |pin, channel| actual.push((pin, channel)));
                assert_eq!(actual, expected, "{tier:?}/{side}/{rows}");
            }
            for label in labels {
                let number = label.parse::<u16>().ok();
                let expected = number
                    .filter(|n| (1..=capacity).contains(n))
                    .map(|n| (n - 1) as u8);
                assert_eq!(b.bus_channel(side, label), expected);
                assert_eq!(b.bus_channel(wrong_side, label), None);
                assert_eq!(b.bus_channel(255, label), None);
                assert_eq!(
                    server::nested_pin(&Pin::new(Node::Bus(side), label)),
                    number
                        .and_then(|n| n.checked_sub(1))
                        .map(|channel| crate::vm::NestedPin::Bus { side, channel })
                );
            }
        }
    }
}
