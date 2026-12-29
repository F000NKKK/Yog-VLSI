use yog_script_native::YsComparatorSignal;

#[test]
fn comparator_signal_preserves_both_modes_for_every_byte_input() {
    // Includes legal redstone levels 0..15 and every representable host byte.
    for back in 0..=u8::MAX {
        for side in 0..=u8::MAX {
            let signal = YsComparatorSignal::new(i32::from(back), i32::from(side));
            assert_eq!(
                signal.ys_Compare(),
                i32::from(if back >= side { back } else { 0 })
            );
            assert_eq!(signal.ys_Subtract(), i32::from(back.saturating_sub(side)));
        }
    }
}
