//! Drawing the graph: the grid, the wires (glowing where they carry a
//! signal), the nodes and their pins, the wire being drawn.

use std::collections::{HashMap, HashSet};

use yog_api::gfx_draw2d::{Canvas2D, ClippedCanvas};
use yog_api::ui::{Rect, Vec2};
use yog_script_native::{YsGraphContact, YsGraphView, YsGraphWireCurve};

use super::chip_lookup::ChipLookup;
use super::layout::{LayoutAccess, layout, node_from_key};
use super::{BG, BORDER, Camera, Drag, GRID, Graph, NODE, PIN_RIM, SHADOW, TEXT_DIM, TEXT_H};
use crate::board::{BoardView, ChipView, Node, Pin, Wire};
use crate::res::Strings;
use crate::vm::MAX_POWER;

/// Draws the graph `g` into `rect`.
pub(super) fn draw(d2: &dyn Canvas2D, g: &mut Graph, rect: Rect) {
    d2.fill(
        Vec2::new(rect.x, rect.y),
        Vec2::new(rect.right(), rect.bottom()),
        BG,
    );
    let Some(view) = g.view.as_ref() else { return };
    let width_of = |t: &str| d2.measure(t);
    // The automatic layout uses the width at the initial fit. A zoom
    // or viewport resize changes the camera, not node positions.
    let world_width = if g.fitted {
        g.layout.ys_WorldWidth()
    } else {
        g.camera = fit(view, &g.edits, rect, &width_of);
        g.fitted = true;
        rect.w
    };
    g.layout = layout(view, &g.edits, world_width, g.camera, &width_of);
    // Nothing drawn past the graph's box, however the view is moved.
    let c = ClippedCanvas::new(d2, rect, TEXT_H);
    let graph_view = YsGraphView::new(PIN_RIM, NODE, BORDER, SHADOW);
    graph_view.ys_Grid(
        &c,
        g.camera,
        Vec2::new(rect.x, rect.y),
        Vec2::new(rect.right(), rect.bottom()),
        GRID,
    );
    // Wires under the nodes (a wire behind a node doesn't cross its names).
    wires(&c, &graph_view, g, view);
    graph_view.ys_Nodes(&c, g.layout.ys_Nodes(), c.at(Vec2::new(0.0, 0.0)));
    pins(&c, &graph_view, g, view);
    new_wire(&c, &graph_view, g);
    if view.chips.is_empty() {
        let hint = Strings::screen_alu_empty();
        let at = c.at(Vec2::new(
            (rect.w - width_of(&hint)) / 2.0,
            (rect.h - TEXT_H) / 2.0,
        ));
        d2.text(&hint, at, 1.0, TEXT_DIM);
    }
}

/// First shown, the whole board in the box: zoomed out as far as needed.
fn fit(
    view: &BoardView,
    edits: &super::Edits,
    rect: Rect,
    width_of: &dyn Fn(&str) -> f32,
) -> Camera {
    let whole = layout(view, edits, rect.w, Camera::ys_Default(), width_of);
    Camera::ys_FitNodes(Vec2::new(rect.w, rect.h), whole.ys_Nodes())
}

/// Every wire but the one lifted off its pin: a glow under those carrying
/// a signal.
fn wires(c: &ClippedCanvas<'_>, graph_view: &YsGraphView, g: &Graph, view: &BoardView) {
    let levels: HashMap<&Pin, u8> = view.levels.iter().map(|(p, l)| (p, *l)).collect();
    let lifted = match &g.drag {
        Drag::FromSource { lifted, .. } => lifted.as_ref(),
        _ => None,
    };
    for Wire { from, to } in &view.wires {
        if lifted == Some(to) {
            continue;
        }
        let (Some(a), Some(b)) = (g.layout.pin(from, true), g.layout.pin(to, false)) else {
            continue;
        };
        let (a, b) = (c.at(a.ys_Position()), c.at(b.ys_Position()));
        let level = levels.get(from).copied().unwrap_or(0);
        let curve = YsGraphWireCurve::new(a, b);
        graph_view.ys_SignalWire(c, &curve, level, MAX_POWER);
    }
}

/// Every pin: hollow while nothing is wired to it.
fn pins(c: &ClippedCanvas<'_>, graph_view: &YsGraphView, g: &Graph, view: &BoardView) {
    let wired: HashSet<(Node, &str, bool)> = view
        .wires
        .iter()
        .flat_map(|w| {
            [
                (w.from.node, w.from.name.as_str(), true),
                (w.to.node, w.to.name.as_str(), false),
            ]
        })
        .collect();
    let chips = ChipLookup::for_pin_colors(view, g.layout.ys_Contacts());
    // Select the lookup once per paint rather than branching at every dot.
    if chips.indexed() {
        paint_pins(c, graph_view, g.layout.ys_Contacts(), &wired, |slot| {
            chips.get(slot)
        });
    } else {
        paint_pins(c, graph_view, g.layout.ys_Contacts(), &wired, |slot| {
            ChipLookup::scan(&view.chips, slot)
        });
    }
}

fn paint_pins<'a>(
    c: &ClippedCanvas<'_>,
    view: &YsGraphView,
    pins: &[YsGraphContact],
    wired: &HashSet<(Node, &str, bool)>,
    chip: impl Fn(u8) -> Option<&'a ChipView>,
) {
    view.ys_Contacts(
        c,
        pins,
        c.at(Vec2::new(0.0, 0.0)),
        |index| {
            let p = &pins[index as usize];
            wired.contains(&(node_from_key(p.ys_Key()), p.ys_Name(), p.ys_Source()))
        },
        |index| chip_pin_color(&pins[index as usize], &chip),
    );
}

/// The wire being drawn, from its pin to the pointer.
fn new_wire(c: &ClippedCanvas<'_>, graph_view: &YsGraphView, g: &Graph) {
    let (px, py) = g.pointer;
    match &g.drag {
        Drag::FromSource { from, .. } => {
            if let Some(a) = g.layout.pin(from, true) {
                let curve = YsGraphWireCurve::new(c.at(a.ys_Position()), c.at(Vec2::new(px, py)));
                graph_view.ys_PreviewWire(c, &curve);
            }
        }
        Drag::FromSink { to } => {
            if let Some(b) = g.layout.pin(to, false) {
                let curve = YsGraphWireCurve::new(c.at(Vec2::new(px, py)), c.at(b.ys_Position()));
                graph_view.ys_PreviewWire(c, &curve);
            }
        }
        _ => {}
    }
}

/// Read the live board's chip port mode; all visual policy belongs to GraphContact.
fn chip_pin_color<'a>(p: &YsGraphContact, chip: &impl Fn(u8) -> Option<&'a ChipView>) -> u32 {
    let Node::Chip(slot) = node_from_key(p.ys_Key()) else {
        unreachable!("only chip contacts request a port mode")
    };
    chip(slot)
        .and_then(|c| c.pins.iter().find(|(n, _)| *n == p.ys_Name()))
        .map_or(TEXT_DIM, |(_, m)| m.color())
}

#[cfg(test)]
#[path = "../../alu/tests/zoom_layout_tests.rs"]
mod zoom_layout_tests;

#[cfg(test)]
#[path = "../../alu/tests/wire_curve_tests.rs"]
mod wire_curve_tests;

#[cfg(test)]
#[path = "../../alu/tests/text_clip_tests.rs"]
mod text_clip_tests;

#[cfg(test)]
#[path = "../../alu/tests/pin_color_tests.rs"]
mod pin_color_tests;

#[cfg(test)]
#[path = "../../alu/tests/graph_view_tests.rs"]
mod graph_view_tests;
