use crate::board::ChipView;

/// A key below which every real height sorts: chips with nothing to go by
/// keep their place among the rest.
pub(super) const UNKNOWN: f32 = f32::MAX / 2.0;
pub(super) const UNKNOWN_STEP: f32 = 1e-3;

/// Reuses one ranking buffer for every column and sweep of a layout.
/// The order is stable even for duplicate slots and identical NaN payloads.
#[derive(Default)]
pub(super) struct ColumnOrder<'a> {
    ranked: Vec<(f32, &'a ChipView)>,
}

impl<'a> ColumnOrder<'a> {
    #[cfg(test)]
    pub(super) fn storage(&self) -> (*const (f32, &'a ChipView), usize) {
        (self.ranked.as_ptr(), self.ranked.capacity())
    }

    pub(super) fn sort(&mut self, column: &mut [&'a ChipView], key: &dyn Fn(u8) -> Option<f32>) {
        if column.len() < 2 {
            return;
        }
        if let [a, b] = column {
            let first = key(a.slot).unwrap_or(UNKNOWN);
            let second = key(b.slot).unwrap_or(UNKNOWN_STEP + UNKNOWN);
            if first.total_cmp(&second).then(a.slot.cmp(&b.slot)).is_gt() {
                column.swap(0, 1);
            }
            return;
        }
        self.ranked.clear();
        self.ranked
            .extend(column.iter().enumerate().map(|(i, &chip)| {
                (
                    key(chip.slot).unwrap_or(i as f32 * UNKNOWN_STEP + UNKNOWN),
                    chip,
                )
            }));
        self.ranked
            .sort_by(|(a, ac), (b, bc)| a.total_cmp(b).then(ac.slot.cmp(&bc.slot)));
        for (chip, (_, sorted)) in column.iter_mut().zip(&self.ranked) {
            *chip = sorted;
        }
    }
}
