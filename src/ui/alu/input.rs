//! The pointer on the graph: wiring pins, moving nodes and the view,
//! pulling buses open — each change asked of the server, and shown now.

use yog_api::ui::Pointer;

use super::layout::PinAt;
use super::{Camera, Drag, GRIP, Graph, HEAD, OFF_GRAPH, ROW};
use crate::board::{self, AluId, BoardView, Node, Request, Wire};

/// What the pointer did on the graph `g`; whether the graph took it.
pub(super) fn pointer(g: &mut Graph, ev: Pointer, size: (f32, f32)) -> bool {
    pointer_with(g, ev, size, board::send)
}

/// Keep event routing testable without a loaded game host.
fn pointer_with(g: &mut Graph, ev: Pointer, size: (f32, f32), send: impl FnOnce(&Request)) -> bool {
    let Some(view) = g.view.as_ref() else {
        return false;
    };
    match ev {
        Pointer::Down { x, y } => {
            g.pointer = (x, y);
            g.drag = pressed(g, view, x, y);
            true
        }
        Pointer::Drag { x, y } | Pointer::Move { x, y } => {
            g.pointer = (x, y);
            dragged(g, x, y);
            matches!(ev, Pointer::Drag { .. })
        }
        Pointer::Up { x, y } => {
            g.pointer = (x, y);
            let target = g.layout.hit(x, y).cloned();
            let drag = std::mem::replace(&mut g.drag, Drag::None);
            if matches!(drag, Drag::FromSource { .. } | Drag::FromSink { .. })
                && invalid_wire_drop(g, (x, y), size, target.as_ref())
            {
                return true;
            }
            if let Some(request) = request(g, &view.alu, drag, target) {
                show_now(g, &request);
                send(&request);
            }
            true
        }
        Pointer::Leave => {
            if matches!(g.drag, Drag::None) {
                g.pointer = OFF_GRAPH;
            }
            false
        }
    }
}

/// Dropping outside the canvas or on a node body is cancellation. Only
/// deliberate empty canvas space removes an existing wire.
fn invalid_wire_drop(
    g: &Graph,
    (x, y): (f32, f32),
    (w, h): (f32, f32),
    target: Option<&PinAt>,
) -> bool {
    if x < 0.0 || y < 0.0 || x >= w || y >= h {
        return true;
    }
    target.is_none()
        && g.layout
            .nodes
            .iter()
            .any(|n| x >= n.x && x <= n.x + n.w && y >= n.y && y <= n.y + n.h)
}

/// What pressing at `(x, y)` starts: pulling a bus's bar, a wire from a
/// pin (or one lifted off it), moving a node by its title, else the view.
fn pressed(g: &Graph, view: &BoardView, x: f32, y: f32) -> Drag {
    let grip = g.layout.nodes.iter().rev().find_map(|n| match n.node {
        Node::Bus(side)
            if x >= n.x
                && x <= n.x + n.w
                && y >= n.y + n.h - GRIP * n.scale - 1.0
                && y <= n.y + n.h + 1.0 =>
        {
            Some((side, n.y))
        }
        _ => None,
    });
    if let Some((side, top)) = grip {
        return Drag::Rows { side, top };
    }
    match g.layout.hit(x, y).cloned() {
        Some(p) if p.usable && p.source => Drag::FromSource {
            from: p.pin,
            lifted: None,
        },
        Some(p) if p.usable => match view.wires.iter().find(|w| w.to == p.pin) {
            Some(w) => Drag::FromSource {
                from: w.from.clone(),
                lifted: Some(p.pin),
            },
            None => Drag::FromSink { to: p.pin },
        },
        Some(_) => Drag::None,
        None => match g.layout.header(x, y) {
            Some(n) => Drag::Node {
                node: n.node,
                dx: x - n.x,
                dy: y - n.y,
            },
            // Empty space: the view moves.
            None => Drag::Pan {
                from: (x, y),
                pan: g.camera.pan,
            },
        },
    }
}

/// The pointer moved to `(x, y)` while dragging.
fn dragged(g: &mut Graph, x: f32, y: f32) {
    match g.drag {
        Drag::Node { node, dx, dy } => {
            let world = g.camera.to_world((x - dx, y - dy));
            g.edits.moved.insert(node, world);
        }
        Drag::Pan { from, pan } => {
            g.camera = Camera { pan, ..g.camera }.panned(from, (x, y));
        }
        Drag::Rows { side, top } => {
            let z = g.camera.zoom;
            let channels = g
                .view
                .as_ref()
                .and_then(|view| view.buses.iter().find(|b| b.index == side))
                .map_or(1, |b| b.channels);
            let rows = ((y - top - (HEAD + 2.0 + GRIP) * z) / (ROW * z))
                .round()
                .clamp(1.0, f32::from(channels)) as u16;
            g.edits.rows.insert(side, rows);
        }
        _ => {}
    }
}

/// What `drag` ended on `target` asks of the server.
fn request(g: &Graph, alu: &AluId, drag: Drag, target: Option<PinAt>) -> Option<Request> {
    match drag {
        Drag::FromSource { from, lifted } => match target {
            Some(t) if t.usable && !t.source => match lifted {
                Some(old_to) if old_to == t.pin => None,
                Some(old_to) => Some(Request::Reconnect {
                    alu: alu.clone(),
                    from,
                    old_to,
                    to: t.pin,
                }),
                None => Some(Request::Connect {
                    alu: alu.clone(),
                    from,
                    to: t.pin,
                }),
            },
            // A pin that cannot take the connection is a cancelled drop,
            // not a request to cut the existing wire.
            Some(_) => None,
            // The documented empty-space gesture deliberately removes it.
            None => lifted.map(|to| Request::Disconnect {
                alu: alu.clone(),
                to,
            }),
        },
        Drag::FromSink { to } => {
            target
                .filter(|t| t.source && t.usable)
                .map(|t| Request::Connect {
                    alu: alu.clone(),
                    from: t.pin,
                    to,
                })
        }
        Drag::Node { node, .. } => g.edits.moved.get(&node).map(|&(x, y)| Request::Move {
            alu: alu.clone(),
            node,
            x: x.round(),
            y: y.round(),
        }),
        Drag::Rows { side, .. } => g.edits.rows.get(&side).map(|&rows| Request::BusRows {
            alu: alu.clone(),
            side,
            rows,
        }),
        Drag::Pan { .. } | Drag::None => None,
    }
}

/// A wire change shown now; the server's view follows.
fn show_now(g: &mut Graph, request: &Request) {
    let Some(v) = g.view.as_mut() else {
        return;
    };
    match request {
        Request::Connect { from, to, .. } => {
            Wire {
                from: from.clone(),
                to: to.clone(),
            }
            .install(&mut v.wires, None);
        }
        Request::Reconnect {
            from, old_to, to, ..
        } => {
            Wire {
                from: from.clone(),
                to: to.clone(),
            }
            .install(&mut v.wires, Some(old_to));
        }
        Request::Disconnect { to, .. } => v.wires.retain(|w| &w.to != to),
        _ => {}
    }
}

#[cfg(test)]
#[path = "../../Alu/Tests/input_tests.rs"]
mod tests;
