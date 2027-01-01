//! Where every node and pin of the graph is drawn: where the player put
//! it, else the In panel on the left, the Out panel on the right, the
//! buses under the In panel and the chips in columns between.

use std::collections::HashMap;
use yog_api::graphics::Vec2;
use yog_script_native::{
    YsGraphBusLayout, YsGraphColumnLayout, YsGraphLabel, YsGraphNode, YsGraphNodeGeometry,
    YsGraphPinHit, YsGraphPinRanges, YsGraphRowLayout, YsGraphView,
};

use super::flow::{flow_depths, flow_layout};
use super::placement_lookup::PlacementLookup;
use super::{
    BUS_W, CHIP_LABEL_INSET, CHIP_W, Camera, EDGE, Edits, GAP, HEAD, LABEL_INSET, PANEL_PAD,
    PIN_NAME_CUT, REACH, ROW, SIDE_GAP, SIDE_MIN_W, TEXT, TEXT_DIM, TITLE_CUT, graph_coordinates,
    graph_point,
};
use crate::board::{BoardView, ChipView, Node, Pin, SideView};
use crate::res::Strings;

/// A pin where it's drawn (local to the graph).
#[derive(Clone)]
pub(super) struct PinAt {
    pub(super) pin: Pin,
    pub(super) x: f32,
    pub(super) y: f32,
    /// How far up and down from `y` it takes the pointer (half a row, zoomed).
    pub(super) reach_y: f32,
    /// A source (a dot on a right edge); else a sink.
    pub(super) source: bool,
    pub(super) usable: bool,
}

#[derive(Default)]
pub(super) struct Layout {
    /// The unzoomed width used for automatic placement. Reuse it for
    /// subsequent paints of this fitted board, not the visible world span.
    pub(super) world_width: Option<f32>,
    pub(super) nodes: Vec<YsGraphNode>,
    pub(super) pins: Vec<PinAt>,
    pin_ranges: Option<YsGraphPinRanges>,
}

impl Layout {
    pub(super) fn pin(&self, pin: &Pin, source: bool) -> Option<&PinAt> {
        let candidates = self
            .pin_ranges
            .as_ref()
            .and_then(|index| {
                let range = index.ys_Range(node_key(pin.node));
                self.pins
                    .get(range.ys_Start() as usize..range.ys_End() as usize)
            })
            .unwrap_or(&self.pins);
        candidates
            .iter()
            .find(|p| &p.pin == pin && p.source == source)
    }

    /// Two lookups per wire scan about one full contact list on average.
    /// Build the dense index only when that estimated work exceeds its
    /// initialization and one pass over contacts; tiny/few-wire graphs keep
    /// the allocation-free linear lookup. This is a cost choice, not a limit.
    fn prepare_pin_ranges(&mut self, wire_count: usize) {
        let pins = self.pins.len();
        let words =
            2 * (YsGraphPinRanges::k_PanelCount + 2 * YsGraphPinRanges::k_SlotCount) as usize;
        if wire_count.saturating_mul(pins) <= pins.saturating_add(words)
            || i32::try_from(pins).is_err()
        {
            return;
        }
        self.build_pin_ranges();
    }

    fn build_pin_ranges(&mut self) {
        let mut index = YsGraphPinRanges::new();
        for (position, pin) in self.pins.iter().enumerate() {
            index.ys_Include(node_key(pin.pin.node), position as i32);
        }
        self.pin_ranges = Some(index);
    }

    /// The pin nearest `(x, y)` within reach.
    pub(super) fn hit(&self, x: f32, y: f32) -> Option<&PinAt> {
        let mut hit = YsGraphPinHit::new(Vec2::new(x, y), REACH * 2.0);
        let mut nearest = None;
        for pin in &self.pins {
            if hit.ys_Consider(Vec2::new(pin.x, pin.y), pin.reach_y) {
                nearest = Some(pin);
                if hit.ys_Exact() {
                    break;
                }
            }
        }
        nearest
    }

    /// The node whose title bar is at `(x, y)` (the topmost).
    pub(super) fn header(&self, x: f32, y: f32) -> Option<&YsGraphNode> {
        let index = YsGraphView::ys_TopmostHeader(&self.nodes, Vec2::new(x, y));
        usize::try_from(index).ok().and_then(|i| self.nodes.get(i))
    }
}

/// Disjoint keys for the exact board protocol node variants.
pub(super) fn node_key(node: Node) -> i32 {
    match node {
        Node::In => 0,
        Node::Out => 1,
        Node::Chip(slot) => YsGraphPinRanges::k_PanelCount + i32::from(slot),
        Node::Bus(slot) => {
            YsGraphPinRanges::k_PanelCount + YsGraphPinRanges::k_SlotCount + i32::from(slot)
        }
    }
}

/// The native board protocol is decoded at the host boundary only.
pub(super) fn node_from_key(key: i32) -> Node {
    let panels = YsGraphPinRanges::k_PanelCount;
    let slots = YsGraphPinRanges::k_SlotCount;
    match key {
        0 => Node::In,
        1 => Node::Out,
        key if (panels..panels + slots).contains(&key) => Node::Chip((key - panels) as u8),
        key if (panels + slots..panels + 2 * slots).contains(&key) => {
            Node::Bus((key - panels - slots) as u8)
        }
        _ => unreachable!("invalid graph node key: {key}"),
    }
}

/// Lays the graph out `w` wide, every node where `cam` shows it, keeping
/// the player's `edits`; `width_of` measures text.
pub(super) fn layout(
    view: &BoardView,
    edits: &Edits,
    w: f32,
    cam: Camera,
    width_of: &dyn Fn(&str) -> f32,
) -> Layout {
    let mut l = Layouter {
        view,
        edits,
        placements: PlacementLookup::new(view, edits),
        cam,
        width_of,
        out: Layout {
            world_width: Some(w),
            ..Layout::default()
        },
    };
    let (in_w, out_w) = (l.panel_w(Node::In), l.panel_w(Node::Out));
    let depth = flow_depths(view);
    let (pitch, room) = columns(depth.ys_Maximum() + 1, w, in_w + out_w);
    l.panel(Node::In, EDGE, in_w);
    l.panel(Node::Out, room - out_w - EDGE, out_w);
    let bus_at = l.buses();
    let chips_x = in_w + EDGE + SIDE_GAP;
    let auto = flow_layout(view, &|n| l.placed(n), &depth, (chips_x, pitch), &|pin| {
        l.source_y(pin, &bus_at)
    });
    for chip in &view.chips {
        let at = auto.position(chip.slot).unwrap_or((chips_x, EDGE));
        l.chip(chip, at);
    }
    l.out.prepare_pin_ranges(view.wires.len());
    l.out
}

/// The chips' columns' pitch — spread across the width `w`, closer when
/// it's narrow — and the width laid out in: `w` (at zoom 1: the default
/// places don't move as the view zooms), at least room for every column
/// between the panels (`panels` wide together).
fn columns(count: i32, w: f32, panels: f32) -> (f32, f32) {
    let layout = YsGraphColumnLayout::new(count, w, panels).ys_Resolve();
    (layout.ys_Pitch(), layout.ys_Width())
}

/// A side's row text: its name, and its port's.
fn side_text(side: &SideView) -> String {
    match &side.name {
        Some(name) => format!("{} {name}", side.side),
        None => side.side.clone(),
    }
}

/// The In or Out panel's title.
fn panel_title(node: Node) -> String {
    if node == Node::In {
        Strings::screen_alu_inputs()
    } else {
        Strings::screen_alu_outputs()
    }
}

/// A row's pin's height in the world: row `row` of a node whose top is `y`.
pub(super) fn row_y(y: f32, row: usize) -> f32 {
    YsGraphRowLayout::new(y, row as f32).ys_PinY()
}

/// A chip's height: its title and its longer side of pins.
pub(super) fn chip_height(chip: &ChipView) -> f32 {
    let ins = chip.pins.iter().filter(|(_, m)| m.inputs()).count();
    let outs = chip.pins.iter().filter(|(_, m)| m.outputs()).count();
    HEAD + ins.max(outs).max(1) as f32 * ROW + 2.0
}

/// One layout being made: laid out in the world, drawn where the camera
/// shows it.
struct Layouter<'a> {
    view: &'a BoardView,
    edits: &'a Edits,
    placements: PlacementLookup<'a>,
    cam: Camera,
    width_of: &'a dyn Fn(&str) -> f32,
    out: Layout,
}

impl Layouter<'_> {
    /// Where the player put `node`: moved here, else as the server has it.
    fn placed(&self, node: Node) -> Option<(f32, f32)> {
        self.placements.position(node)
    }

    /// `s` cut to `room` wide, with an ellipsis if it had to be.
    fn fit(&self, s: &str, room: f32) -> String {
        if (self.width_of)(s) <= room {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && (self.width_of)(&format!("{t}…")) > room {
            t.pop();
        }
        format!("{t}…")
    }

    /// A label at world `(x, y)`.
    fn label(&self, text: String, position: (f32, f32), color: u32) -> YsGraphLabel {
        YsGraphLabel::new(text, self.cam.ys_ToLocal(graph_point(position)), color)
    }

    /// A pin at world `at`.
    fn pin(&mut self, pin: Pin, at: (f32, f32), source: bool, usable: bool) {
        let (x, y) = graph_coordinates(self.cam.ys_ToLocal(graph_point(at)));
        self.out.pins.push(PinAt {
            pin,
            x,
            y,
            reach_y: ROW * self.cam.ys_Zoom() / 2.0,
            source,
            usable,
        });
    }

    /// The In or Out panel's width: its title's and its rows' widest.
    fn panel_w(&self, node: Node) -> f32 {
        self.view
            .sides
            .iter()
            .map(|s| (self.width_of)(&side_text(s)))
            .chain([(self.width_of)(&panel_title(node))])
            .fold(SIDE_MIN_W, |a, b| a.max(b + PANEL_PAD))
    }

    /// The ALU's sides: In (its sources) or Out (its sinks), `pw` wide, at
    /// `default_x` unless moved.
    fn panel(&mut self, node: Node, default_x: f32, pw: f32) {
        let (x, y) = self.placed(node).unwrap_or((default_x, EDGE));
        let source = node == Node::In;
        let mut labels = Vec::new();
        for (row, side) in self.view.sides.iter().enumerate() {
            let geometry = YsGraphRowLayout::new(y, row as f32).ys_Resolve();
            let usable = !source || !side.output;
            let text = side_text(side);
            let tx = if source {
                x + LABEL_INSET
            } else {
                x + pw - LABEL_INSET - (self.width_of)(&text)
            };
            labels.push(self.label(
                text,
                (tx, geometry.ys_LabelY()),
                if usable { TEXT } else { TEXT_DIM },
            ));
            let px = if source { x + pw } else { x };
            self.pin(
                Pin::new(node, &side.side),
                (px, geometry.ys_PinY()),
                source,
                usable,
            );
        }
        self.out.nodes.push(YsGraphNode::new(
            node_key(node),
            YsGraphNodeGeometry::new(
                Vec2::new(x, y),
                Vec2::new(pw, HEAD + self.view.sides.len() as f32 * ROW + 2.0),
                HEAD,
                1.0,
            )
            .ys_Project(self.cam),
            panel_title(node),
            true,
            labels,
        ));
    }

    /// The buses, under the In panel unless moved. Where each is.
    fn buses(&mut self) -> HashMap<u8, (f32, f32)> {
        let mut bus_y = EDGE + HEAD + self.view.sides.len() as f32 * ROW + 2.0 + GAP;
        let mut bus_at = HashMap::new();
        for bus in &self.view.buses {
            let node = Node::Bus(bus.index);
            let rows = self.edits.rows.get(&bus.index).copied().unwrap_or(bus.rows);
            let geometry = YsGraphBusLayout::new(i32::from(rows), i32::from(bus.channels));
            let n_rows = geometry.ys_Rows() as u16;
            let nh = geometry.ys_Height();
            let (x, y) = self.placed(node).unwrap_or((EDGE, bus_y));
            bus_at.insert(bus.index, (x, y));
            bus_y += nh + GAP;
            let mut labels = Vec::new();
            for n in 1..=n_rows {
                let row = usize::from(n - 1);
                let geometry = YsGraphRowLayout::new(y, row as f32).ys_Resolve();
                let name = n.to_string();
                let tx = x + (BUS_W - (self.width_of)(&name)) / 2.0;
                labels.push(self.label(name.clone(), (tx, geometry.ys_LabelY()), TEXT));
                for source in [false, true] {
                    let px = if source { x + BUS_W } else { x };
                    self.pin(
                        Pin::new(node, name.as_str()),
                        (px, geometry.ys_PinY()),
                        source,
                        true,
                    );
                }
            }
            let title = self.fit(&Strings::screen_alu_bus(&bus.side), BUS_W - TITLE_CUT);
            self.out.nodes.push(YsGraphNode::new(
                node_key(node),
                YsGraphNodeGeometry::new(Vec2::new(x, y), Vec2::new(BUS_W, nh), HEAD, 1.0)
                    .ys_Project(self.cam),
                title,
                true,
                labels,
            ));
        }
        bus_at
    }

    /// Where a source pin of the board's sides or buses is (world height).
    fn source_y(&self, pin: &Pin, bus_at: &HashMap<u8, (f32, f32)>) -> Option<f32> {
        match pin.node {
            Node::In => self
                .view
                .sides
                .iter()
                .position(|s| s.side == pin.name)
                .map(|r| row_y(self.placed(Node::In).unwrap_or((EDGE, EDGE)).1, r)),
            Node::Bus(i) => {
                let (_, y) = *bus_at.get(&i)?;
                let n: usize = pin.name.parse().ok()?;
                Some(row_y(y, n.checked_sub(1)?))
            }
            _ => None,
        }
    }

    /// A chip, where the player put it, else at `auto`.
    fn chip(&mut self, chip: &ChipView, auto: (f32, f32)) {
        let node = Node::Chip(chip.slot);
        let (x, y) = self.placed(node).unwrap_or(auto);
        let color = if chip.active { TEXT } else { TEXT_DIM };
        let mut labels = Vec::new();
        for source in [false, true] {
            let names = chip
                .pins
                .iter()
                .filter(|(_, m)| if source { m.outputs() } else { m.inputs() });
            for (row, (name, _)) in names.enumerate() {
                let geometry = YsGraphRowLayout::new(y, row as f32).ys_Resolve();
                let text = self.fit(name, CHIP_W / 2.0 - PIN_NAME_CUT);
                let tx = if source {
                    x + CHIP_W - CHIP_LABEL_INSET - (self.width_of)(&text)
                } else {
                    x + CHIP_LABEL_INSET
                };
                labels.push(self.label(text, (tx, geometry.ys_LabelY()), color));
                let px = if source { x + CHIP_W } else { x };
                self.pin(
                    Pin::new(node, name.as_str()),
                    (px, geometry.ys_PinY()),
                    source,
                    chip.active,
                );
            }
        }
        let title = if chip.active {
            format!("{} {}", u16::from(chip.slot) + 1, chip.name)
        } else {
            let sleeping = Strings::screen_alu_sleeping();
            format!("{} {} ({sleeping})", u16::from(chip.slot) + 1, chip.name)
        };
        let title = self.fit(&title, CHIP_W - TITLE_CUT);
        self.out.nodes.push(YsGraphNode::new(
            node_key(node),
            YsGraphNodeGeometry::new(
                Vec2::new(x, y),
                Vec2::new(CHIP_W, chip_height(chip)),
                HEAD,
                1.0,
            )
            .ys_Project(self.cam),
            title,
            chip.active,
            labels,
        ));
    }
}

#[cfg(test)]
#[path = "../../alu/tests/column_layout_tests.rs"]
mod column_layout_tests;

#[cfg(test)]
#[path = "../../alu/tests/row_layout_tests.rs"]
mod row_layout_tests;

#[cfg(test)]
#[path = "../../alu/tests/pin_ranges_tests.rs"]
mod pin_ranges_tests;

#[cfg(test)]
#[path = "../../alu/tests/pin_hit_tests.rs"]
mod pin_hit_tests;

#[cfg(test)]
#[path = "../../alu/tests/graph_node_geometry_tests.rs"]
mod graph_node_geometry_tests;
