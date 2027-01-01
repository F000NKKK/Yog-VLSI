//! Drawing the graph: the grid, the wires (glowing where they carry a
//! signal), the nodes and their pins, the wire being drawn.

use std::collections::{HashMap, HashSet};

use yog_api::gfx_draw2d::{Canvas2D, ClippedCanvas};
use yog_api::ui::{Rect, Vec2};
use yog_script_native::{YsGraphView, YsGraphWireCurve};

use super::chip_lookup::ChipLookup;
use super::layout::{NodeAt, PinAt, layout};
use super::{
    BG, BORDER, Camera, Drag, EDGE, GRID, GRIP, Graph, HEAD_BUS, HEAD_CHIP, HEAD_IN, HEAD_OUT,
    HEAD_SLEEPING, LABEL_INSET, NODE, PIN_IN, PIN_OUT, PIN_RIM, SHADOW, TEXT, TEXT_DIM, TEXT_H,
    WIRE_GLOW, WIRE_NEW, level_color, shade,
};
use crate::board::{BoardView, ChipView, Node, Pin, Wire};
use crate::res::Strings;

/// A wire's width, and its glow's.
const WIRE_W: f32 = 1.5;
const GLOW_W: f32 = 3.0;
/// Where a bus's pull bar runs across it: its middle third.
const GRIP_BAR: (f32, f32) = (1.0 / 3.0, 2.0 / 3.0);

/// A wire from source to sink, drawn as a stream of small squares.
fn trace(canvas: &dyn Canvas2D, from: Vec2, to: Vec2, color: u32, width: f32) {
    let curve = YsGraphWireCurve::new(from, to);
    curve.ys_VisitStroke(width, |min, max| canvas.fill(min, max, color));
}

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
        g.layout.world_width.unwrap_or(rect.w)
    } else {
        g.camera = fit(view, &g.edits, rect, &width_of);
        g.fitted = true;
        rect.w
    };
    g.layout = layout(view, &g.edits, world_width, g.camera, &width_of);
    // Nothing drawn past the graph's box, however the view is moved.
    let c = ClippedCanvas::new(d2, rect, TEXT_H);
    let graph_view = YsGraphView::new(PIN_RIM, NODE);
    grid(&c, g.camera);
    // Wires under the nodes (a wire behind a node doesn't cross its names).
    wires(&c, g, view);
    for n in &g.layout.nodes {
        node(&c, &graph_view, n);
    }
    pins(&c, &graph_view, g, view);
    new_wire(&c, g);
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
    let right = whole.nodes.iter().map(|n| n.x + n.w).fold(rect.w, f32::max) + 2.0 * EDGE;
    let bottom = whole.nodes.iter().map(|n| n.y + n.h).fold(rect.h, f32::max) + 2.0 * EDGE;
    Camera::ys_Fitted(Vec2::new(rect.w, rect.h), Vec2::new(right, bottom))
}

/// A grid under it all, moving with the view.
fn grid(c: &ClippedCanvas<'_>, cam: Camera) {
    cam.ys_VisitGrid(
        Vec2::new(c.bounds().x, c.bounds().y),
        Vec2::new(c.bounds().right(), c.bounds().bottom()),
        |at| c.fill(at, Vec2::new(at.x + 1.0, at.y + 1.0), GRID),
    );
}

/// Every wire but the one lifted off its pin: a glow under those carrying
/// a signal.
fn wires(c: &ClippedCanvas<'_>, g: &Graph, view: &BoardView) {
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
        let (a, b) = (c.at(Vec2::new(a.x, a.y)), c.at(Vec2::new(b.x, b.y)));
        let level = levels.get(from).copied().unwrap_or(0);
        if level > 0 {
            trace(c, a, b, WIRE_GLOW, GLOW_W);
        }
        trace(c, a, b, level_color(level), WIRE_W);
    }
}

/// A node: its shadow, frame, title bar and labels; a bus's pull bar.
fn node(c: &ClippedCanvas<'_>, view: &YsGraphView, n: &NodeAt) {
    let at = c.at(Vec2::new(n.x, n.y));
    let (x, y) = (at.x, at.y);
    let s = n.scale;
    let shadow = 2.0 * s;
    view.ys_Panel(
        c,
        Vec2::new(x + shadow, y + shadow),
        Vec2::new(x + n.w + shadow, y + n.h + shadow),
        SHADOW,
    );
    view.ys_Panel(c, at, Vec2::new(x + n.w, y + n.h), BORDER);
    c.fill(
        Vec2::new(x + 1.0, y + 1.0),
        Vec2::new(x + n.w - 1.0, y + n.h - 1.0),
        NODE,
    );
    let head = match n.node {
        Node::In => HEAD_IN,
        Node::Out => HEAD_OUT,
        Node::Bus(_) => HEAD_BUS,
        Node::Chip(_) if n.awake => HEAD_CHIP,
        Node::Chip(_) => HEAD_SLEEPING,
    };
    c.fill(
        Vec2::new(x + 1.0, y + 1.0),
        Vec2::new(x + n.w - 1.0, y + n.head - s),
        head,
    );
    c.fill(
        Vec2::new(x + 1.0, y + n.head - s),
        Vec2::new(x + n.w - 1.0, y + n.head),
        shade(head),
    );
    let color = if n.awake { TEXT } else { TEXT_DIM };
    c.text(
        &n.title,
        Vec2::new(x + LABEL_INSET * s, y + 2.0 * s),
        s,
        color,
    );
    for (text, tx, ty, color) in &n.labels {
        let at = c.at(Vec2::new(*tx, *ty));
        c.text(text, at, s, *color);
    }
    if matches!(n.node, Node::Bus(_)) {
        let gy = y + n.h - GRIP * s;
        c.fill(
            Vec2::new(x + n.w * GRIP_BAR.0, gy + s),
            Vec2::new(x + n.w * GRIP_BAR.1, gy + 2.0 * s),
            HEAD_BUS,
        );
    }
}

/// Every pin: hollow while nothing is wired to it.
fn pins(c: &ClippedCanvas<'_>, graph_view: &YsGraphView, g: &Graph, view: &BoardView) {
    let wired: HashSet<(&Pin, bool)> = view
        .wires
        .iter()
        .flat_map(|w| [(&w.from, true), (&w.to, false)])
        .collect();
    let chips = ChipLookup::for_pin_colors(view, &g.layout.pins);
    // Select the lookup once per paint rather than branching at every dot.
    if chips.indexed() {
        paint_pins(c, graph_view, &g.layout.pins, &wired, |slot| {
            chips.get(slot)
        });
    } else {
        paint_pins(c, graph_view, &g.layout.pins, &wired, |slot| {
            ChipLookup::scan(&view.chips, slot)
        });
    }
}

fn paint_pins<'a>(
    c: &ClippedCanvas<'_>,
    view: &YsGraphView,
    pins: &[PinAt],
    wired: &HashSet<(&Pin, bool)>,
    chip: impl Fn(u8) -> Option<&'a ChipView>,
) {
    for p in pins {
        let at = c.at(Vec2::new(p.x, p.y));
        let hollow = p.usable && !wired.contains(&(&p.pin, p.source));
        view.ys_Pin(c, at, pin_color(p, &chip), hollow);
    }
}

/// The wire being drawn, from its pin to the pointer.
fn new_wire(c: &ClippedCanvas<'_>, g: &Graph) {
    let (px, py) = g.pointer;
    match &g.drag {
        Drag::FromSource { from, .. } => {
            if let Some(a) = g.layout.pin(from, true) {
                trace(
                    c,
                    c.at(Vec2::new(a.x, a.y)),
                    c.at(Vec2::new(px, py)),
                    WIRE_NEW,
                    WIRE_W,
                );
            }
        }
        Drag::FromSink { to } => {
            if let Some(b) = g.layout.pin(to, false) {
                trace(
                    c,
                    c.at(Vec2::new(px, py)),
                    c.at(Vec2::new(b.x, b.y)),
                    WIRE_NEW,
                    WIRE_W,
                );
            }
        }
        _ => {}
    }
}

/// The pin's mode color.
fn pin_color<'a>(p: &PinAt, chip: &impl Fn(u8) -> Option<&'a ChipView>) -> u32 {
    if !p.usable {
        return TEXT_DIM;
    }
    match p.pin.node {
        Node::In => PIN_OUT,
        Node::Out => PIN_IN,
        Node::Chip(slot) => chip(slot)
            .and_then(|c| c.pins.iter().find(|(n, _)| *n == p.pin.name))
            .map_or(TEXT_DIM, |(_, m)| m.color()),
        // Left: driven onto the bus; right: read from it.
        Node::Bus(_) if p.source => PIN_OUT,
        Node::Bus(_) => PIN_IN,
    }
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
