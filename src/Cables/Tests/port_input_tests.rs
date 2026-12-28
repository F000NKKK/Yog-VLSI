use yog_script_native::YsPendingInputs;

fn inputs(ports: impl IntoIterator<Item = (u32, u8)>) -> YsPendingInputs {
    let mut inputs = YsPendingInputs::new();
    for (index, level) in ports {
        inputs.ys_Register(index, level);
    }
    inputs
}

struct InputFrames {
    transient: Vec<i32>,
    final_values: Vec<i32>,
}

fn take(inputs: &mut YsPendingInputs) -> InputFrames {
    let mut frames = InputFrames {
        transient: Vec::new(),
        final_values: Vec::new(),
    };
    inputs.ys_Take(
        |index, level| frames.transient.extend([index as i32, i32::from(level)]),
        |index, level| frames.final_values.extend([index as i32, i32::from(level)]),
    );
    frames
}

#[test]
fn coalesced_frames_preserve_every_three_change_sequence() {
    for sent in 0..16u8 {
        for a in 0..16u8 {
            for b in 0..16u8 {
                for c in 0..16u8 {
                    let mut inputs = inputs([(17, sent)]);
                    let levels = [a, b, c];
                    let first = levels.into_iter().find(|&level| level != sent);
                    for level in levels {
                        inputs.ys_Set(17, level);
                    }
                    let frames = take(&mut inputs);
                    let transient = first
                        .filter(|_| c == sent)
                        .map(|first| [17, i32::from(first)]);
                    let final_values = first.map(|_| [17, i32::from(c)]);
                    assert_eq!(
                        frames.transient.as_slice(),
                        transient.as_ref().map(|x| x.as_slice()).unwrap_or_default()
                    );
                    assert_eq!(
                        frames.final_values.as_slice(),
                        final_values
                            .as_ref()
                            .map(|x| x.as_slice())
                            .unwrap_or_default()
                    );
                    let cleared = take(&mut inputs);
                    assert!(cleared.transient.is_empty() && cleared.final_values.is_empty());
                    inputs.ys_Set(17, c);
                    let same = take(&mut inputs);
                    assert!(same.transient.is_empty() && same.final_values.is_empty());
                }
            }
        }
    }
}

#[test]
fn frames_keep_sorted_ids_full_byte_levels_and_independent_ports() {
    let mut inputs = inputs([(17, 0), (3, 255), (42, 4), (u32::MAX, 1)]);
    inputs.ys_Set(42, 128);
    inputs.ys_Set(17, 255);
    inputs.ys_Set(3, 0);
    inputs.ys_Set(17, 0);
    inputs.ys_Set(3, 255);
    inputs.ys_Set(u32::MAX, 16);
    inputs.ys_Set(99, 7);
    let frames = take(&mut inputs);
    assert_eq!(frames.transient, [3, 0, 17, 255]);
    assert_eq!(frames.final_values, [3, 255, 17, 0, 42, 128, -1, 16]);
    inputs.ys_Set(42, 255);
    inputs.ys_Set(42, 0);
    inputs.ys_Set(42, 128);
    let frames = take(&mut inputs);
    assert_eq!(frames.transient, [42, 255]);
    assert_eq!(frames.final_values, [42, 128]);
    assert!(take(&mut inputs).final_values.is_empty());
}

#[test]
fn idle_batches_need_no_pending_scan_or_port_storage_growth() {
    assert_eq!(
        std::mem::size_of::<yog_script_native::YsPortInputState>(),
        8
    );
    let mut inputs = inputs((0..1024).map(|id| (id, 3)));
    inputs.ys_Set(1024, 7);
    inputs.ys_Set(512, 3);
    assert!(!inputs.ys_Pending());
    assert!(take(&mut inputs).final_values.is_empty());
    inputs.ys_Set(512, 7);
    inputs.ys_Set(512, 3);
    assert!(inputs.ys_Pending());
    let frames = take(&mut inputs);
    assert_eq!(frames.transient, [512, 7]);
    assert_eq!(frames.final_values, [512, 3]);
    assert!(!inputs.ys_Pending());
    assert!(take(&mut inputs).transient.is_empty());
}

#[test]
fn duplicate_registration_replaces_initial_level_and_empty_topology_stays_idle() {
    let mut empty = inputs([]);
    empty.ys_Set(0, 255);
    assert!(!empty.ys_Pending());
    assert!(take(&mut empty).final_values.is_empty());

    let mut ports = inputs([(u32::MAX, 1), (0, 2), (u32::MAX, 3), (0, 4)]);
    ports.ys_Set(0, 4);
    ports.ys_Set(u32::MAX, 3);
    assert!(!ports.ys_Pending());
    ports.ys_Set(u32::MAX, 5);
    ports.ys_Set(0, 6);
    assert_eq!(take(&mut ports).final_values, [0, 6, -1, 5]);
}

#[test]
fn sparse_topology_keeps_every_unsigned_id_in_order_across_many_frames() {
    // IDs spread across the unsigned range; no size-dependent direct index.
    let ids: Vec<_> = (0..1024u32).map(|id| id.wrapping_mul(4_194_301)).collect();
    let mut inputs = inputs(ids.iter().rev().map(|&id| (id, 0)));
    let mut sent = [0u8; 1024];
    let mut random = 0x594f_4721u32;
    for _ in 0..256 {
        let mut desired = sent;
        let mut first_change = [None; 1024];
        for _ in 0..256 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let at = ((random >> 8) as usize) & 1023;
            let level = (random >> 24) as u8;
            inputs.ys_Set(ids[at], level);
            if desired[at] != level {
                first_change[at].get_or_insert(level);
                desired[at] = level;
            }
        }
        let frames = take(&mut inputs);
        let mut transient = Vec::new();
        let mut final_values = Vec::new();
        for (at, &id) in ids.iter().enumerate() {
            if let Some(first) = first_change[at] {
                if desired[at] == sent[at] {
                    transient.extend([id as i32, i32::from(first)]);
                }
                final_values.extend([id as i32, i32::from(desired[at])]);
            }
        }
        assert_eq!(frames.transient, transient);
        assert_eq!(frames.final_values, final_values);
        assert!(!inputs.ys_Pending());
        sent = desired;
    }
}
