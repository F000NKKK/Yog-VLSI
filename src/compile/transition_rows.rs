//! Contiguous transition descriptors in state-major, mask-minor order.

use yog_script_native::{YsTableMove, YsTableTransitionLayout};

pub(super) struct TransitionRows {
    layout: YsTableTransitionLayout,
    entries: Vec<YsTableMove>,
}

impl TransitionRows {
    pub(super) fn new(combinations: usize) -> Self {
        assert!(combinations.is_power_of_two());
        Self {
            layout: YsTableTransitionLayout::new(combinations as i64),
            entries: Vec::with_capacity(combinations),
        }
    }

    /// The appending owner enumerates all masks before beginning another row.
    pub(super) fn reserve_row(&mut self) {
        self.entries.reserve(self.layout.ys_MaskCount() as usize);
    }

    pub(super) fn push(&mut self, next: usize, steps: u32, output_start: usize) {
        self.entries.push(YsTableMove::new(
            i32::try_from(next).expect("compiled table state"),
            i32::try_from(steps).expect("compiled transition steps"),
            i64::try_from(output_start).expect("compiled trace offset"),
        ));
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn transition_count(&self, states: usize) -> usize {
        self.layout.ys_TransitionCount(states as i64) as usize
    }

    #[inline]
    pub(super) fn get(&self, state: usize, mask: usize) -> &YsTableMove {
        assert!(
            state < self.entries.len(),
            "compiled state is outside the table"
        );
        assert!(
            mask < self.layout.ys_MaskCount() as usize,
            "input mask is outside the row"
        );
        &self.entries[self.layout.ys_Index(state as i64, mask as i64) as usize]
    }

    #[cfg(test)]
    pub(super) fn entries(&self) -> &[YsTableMove] {
        &self.entries
    }

    #[cfg(test)]
    pub(super) fn rows(&self) -> std::slice::ChunksExact<'_, YsTableMove> {
        self.entries
            .chunks_exact(self.layout.ys_MaskCount() as usize)
    }

    #[cfg(test)]
    pub(super) fn allocated_bytes(&self) -> usize {
        self.entries.capacity() * std::mem::size_of::<YsTableMove>()
    }
}
