use super::{UNKNOWN, UNKNOWN_STEP, sort_by};
use crate::board::ChipView;
use crate::ui::alu::tests::view;
use std::cell::Cell;

#[test]
fn packed_column_sort_matches_previous_stable_total_order() {
    let source = view().chips[0].clone();
    let chips: Vec<_> = (0..256)
        .map(|i| {
            let mut chip = source.clone();
            chip.slot = ((i * 13) % 29) as u8;
            chip.name = format!("chip {i}");
            chip
        })
        .collect();
    let key = |slot: u8| match slot % 9 {
        0 => None,
        1 => Some(0.0),
        2 => Some(-0.0),
        3 => Some(f32::INFINITY),
        4 => Some(f32::NEG_INFINITY),
        5 => Some(f32::from_bits(0x7fc0_0002)),
        6 => Some(f32::from_bits(0xffc0_0001)),
        _ => Some(7.0),
    };
    for count in [0, 1, 2, 16, 256] {
        let mut actual: Vec<&ChipView> = chips[..count].iter().collect();
        let keys: Vec<_> = actual
            .iter()
            .enumerate()
            .map(|(i, c)| key(c.slot).unwrap_or(i as f32 * UNKNOWN_STEP + UNKNOWN))
            .collect();
        let mut ranks: Vec<_> = (0..actual.len()).collect();
        ranks.sort_by(|&a, &b| {
            keys[a]
                .total_cmp(&keys[b])
                .then(actual[a].slot.cmp(&actual[b].slot))
        });
        let expected: Vec<_> = ranks.into_iter().map(|rank| actual[rank]).collect();
        let calls = Cell::new(0);
        sort_by(&mut actual, &|slot| {
            calls.set(calls.get() + 1);
            key(slot)
        });
        assert!(
            actual
                .iter()
                .zip(&expected)
                .all(|(a, b)| std::ptr::eq(*a, *b))
        );
        assert_eq!(calls.get(), if count < 2 { 0 } else { count });
    }
}
