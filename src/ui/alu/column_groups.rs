use crate::board::{BoardView, ChipView, Node};
use yog_script_native::{YsGraphFlowDepths, YsGraphWireIndex};

/// Borrow the original chip views in their authored depth order. Deep
/// layouts keep a single mutable array and generated per-column ranges.
pub(super) enum ColumnGroups<'a> {
    Flat(Vec<&'a ChipView>),
    Small(Vec<Vec<&'a ChipView>>),
    Packed {
        count: usize,
        index: YsGraphWireIndex,
        ordered: Vec<&'a ChipView>,
    },
}

impl<'a> ColumnGroups<'a> {
    pub(super) fn new(
        view: &'a BoardView,
        depth: &YsGraphFlowDepths,
        placed: &dyn Fn(Node) -> Option<(f32, f32)>,
    ) -> Self {
        let count = depth.ys_Maximum() as usize + 1;
        if count == 1 {
            // No range table or outer column allocation for a flat graph.
            return Self::Flat(
                view.chips
                    .iter()
                    .filter(|chip| {
                        depth.ys_get_Item(i32::from(chip.slot)) == 0
                            && placed(Node::Chip(chip.slot)).is_none()
                    })
                    .collect(),
            );
        }
        // A dense grouping needs two rank passes and a prefix pass.
        // On shallow layouts append directly to the few columns.
        let scan = count.saturating_mul(view.chips.len());
        let build = view.chips.len().saturating_mul(3).saturating_add(count);
        if scan <= build
            || i32::try_from(count.saturating_add(1)).is_err()
            || i32::try_from(view.chips.len()).is_err()
        {
            let mut columns = vec![Vec::new(); count];
            for chip in &view.chips {
                let group = depth.ys_get_Item(i32::from(chip.slot)) as usize;
                if let Some(column) = columns.get_mut(group)
                    && placed(Node::Chip(chip.slot)).is_none()
                {
                    column.push(chip);
                }
            }
            return Self::Small(columns);
        }

        let groups: Vec<i32> = view
            .chips
            .iter()
            .map(|chip| {
                let group = depth.ys_get_Item(i32::from(chip.slot));
                if group >= 0 && (group as usize) < count && placed(Node::Chip(chip.slot)).is_none()
                {
                    group
                } else {
                    -1
                }
            })
            .collect();
        let mut index = YsGraphWireIndex::new();
        index.ys_RebuildGroups(&groups, count as i32);
        let end = index.ys_End(count as i32 - 1);
        let ordered = (0..end)
            .map(|rank| &view.chips[index.ys_get_Item(rank) as usize])
            .collect();
        Self::Packed {
            count,
            index,
            ordered,
        }
    }

    pub(super) fn len(&self) -> usize {
        match self {
            Self::Flat(_) => 1,
            Self::Small(columns) => columns.len(),
            Self::Packed { count, .. } => *count,
        }
    }

    pub(super) fn column_mut(&mut self, depth: usize) -> &mut [&'a ChipView] {
        match self {
            Self::Flat(column) => {
                assert_eq!(depth, 0);
                column
            }
            Self::Small(columns) => &mut columns[depth],
            Self::Packed { index, ordered, .. } => {
                let depth = depth as i32;
                &mut ordered[index.ys_Start(depth) as usize..index.ys_End(depth) as usize]
            }
        }
    }
}

#[cfg(test)]
#[path = "../../Alu/Tests/column_groups_tests.rs"]
mod tests;
