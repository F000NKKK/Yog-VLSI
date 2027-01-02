use crate::board::{BoardView, ChipView, Node};
use yog_script_native::{YsGraphChipIndex, YsGraphContact};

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
    pub(super) fn for_pin_colors(view: &'a BoardView, pins: &[YsGraphContact]) -> Self {
        Self::for_requests(&view.chips, pins.len(), || {
            pins.iter().filter(|pin| pin.ys_UsesChipColor()).count()
        })
    }

    fn for_requests(
        chips: &'a [ChipView],
        upper_bound: usize,
        requests: impl FnOnce() -> usize,
    ) -> Self {
        let count = i32::try_from(chips.len()).ok();
        let worth_indexing = |requests: usize| {
            count.is_some_and(|count| {
                YsGraphChipIndex::ys_WorthIndexing(
                    count,
                    requests as u64,
                    YsGraphChipIndex::k_SlotCount,
                    1,
                )
            })
        };
        let index =
            (worth_indexing(upper_bound) && worth_indexing(requests())).then(|| Self::index(chips));
        Self { chips, index }
    }

    fn index(chips: &[ChipView]) -> YsGraphChipIndex {
        let mut index = YsGraphChipIndex::new();
        index.ys_Build(chips.len() as i32, |i| i32::from(chips[i as usize].slot));
        index
    }

    pub(super) fn indexed(&self) -> bool {
        self.index.is_some()
    }

    pub(super) fn scan(chips: &'a [ChipView], slot: u8) -> Option<&'a ChipView> {
        let Ok(count) = i32::try_from(chips.len()) else {
            return chips.iter().find(|chip| chip.slot == slot);
        };
        let index = YsGraphChipIndex::ys_Find(count, i32::from(slot), |i| {
            i32::from(chips[i as usize].slot)
        });
        usize::try_from(index).ok().and_then(|i| chips.get(i))
    }

    pub(super) fn get(&self, slot: u8) -> Option<&'a ChipView> {
        match &self.index {
            Some(index) => self.chips.get(index.ys_get_Item(i32::from(slot)) as usize),
            None => Self::scan(self.chips, slot),
        }
    }
}

#[cfg(test)]
#[path = "../../alu/tests/chip_lookup_tests.rs"]
mod tests;
