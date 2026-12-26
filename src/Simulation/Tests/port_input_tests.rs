use super::PendingInputs;

#[test]
fn coalesced_frames_preserve_every_three_change_sequence() {
    for sent in 0..16u8 {
        for a in 0..16u8 {
            for b in 0..16u8 {
                for c in 0..16u8 {
                    let mut inputs = PendingInputs::new([(17, sent)].into_iter());
                    let levels = [a, b, c];
                    let first = levels.into_iter().find(|&level| level != sent);
                    for level in levels {
                        inputs.set(17, level);
                    }
                    let frames = inputs.take();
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
                    let cleared = inputs.take();
                    assert!(cleared.transient.is_empty() && cleared.final_values.is_empty());
                    inputs.set(17, c);
                    let same = inputs.take();
                    assert!(same.transient.is_empty() && same.final_values.is_empty());
                }
            }
        }
    }
}

#[test]
fn frames_keep_sorted_ids_full_byte_levels_and_independent_ports() {
    let mut inputs = PendingInputs::new([(17, 0), (3, 255), (42, 4), (u32::MAX, 1)].into_iter());
    inputs.set(42, 128);
    inputs.set(17, 255);
    inputs.set(3, 0);
    inputs.set(17, 0);
    inputs.set(3, 255);
    inputs.set(u32::MAX, 16);
    inputs.set(99, 7);
    let frames = inputs.take();
    assert_eq!(frames.transient, [3, 0, 17, 255]);
    assert_eq!(frames.final_values, [3, 255, 17, 0, 42, 128, -1, 16]);
    inputs.set(42, 255);
    inputs.set(42, 0);
    inputs.set(42, 128);
    let frames = inputs.take();
    assert_eq!(frames.transient, [42, 255]);
    assert_eq!(frames.final_values, [42, 128]);
    assert!(inputs.take().final_values.is_empty());
}

#[test]
fn idle_batches_need_no_pending_scan_or_port_storage_growth() {
    assert_eq!(
        std::mem::size_of::<yog_script_native::YsPortInputState>(),
        4
    );
    let mut inputs = PendingInputs::new((0..1024).map(|id| (id, 3)));
    inputs.set(1024, 7);
    inputs.set(512, 3);
    assert!(!inputs.pending);
    assert!(inputs.take().final_values.is_empty());
    inputs.set(512, 7);
    inputs.set(512, 3);
    assert!(inputs.pending);
    let frames = inputs.take();
    assert_eq!(frames.transient, [512, 7]);
    assert_eq!(frames.final_values, [512, 3]);
    assert!(!inputs.pending);
    assert!(inputs.take().transient.is_empty());
}
