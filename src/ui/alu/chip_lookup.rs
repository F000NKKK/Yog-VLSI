use crate::board::{BoardView, ChipView, Node};
use yog_script_native::YsGraphChipIndex;

/// A borrowed board snapshot, indexed by the exact protocol slot. The
/// generated model owns only position metadata, not copies of the chips.
pub(super) struct ChipLookup<'a> {
    chips: &'a [ChipView],
    index: Option<YsGraphChipIndex>,
}

impl<'a> ChipLookup<'a> {
    pub(super) fn new(view: &'a BoardView) -> Self {
        // A wire endpoint may need to resolve its chip in each layout sweep.
        Self::for_requests(&view.chips, view.wires.len().saturating_mul(2), || {
            view.wires
                .iter()
                .map(|wire| {
                    usize::from(matches!(wire.from.node, Node::Chip(_)))
                        + usize::from(matches!(wire.to.node, Node::Chip(_)))
                })
                .sum()
        })
    }

    /// The painter's workload includes unwired chip contacts. Skip the
    /// request-count scan itself when even the upper bound is too small.
    pub(super) fn for_pin_colors(view: &'a BoardView, pins: &[super::layout::PinAt]) -> Self {
        Self::for_requests(&view.chips, pins.len(), || {
            pins.iter()
                .filter(|pin| pin.usable && matches!(pin.pin.node, Node::Chip(_)))
                .count()
        })
    }

    fn for_requests(
        chips: &'a [ChipView],
        upper_bound: usize,
        requests: impl FnOnce() -> usize,
    ) -> Self {
        let build = YsGraphChipIndex::k_SlotCount as usize + chips.len();
        let worth_indexing = |count: usize| count.saturating_mul(chips.len()) > build;
        let index = (i32::try_from(chips.len()).is_ok()
            && worth_indexing(upper_bound)
            && worth_indexing(requests()))
        .then(|| Self::index(chips));
        Self { chips, index }
    }

    fn index(chips: &[ChipView]) -> YsGraphChipIndex {
        let mut index = YsGraphChipIndex::new();
        for (position, chip) in chips.iter().enumerate() {
            index.ys_Include(i32::from(chip.slot), position as i32);
        }
        index
    }

    pub(super) fn indexed(&self) -> bool {
        self.index.is_some()
    }

    pub(super) fn scan(chips: &'a [ChipView], slot: u8) -> Option<&'a ChipView> {
        chips.iter().find(|chip| chip.slot == slot)
    }

    pub(super) fn get(&self, slot: u8) -> Option<&'a ChipView> {
        match &self.index {
            Some(index) => self.chips.get(index.ys_get_Item(i32::from(slot)) as usize),
            None => Self::scan(self.chips, slot),
        }
    }
}

#[cfg(test)]
#[path = "../../Alu/Tests/chip_lookup_tests.rs"]
mod tests;
