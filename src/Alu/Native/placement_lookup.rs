use yog_script_native::{YsGraphChipIndex, YsGraphPinRanges};

use super::{Edits, layout::node_key};
use crate::board::{BoardView, Node};

/// Immutable placement metadata for one layout pass. Coordinates remain in
/// the borrowed snapshot; pending user edits always take priority.
pub(super) struct PlacementLookup<'a> {
    view: &'a BoardView,
    edits: &'a Edits,
    index: Option<YsGraphChipIndex>,
}

impl<'a> PlacementLookup<'a> {
    pub(super) fn new(view: &'a BoardView, edits: &'a Edits) -> Self {
        let count = view.layout.len();
        let domain = YsGraphPinRanges::k_PanelCount + 2 * YsGraphPinRanges::k_SlotCount;
        // Every node is placed at least once; chips and wire endpoints also
        // ask for coordinates during flow sweeps. Tiny snapshots need no
        // dense allocation, regardless of the graph's size. A successful
        // linear lookup visits roughly half the stored placements.
        let requests = 2usize
            .saturating_add(view.buses.len())
            .saturating_add(view.chips.len().saturating_mul(2))
            .saturating_add(view.wires.len().saturating_mul(2));
        let index = (count > 1
            && i32::try_from(count).is_ok()
            && requests.saturating_mul(count) / 2 > (domain as usize).saturating_add(count))
        .then(|| {
            let mut index = YsGraphChipIndex::new_overload_1(domain);
            for (position, &(node, _)) in view.layout.iter().enumerate() {
                index.ys_Include(node_key(node), position as i32);
            }
            index
        });
        Self { view, edits, index }
    }

    pub(super) fn position(&self, node: Node) -> Option<(f32, f32)> {
        self.edits
            .moved
            .get(&node)
            .copied()
            .or_else(|| match &self.index {
                Some(index) => self
                    .view
                    .layout
                    .get(index.ys_get_Item(node_key(node)) as usize)
                    .map(|(_, point)| *point),
                None => self
                    .view
                    .layout
                    .iter()
                    .find(|(key, _)| *key == node)
                    .map(|(_, point)| *point),
            })
    }
}

#[cfg(test)]
#[path = "../../Alu/Tests/placement_lookup_tests.rs"]
mod tests;
