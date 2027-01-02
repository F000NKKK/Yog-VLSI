//! The pointer on the graph: wiring pins, moving nodes and the view,
//! pulling buses open — each change asked of the server, and shown now.

use yog_api::ui::Pointer;

use super::layout::contact_pin;
use super::{Camera, Drag, Graph, OFF_GRAPH, graph_coordinates, graph_point};
use crate::board::{self, AluId, BoardView, Node, Request, Wire};
use yog_script_native::{YsGraphBusLayout, YsGraphContact, YsGraphView};

/// What the pointer did on the graph `g`; whether the graph took it.
pub(super) fn pointer(g: &mut Graph, ev: Pointer, size: (f32, f32)) -> bool {
    pointer_with(g, ev, size, board::send)
}

/// Keep event routing testable without a loaded game host.
fn pointer_with(g: &mut Graph, ev: Pointer, size: (f32, f32), send: impl FnOnce(&Request)) -> bool {
    if g.view.is_none() {
        return false;
    }
    match ev {
        Pointer::Down { x, y } => {
            g.pointer = (x, y);
            g.drag = pressed(g, g.view.as_ref().expect("board available"), x, y);
            true
        }
        Pointer::Drag { x, y } | Pointer::Move { x, y } => {
            g.pointer = (x, y);
            dragged(g, x, y);
            matches!(ev, Pointer::Drag { .. })
        }
        Pointer::Up { x, y } => {
            g.pointer = (x, y);
            // Some hosts coalesce the last move into the release event.
            if matches!(g.drag, Drag::Rows { .. }) {
                dragged(g, x, y);
            }
            let target = g.layout.hit(x, y);
            let drag = std::mem::replace(&mut g.drag, Drag::None);
            if matches!(drag, Drag::FromSource { .. } | Drag::FromSink { .. })
                && invalid_wire_drop(g, (x, y), size, target)
            {
                return true;
            }
            if let Some(request) = request(
                g,
                &g.view.as_ref().expect("board available").alu,
                drag,
                target,
            ) {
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
    target: Option<&YsGraphContact>,
) -> bool {
    YsGraphView::ys_RejectWireDrop(
        &g.layout.nodes,
        graph_point((w, h)),
        graph_point((x, y)),
        target.is_some(),
    )
}

/// What pressing at `(x, y)` starts: pulling a bus's bar, a wire from a
/// pin (or one lifted off it), moving a node by its title, else the view.
fn pressed(g: &Graph, view: &BoardView, x: f32, y: f32) -> Drag {
    let mut live = None;
    let hit = YsGraphView::ys_TopmostBusGrip(&g.layout.nodes, graph_point((x, y)), |key| {
        let Node::Bus(side) = super::layout::node_from_key(key) else {
            return false;
        };
        live = view
            .buses
            .iter()
            .find(|bus| bus.index == side && bus.channels > 0);
        live.is_some()
    });
    if let Some(bus) = live {
        let node = &g.layout.nodes[hit as usize];
        let geometry = YsGraphBusLayout::new(node.ys_LabelCount(), i32::from(bus.channels));
        return Drag::Rows {
            side: bus.index,
            start_rows: geometry.ys_Rows() as u16,
            grabbed_world_y: g.camera.ys_ToWorld(graph_point((x, y))).y,
            prior_rows: g.edits.rows.get(&bus.index).copied(),
        };
    }
    match g.layout.hit(x, y) {
        Some(p) if p.ys_Usable() && p.ys_Source() => Drag::FromSource {
            from: contact_pin(p),
            lifted: None,
        },
        Some(p) if p.ys_Usable() => match Wire::driver(
            &view.wires,
            super::layout::node_from_key(p.ys_Key()),
            p.ys_Name(),
        ) {
            Some(w) => Drag::FromSource {
                from: w.from.clone(),
                lifted: Some(contact_pin(p)),
            },
            None => Drag::FromSink { to: contact_pin(p) },
        },
        Some(_) => Drag::None,
        None => match g.layout.header(x, y) {
            Some(n) => Drag::Node {
                node: super::layout::node_from_key(n.ys_Key()),
                dx: x - n.ys_Geometry().ys_Origin().x,
                dy: y - n.ys_Geometry().ys_Origin().y,
            },
            // Empty space: the view moves.
            None => Drag::Pan {
                from: (x, y),
                pan: (g.camera.ys_Pan().x, g.camera.ys_Pan().y),
            },
        },
    }
}

/// The pointer moved to `(x, y)` while dragging.
fn dragged(g: &mut Graph, x: f32, y: f32) {
    match g.drag {
        Drag::Node { node, dx, dy } => {
            let world = graph_coordinates(g.camera.ys_ToWorld(graph_point((x - dx, y - dy))));
            g.edits.moved.insert(node, world);
        }
        Drag::Pan { from, pan } => {
            g.camera = Camera::new(g.camera.ys_Zoom(), graph_point(pan))
                .ys_Panned(graph_point(from), graph_point((x, y)));
        }
        Drag::Rows {
            side,
            start_rows,
            grabbed_world_y,
            prior_rows,
        } => {
            let Some(bus) = g.view.as_ref().and_then(|view| {
                view.buses
                    .iter()
                    .find(|b| b.index == side && b.channels > 0)
            }) else {
                g.edits.rows.remove(&side);
                return;
            };
            let geometry = YsGraphBusLayout::new(i32::from(start_rows), i32::from(bus.channels));
            let rows = geometry
                .ys_Resize(grabbed_world_y, g.camera.ys_ToWorld(graph_point((x, y))).y)
                as u16;
            if rows == start_rows {
                // Returning to the grabbed row cancels this gesture's preview,
                // but an unacknowledged earlier request still belongs to it.
                if let Some(prior) = prior_rows.filter(|prior| *prior != bus.rows) {
                    g.edits.rows.insert(side, prior);
                } else {
                    g.edits.rows.remove(&side);
                }
            } else if rows == bus.rows {
                g.edits.rows.remove(&side);
            } else {
                g.edits.rows.insert(side, rows);
            }
        }
        _ => {}
    }
}

/// What `drag` ended on `target` asks of the server.
fn request(g: &Graph, alu: &AluId, drag: Drag, target: Option<&YsGraphContact>) -> Option<Request> {
    match drag {
        Drag::FromSource { from, lifted } => match target {
            Some(t) if t.ys_Usable() && !t.ys_Source() => match lifted {
                Some(old_to)
                    if t.ys_Matches(super::layout::node_key(old_to.node), &old_to.name, false) =>
                {
                    None
                }
                Some(old_to) => Some(Request::Reconnect {
                    alu: alu.clone(),
                    from,
                    old_to,
                    to: contact_pin(t),
                }),
                None => Some(Request::Connect {
                    alu: alu.clone(),
                    from,
                    to: contact_pin(t),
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
                .filter(|t| t.ys_Source() && t.ys_Usable())
                .map(|t| Request::Connect {
                    alu: alu.clone(),
                    from: contact_pin(t),
                    to,
                })
        }
        Drag::Node { node, .. } => g.edits.moved.get(&node).map(|&(x, y)| Request::Move {
            alu: alu.clone(),
            node,
            x: x.round(),
            y: y.round(),
        }),
        Drag::Rows {
            side,
            start_rows,
            prior_rows,
            ..
        } => g
            .edits
            .rows
            .get(&side)
            .filter(|&&rows| rows != start_rows && Some(rows) != prior_rows)
            .map(|&rows| Request::BusRows {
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
#[path = "../../alu/tests/input_tests.rs"]
mod tests;
