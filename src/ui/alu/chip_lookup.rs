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
        let chips = &view.chips;
        // A wire endpoint may need to resolve its chip in each layout
        // sweep. Only pay for the dense index when even one pass of the
        // linear comparisons can amortize initialization + insertion.
        let build = YsGraphChipIndex::k_SlotCount as usize + chips.len();
        let pairs = view
            .wires
            .len()
            .saturating_mul(2)
            .saturating_mul(chips.len());
        let index = if pairs <= build || i32::try_from(chips.len()).is_err() {
            None
        } else {
            let endpoints = view
                .wires
                .iter()
                .map(|wire| {
                    usize::from(matches!(wire.from.node, Node::Chip(_)))
                        + usize::from(matches!(wire.to.node, Node::Chip(_)))
                })
                .sum::<usize>();
            (endpoints.saturating_mul(chips.len()) > build).then(|| Self::index(chips))
        };
        Self { chips, index }
    }

    fn index(chips: &[ChipView]) -> YsGraphChipIndex {
        let mut index = YsGraphChipIndex::new();
        for (position, chip) in chips.iter().enumerate() {
            index.ys_Include(i32::from(chip.slot), position as i32);
        }
        index
    }

    pub(super) fn get(&self, slot: u8) -> Option<&'a ChipView> {
        match &self.index {
            Some(index) => self.chips.get(index.ys_get_Item(i32::from(slot)) as usize),
            None => self.chips.iter().find(|chip| chip.slot == slot),
        }
    }
}

#[cfg(test)]
#[path = "../../Alu/Tests/chip_lookup_tests.rs"]
mod tests;
