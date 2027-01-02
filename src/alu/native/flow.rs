//! Where the chips the player hasn't placed go: in columns by how far down
//! the flow each is (what feeds a chip stands left of it), each column in
//! the order of where what feeds its chips is — wires run left to right
//! and cross little.

use yog_script_native::{YsGraphColumnLayout, YsGraphFlowDepths};

use super::chip_lookup::ChipLookup;
use super::column_groups::ColumnGroups;
use super::column_order::ColumnOrder;
use super::connections::Connections;
use super::flow_positions::FlowPositions;
use super::layout::{chip_height, row_y};
use super::EDGE;
use crate::board::{BoardView, ChipView, Node, Pin};

/// Project board protocol slots and links into the authored depth model.
pub(super) fn flow_depths(view: &BoardView) -> YsGraphFlowDepths {
    let slots: Vec<i32> = view.chips.iter().map(|chip| i32::from(chip.slot)).collect();
    let links: Vec<i32> = view
        .wires
        .iter()
        .filter_map(|wire| match (wire.from.node, wire.to.node) {
            (Node::Chip(from), Node::Chip(to)) => Some([i32::from(from), i32::from(to)]),
            _ => None,
        })
        .flatten()
        .collect();
    let mut depths = YsGraphFlowDepths::new();
    depths.ys_Calculate(&slots, &links);
    depths
}

/// Where the chips the player hasn't placed go: a column each depth
/// ([`flow_depths`]) from `x0`, `pitch` apart, each column sorted by the
/// mean height of what feeds its chips (`source_y` for the sides' and
/// buses' pins; a chip's own outputs where it was put).
pub(super) fn flow_layout(
    view: &BoardView,
    placed: &dyn Fn(Node) -> Option<(f32, f32)>,
    depth: &YsGraphFlowDepths,
    (x0, pitch): (f32, f32),
    source_y: &dyn Fn(&Pin) -> Option<f32>,
) -> FlowPositions {
    Flow::new(view, placed, source_y, FlowPositions::new()).layout(depth, (x0, pitch))
}

fn mean(ys: impl Iterator<Item = f32>) -> Option<f32> {
    let (total, count) = ys.fold((-0.0_f32, 0usize), |(sum, count), y| (sum + y, count + 1));
    (count != 0).then(|| total / count as f32)
}

/// The columns being laid out: where each chip is so far.
struct Flow<'a> {
    view: &'a BoardView,
    connections: Connections<'a>,
    chips: ChipLookup<'a>,
    placed: &'a dyn Fn(Node) -> Option<(f32, f32)>,
    source_y: &'a dyn Fn(&Pin) -> Option<f32>,
    at: FlowPositions,
}

impl<'a> Flow<'a> {
    fn new(
        view: &'a BoardView,
        placed: &'a dyn Fn(Node) -> Option<(f32, f32)>,
        source_y: &'a dyn Fn(&Pin) -> Option<f32>,
        at: FlowPositions,
    ) -> Self {
        Self {
            view,
            connections: Connections::new(view),
            chips: ChipLookup::new(view),
            placed,
            source_y,
            at,
        }
    }

    fn layout(self, depth: &YsGraphFlowDepths, geometry: (f32, f32)) -> FlowPositions {
        let mut order = ColumnOrder::default();
        self.layout_ordered(
            depth,
            geometry,
            |column, key| order.sort(column, key),
            Self::stack,
        )
    }

    fn layout_ordered(
        mut self,
        depth: &YsGraphFlowDepths,
        (x0, pitch): (f32, f32),
        mut sort: impl FnMut(&mut [&'a ChipView], &dyn Fn(u8) -> Option<f32>),
        mut stack: impl FnMut(&mut Self, &[&'a ChipView], f32),
    ) -> FlowPositions {
        let max_depth = depth.ys_Maximum();
        let mut columns = ColumnGroups::new(self.view, depth, self.placed);
        debug_assert_eq!(columns.len(), max_depth as usize + 1);
        YsGraphColumnLayout::ys_VisitSweeps(max_depth, |d, backward, combine| {
            let column = columns.column_mut(d as usize);
            if backward {
                sort(column, &|slot| self.feeds(slot));
            } else {
                sort(column, &|slot| {
                    YsGraphColumnLayout::ys_ResolveFeed(
                        self.fed_from(slot),
                        self.feeds(slot),
                        combine,
                    )
                });
            }
            stack(&mut self, column, x0 + d as f32 * pitch);
        });
        self.at
    }

    /// Where the chip in `slot` is: placed, else laid out so far.
    fn chip_at(&self, slot: u8) -> Option<(f32, f32)> {
        (self.placed)(Node::Chip(slot)).or_else(|| self.at.position(slot))
    }

    /// The height of a chip's pin `pin`, among its outputs or its inputs.
    fn chip_pin_y(&self, pin: &Pin, output: bool) -> Option<f32> {
        let Node::Chip(slot) = pin.node else {
            return None;
        };
        let chip = self.chips.get(slot)?;
        let row = chip
            .pins
            .iter()
            .filter(|(_, m)| if output { m.outputs() } else { m.inputs() })
            .position(|(n, _)| *n == pin.name)?;
        let (_, y) = self.chip_at(slot)?;
        Some(row_y(y, row))
    }

    /// Where a wire into `pin` ends: a chip's input row, or an Out side's.
    fn input_y(&self, pin: &Pin) -> Option<f32> {
        match pin.node {
            Node::Chip(_) => self.chip_pin_y(pin, false),
            Node::Out => {
                let row = self.view.sides.iter().position(|s| s.side == pin.name)?;
                let (_, y) = (self.placed)(Node::Out).unwrap_or((0.0, EDGE));
                Some(row_y(y, row))
            }
            _ => None,
        }
    }

    /// The mean height of what feeds the chip in `slot`.
    fn fed_from(&self, slot: u8) -> Option<f32> {
        mean(
            self.connections.incoming(slot).filter_map(|w| {
                (self.source_y)(&w.from).or_else(|| self.chip_pin_y(&w.from, true))
            }),
        )
    }

    /// The mean height of what the chip in `slot` feeds.
    fn feeds(&self, slot: u8) -> Option<f32> {
        mean(
            self.connections
                .outgoing(slot)
                .filter_map(|w| self.input_y(&w.to)),
        )
    }

    /// Stacks `column` at `x`, each chip level with what feeds it where
    /// there's room.
    fn stack(&mut self, column: &[&ChipView], x: f32) {
        let mut floor = EDGE;
        for chip in column {
            let feed = self.fed_from(chip.slot);
            let y = YsGraphColumnLayout::ys_Place(floor, feed);
            self.at.set_position(chip.slot, (x, y));
            floor = YsGraphColumnLayout::ys_Advance(y, chip_height(chip));
        }
    }
}

#[cfg(test)]
#[path = "../../alu/tests/flow_sort_tests.rs"]
mod sort_tests;

#[cfg(test)]
#[path = "../../alu/tests/flow_positions_tests.rs"]
mod positions_tests;
