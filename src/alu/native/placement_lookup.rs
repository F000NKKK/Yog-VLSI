use yog_script_native::{YsGraphChipIndex, YsGraphPinRanges};

use super::{layout::node_key, Edits};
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
        let index = i32::try_from(count)
            .ok()
            .filter(|&count| {
                count > 1 && YsGraphChipIndex::ys_WorthIndexing(count, requests as u64, domain, 2)
            })
            .map(|count| {
                let mut index = YsGraphChipIndex::new_overload_1(domain);
                index.ys_Build(count, |i| node_key(view.layout[i as usize].0));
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
                None => {
                    let Ok(count) = i32::try_from(self.view.layout.len()) else {
                        return self
                            .view
                            .layout
                            .iter()
                            .find(|(key, _)| *key == node)
                            .map(|(_, p)| *p);
                    };
                    let index = YsGraphChipIndex::ys_Find(count, node_key(node), |i| {
                        node_key(self.view.layout[i as usize].0)
                    });
                    usize::try_from(index)
                        .ok()
                        .and_then(|i| self.view.layout.get(i))
                        .map(|(_, p)| *p)
                }
            })
    }
}

#[cfg(test)]
#[path = "../../alu/tests/placement_lookup_tests.rs"]
mod tests;
