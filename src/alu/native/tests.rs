use super::draw::draw;
use super::layout::{LayoutAccess, layout, node_from_key};
use super::*;
use crate::board::Wire;
use crate::board::{ChipView, SideView};
use crate::content::Tier;
use crate::vm::PortMode;
use yog_api::gfx_draw2d::Canvas2D;

pub(super) fn view() -> BoardView {
    BoardView {
        alu: board::AluId {
            dimension: String::new(),
            x: 0,
            y: 0,
            z: 0,
        },
        tier: Tier::ALL[0],
        chips: vec![ChipView {
            slot: 0,
            name: "Adder".into(),
            tier: Tier::ALL[0],
            pins: vec![
                ("A".into(), PortMode::Input),
                ("B".into(), PortMode::Input),
                ("S".into(), PortMode::Output),
            ],
            active: true,
        }],
        sides: board::SIDES
            .iter()
            .map(|s| SideView {
                side: s.to_string(),
                name: None,
                output: *s == "E",
            })
            .collect(),
        buses: vec![board::BusView {
            index: 2,
            side: "E".into(),
            channels: 32,
            rows: 3,
        }],
        wires: Vec::new(),
        layout: Vec::new(),
        levels: Vec::new(),
    }
}

#[test]
fn pins_sit_on_their_edges() {
    let l = layout(
        &view(),
        &Edits::default(),
        360.0,
        Camera::ys_Default(),
        &|t| t.len() as f32 * 6.0,
    );
    let chip = l
        .ys_Nodes()
        .iter()
        .find(|n| node_from_key(n.ys_Key()) == Node::Chip(0))
        .unwrap();
    let a = l.pin(&Pin::new(Node::Chip(0), "A"), false).unwrap();
    let s = l.pin(&Pin::new(Node::Chip(0), "S"), true).unwrap();
    assert_eq!(a.ys_Position().x, chip.ys_Geometry().ys_Origin().x);
    assert_eq!(s.ys_Position().x, chip.ys_Geometry().ys_Origin().x + CHIP_W);
    assert!(
        l.pin(&Pin::new(Node::Chip(0), "A"), true).is_none(),
        "an input is no source"
    );
    // In:E is an output side now: drawn, not usable.
    assert!(!l.pin(&Pin::new(Node::In, "E"), true).unwrap().ys_Usable());
    assert!(l.pin(&Pin::new(Node::Out, "E"), false).unwrap().ys_Usable());
    // Nothing overlaps the panels.
    let (inp, outp) = (
        l.ys_Nodes()
            .iter()
            .find(|n| node_from_key(n.ys_Key()) == Node::In)
            .unwrap(),
        l.ys_Nodes()
            .iter()
            .find(|n| node_from_key(n.ys_Key()) == Node::Out)
            .unwrap(),
    );
    assert!(
        chip.ys_Geometry().ys_Origin().x
            >= inp.ys_Geometry().ys_Origin().x + inp.ys_Geometry().ys_Size().x
            && chip.ys_Geometry().ys_Origin().x + CHIP_W <= outp.ys_Geometry().ys_Origin().x
    );
}

#[test]
fn slots_fit_the_screen() {
    let def = yog_kit::inventory_of::<super::View>().unwrap();
    assert_eq!(def.slot_count, board::CHIP_SLOTS as usize);
    assert!(def.include_player_inventory);
    let (px, py) = def.player_inv_offset;
    assert!(px + 9.0 * 18.0 <= WIDTH && py + 76.0 <= HEIGHT, "{px},{py}");
    assert!(
        def.layout
            .iter()
            .all(|a| a.x + 16.0 <= px && a.y + 16.0 <= HEIGHT),
        "{:?}",
        def.layout
    );
    assert_eq!(def.layout[0].accepts.len(), 6);
}

#[test]
fn the_wheel_zooms_about_the_pointer_and_chips_follow_the_view() {
    let cam = Camera::ys_Default().ys_Zoomed(2.0, graph_point((100.0, 50.0)));
    assert_eq!(
        graph_coordinates(cam.ys_ToLocal(cam.ys_ToWorld(graph_point((100.0, 50.0))))),
        (100.0, 50.0),
        "the point under the pointer stays"
    );
    assert_eq!(cam.ys_Zoom(), 2.0);
    assert_eq!(
        Camera::ys_Default()
            .ys_Zoomed(100.0, graph_point((0.0, 0.0)))
            .ys_Zoom(),
        Camera::k_MaximumZoom
    );
    let moved = Camera::new(1.0, graph_point((-500.0, 0.0)));
    let l = layout(&view(), &Edits::default(), 360.0, moved, &|t| {
        t.len() as f32 * 6.0
    });
    let chip = l
        .ys_Nodes()
        .iter()
        .find(|n| node_from_key(n.ys_Key()) == Node::Chip(0))
        .unwrap();
    assert!(
        chip.ys_Geometry().ys_Origin().x < 0.0,
        "panned out of the box, not held in it"
    );
    let side = l
        .ys_Nodes()
        .iter()
        .find(|n| node_from_key(n.ys_Key()) == Node::In)
        .unwrap();
    assert_eq!(
        side.ys_Geometry().ys_Origin().x,
        -498.0,
        "the panels move with the view"
    );
    // A panel is as wide as its longest name.
    let mut named = view();
    named.sides[0].name = Some("A very long port name, longer than the title".into());
    let l = layout(
        &named,
        &Edits::default(),
        360.0,
        Camera::ys_Default(),
        &|t| t.len() as f32 * 6.0,
    );
    let inp = l
        .ys_Nodes()
        .iter()
        .find(|n| node_from_key(n.ys_Key()) == Node::In)
        .unwrap();
    assert_eq!(
        inp.ys_Geometry().ys_Size().x,
        "N A very long port name, longer than the title".len() as f32 * 6.0 + 8.0
    );
}

#[test]
fn a_bus_shows_its_rows_each_a_pin_to_drive_and_one_to_read() {
    let l = layout(
        &view(),
        &Edits::default(),
        360.0,
        Camera::ys_Default(),
        &|t| t.len() as f32 * 6.0,
    );
    let bus = l
        .ys_Nodes()
        .iter()
        .find(|n| node_from_key(n.ys_Key()) == Node::Bus(2))
        .unwrap();
    assert_eq!(bus.ys_LabelCount(), 3);
    let drive = l.pin(&Pin::new(Node::Bus(2), "3"), false).unwrap();
    let read = l.pin(&Pin::new(Node::Bus(2), "3"), true).unwrap();
    assert_eq!(
        (drive.ys_Position().x, read.ys_Position().x),
        (
            bus.ys_Geometry().ys_Origin().x,
            bus.ys_Geometry().ys_Origin().x + BUS_W
        )
    );
    // Pulled open: more rows.
    let l = layout(
        &view(),
        &Edits {
            moved: HashMap::new(),
            rows: HashMap::from([(2, 10)]),
        },
        360.0,
        Camera::ys_Default(),
        &|t| t.len() as f32 * 6.0,
    );
    assert!(l.pin(&Pin::new(Node::Bus(2), "10"), true).is_some());
}

#[test]
fn zooming_leaves_every_node_where_it_is_in_the_world() {
    let at = |zoom| {
        let l = layout(
            &view(),
            &Edits::default(),
            360.0,
            Camera::new(zoom, graph_point((0.0, 0.0))),
            &|t| t.len() as f32 * 6.0,
        );
        l.ys_Nodes()
            .iter()
            .map(|n| {
                (
                    node_from_key(n.ys_Key()),
                    n.ys_Geometry().ys_Origin().x / zoom,
                    n.ys_Geometry().ys_Origin().y / zoom,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(at(1.0), at(2.0));
    assert_eq!(at(1.0), at(0.5));
}

#[test]
fn hits_the_nearest_pin() {
    let l = layout(
        &view(),
        &Edits::default(),
        360.0,
        Camera::ys_Default(),
        &|t| t.len() as f32 * 6.0,
    );
    let s = l.pin(&Pin::new(Node::Chip(0), "S"), true).unwrap();
    let at = s.ys_Position();
    assert!(std::ptr::eq(l.hit(at.x + 3.0, at.y - 2.0).unwrap(), s));
    assert!(l.hit(180.0, 139.0).is_none());
}

/// A recording of what's drawn: one JSON line a rect or a text. Texts
/// come in untranslated (no game in tests): they're translated here
/// from a `.yres` (`LANG`), measured as the game's font would be.
struct Recorder(std::cell::RefCell<Vec<String>>, HashMap<String, String>);

/// What follows a translation key's namespace.
const KEY_SEP: char = '.';

impl Recorder {
    fn new() -> Self {
        let bytes = std::env::var("LANG_YRES")
            .ok()
            .and_then(|path| std::fs::read(path).ok())
            .unwrap_or_default();
        Self::with_resources(&bytes)
    }

    fn with_resources(bytes: &[u8]) -> Self {
        let mut lang = HashMap::new();
        let value = yog_api::yog_data::read_bytes::<yog_api::yog_data::Value>(bytes)
            .ok()
            .or_else(|| {
                yog_api::yog_data::text::parse(std::str::from_utf8(bytes).ok()?)
                    .ok()
                    .map(|doc| doc.value)
            });
        if let Some(value) = value
            && let Some(map) = value.as_map()
        {
            for (k, v) in map.iter() {
                let k = k.to_string();
                let v = v.as_str().map(str::to_string).or_else(|| {
                    v.get(yog_api::yog_ids::word::VALUE)
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                });
                if let Some(v) = v {
                    lang.insert(k, v);
                }
            }
        }
        Recorder(Default::default(), lang)
    }
    fn shown(&self, text: &str) -> String {
        // A key's name after the mod's namespace (`<mod>.status.idle`).
        let name = text.split_once(KEY_SEP).map_or(text, |(_, name)| name);
        self.1
            .get(name)
            .cloned()
            .unwrap_or_else(|| text.to_string())
    }
}

#[test]
fn recorder_loads_current_binary_translation_resources() {
    let recorder =
        Recorder::with_resources(include_bytes!("../../../resources/Strings.ru_ru.yres"));
    assert_eq!(recorder.shown("yog-vlsi.screen.alu.inputs"), "Входы");
    assert_eq!(recorder.shown("yog-vlsi.screen.alu.outputs"), "Выходы");
}

impl Canvas2D for Recorder {
    fn fill(&self, min: Vec2, max: Vec2, color: u32) {
        let (x0, y0, x1, y1) = (min.x, min.y, max.x, max.y);
        self.0
            .borrow_mut()
            .push(format!("{{\"r\":[{x0},{y0},{x1},{y1},{color}]}}"));
    }
    fn text(&self, text: &str, at: Vec2, scale: f32, color: u32) {
        let (x, y) = (at.x, at.y);
        self.0.borrow_mut().push(format!(
            "{{\"t\":[{:?},{x},{y},{scale},{color}]}}",
            self.shown(text)
        ));
    }
    fn measure(&self, text: &str) -> f32 {
        self.shown(text).chars().count() as f32 * 6.0
    }
}

/// The board of a ready-made design's ALU, as the screen gets it.
fn design_board(name: &str) -> BoardView {
    let d = crate::designs::named(name).unwrap();
    let c = d.circuit(d.tier());
    let alu = &c.alus[0];
    let pin = |p: &crate::vm::NestedPin| match p {
        crate::vm::NestedPin::In(i) => Pin::new(Node::In, board::SIDES[*i as usize]),
        crate::vm::NestedPin::Out(i) => Pin::new(Node::Out, board::SIDES[*i as usize]),
        crate::vm::NestedPin::Chip { slot, label } => Pin::new(Node::Chip(*slot), label.as_str()),
        crate::vm::NestedPin::Bus { side, channel } => {
            Pin::new(Node::Bus(*side), (channel + 1).to_string())
        }
    };
    let outs: Vec<&str> = alu
        .wires
        .iter()
        .filter_map(|(_, t)| match t {
            crate::vm::NestedPin::Out(i) => Some(board::SIDES[*i as usize]),
            _ => None,
        })
        .collect();
    BoardView {
        alu: board::AluId { dimension: String::new(), x: 0, y: 0, z: 0 },
        tier: alu.tier,
        chips: alu
            .chips
            .iter()
            .map(|(slot, m)| ChipView { slot: *slot, name: m.name.clone(), tier: m.tier, pins: m.ports.iter().map(|p| (p.label.clone(), p.dir)).collect(), active: true })
            .collect(),
        sides: board::SIDES
            .iter()
            .filter(|s| alu.wires.iter().any(|(f, t)| [f, t].iter().any(|p| matches!(p, crate::vm::NestedPin::In(i) | crate::vm::NestedPin::Out(i) if board::SIDES[*i as usize] == **s))))
            .map(|s| SideView { side: s.to_string(), name: None, output: outs.contains(s) })
            .collect(),
        buses: Vec::new(),
        wires: alu.wires.iter().map(|(f, t)| Wire { from: pin(f), to: pin(t) }).collect(),
        layout: Vec::new(),
        levels: alu.wires.iter().enumerate().filter(|(k, _)| k % 3 == 0).map(|(_, (f, _))| (pin(f), 15)).collect(),
    }
}

/// Draws a few boards into `OUT` (a directory), a JSON-lines file each,
/// for `tools/render_board.py` to make pictures of.
#[test]
#[ignore]
fn render_boards() {
    let Ok(dir) = std::env::var("OUT") else {
        return;
    };
    let boards = [
        ("simple", view()),
        ("full_adder", design_board("Full adder")),
        ("decoder", design_board("Decoder 2:4")),
    ];
    for (name, v) in boards {
        let mut g = Graph::new(Some(v));
        let rec = Recorder::new();
        let size = |k: &str, d: f32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        draw(
            &rec,
            &mut g,
            Rect {
                x: 0.0,
                y: 0.0,
                w: size("BOARD_W", 460.0),
                h: size("BOARD_H", 170.0),
            },
        );
        std::fs::write(format!("{dir}/{name}.jsonl"), rec.0.borrow().join("\n")).unwrap();
    }
}

#[test]
fn screen_reopen_rejects_delayed_frames_and_clears_all_old_board_edits() {
    let a = view();
    let mut b = a.clone();
    b.alu.x += 1;
    b.chips[0].name = "Other board".into();
    let mut graph = Graph::new(None);
    let first = graph.open();
    let delayed = BoardFrame {
        session: first,
        view: a.clone(),
    };
    let framed = |frame: &BoardFrame| {
        yog_api::yog_data::read_bytes::<BoardFrame>(&yog_api::yog_data::to_bytes(frame)).unwrap()
    };
    assert!(graph.apply(framed(&delayed)).is_some());
    assert_eq!(graph.view.as_ref(), Some(&a));
    graph.edits.moved.insert(Node::In, (12.0, 5.0));
    graph.edits.rows.insert(2, 8);
    graph.drag = Drag::Pan {
        from: (0.0, 0.0),
        pan: (0.0, 0.0),
    };
    graph.fitted = true;
    assert_eq!(graph.close(), Some(first));
    assert!(graph.apply(framed(&delayed)).is_none());
    assert!(graph.view.is_none());
    let second = graph.open();
    assert_ne!(second, first);
    assert!(graph.apply(framed(&delayed)).is_none());
    assert!(graph.view.is_none());
    assert!(graph.edits.moved.is_empty() && graph.edits.rows.is_empty());
    assert!(matches!(graph.drag, Drag::None));
    assert!(!graph.fitted);
    assert_eq!(
        graph.apply(framed(&BoardFrame {
            session: second,
            view: b.clone()
        })),
        Some((b.tier, 1, false))
    );
    assert_eq!(graph.view.as_ref(), Some(&b));
    assert!(
        graph
            .apply(framed(&BoardFrame {
                session: second,
                view: a
            }))
            .is_none()
    );
    assert_eq!(graph.view.as_ref(), Some(&b));
}

#[test]
fn actual_alu_native_lifecycle_and_clear_never_reuse_previous_target() {
    let mut a = view();
    a.wires.push(Wire {
        from: Pin::new(Node::In, "A"),
        to: Pin::new(Node::Chip(0), "A"),
    });
    let mut b = a.clone();
    b.alu.z += 1;
    script_alu_begin();
    let first = GRAPH.lock().session.ys_Current().unwrap();
    assert_eq!(
        GRAPH.lock().apply(BoardFrame {
            session: first,
            view: a.clone()
        }),
        Some((a.tier, 1, true))
    );
    assert!(script_alu_clear());
    assert!(GRAPH.lock().view.as_ref().unwrap().wires.is_empty());
    assert!(script_alu_end());
    assert!(GRAPH.lock().view.is_none());
    assert!(!script_alu_clear());
    script_alu_begin();
    let second = GRAPH.lock().session.ys_Current().unwrap();
    assert_ne!(first, second);
    assert!(
        GRAPH
            .lock()
            .apply(BoardFrame {
                session: first,
                view: a
            })
            .is_none()
    );
    assert!(!script_alu_clear());
    assert_eq!(
        GRAPH.lock().apply(BoardFrame {
            session: second,
            view: b.clone()
        }),
        Some((b.tier, 1, true))
    );
    let request = GRAPH.lock().clear_request().unwrap();
    assert!(matches!(request, Request::Clear { alu } if alu == b.alu));
    assert!(script_alu_end());
}

#[test]
fn screen_generation_wrap_accepts_zero_and_rejects_the_previous_frame() {
    let mut graph = Graph::new(None);
    let snapshot = view();
    graph.session.ys_Watch(u64::MAX);
    assert!(
        graph
            .apply(BoardFrame {
                session: u64::MAX,
                view: snapshot.clone()
            })
            .is_some()
    );
    assert!(graph.view.is_some());
    assert_eq!(graph.close(), Some(u64::MAX));
    assert_eq!(graph.close(), None);
    assert_eq!(graph.open(), 0);
    assert!(
        graph
            .apply(BoardFrame {
                session: u64::MAX,
                view: snapshot.clone()
            })
            .is_none()
    );
    assert!(graph.view.is_none());
    assert!(
        graph
            .apply(BoardFrame {
                session: 0,
                view: snapshot.clone()
            })
            .is_some()
    );
    assert_eq!(graph.view.as_ref(), Some(&snapshot));
    assert_eq!(graph.close(), Some(0));
    assert_eq!(graph.open(), 1);
}

#[test]
fn camera_grid_and_fit_match_previous_canvas_coordinates() {
    // Includes both sides of the detail threshold, nonzero origins and
    // negative pans. Exact order matters to recorded draw commands.
    let mut cases = 0;
    for zoom in [0.4f32, 0.59999996, 0.6, 0.6000001, 0.75, 1.0, 1.2345, 3.0] {
        for pan in [-40.0f32, -19.875, -0.0, 0.0, 0.125, 19.875, 40.0, 1024.5] {
            for origin in [-9.75f32, 0.0, 0.25, 45.0] {
                let origin = Vec2::new(origin, -origin);
                let end = origin + Vec2::new(83.5, 69.25);
                let camera = Camera::new(zoom, Vec2::new(pan, -pan));
                let step = zoom * 10.0;
                let mut expected = Vec::new();
                if step >= 6.0 {
                    let mut x = origin.x + pan.rem_euclid(step);
                    while x < end.x {
                        let mut y = origin.y + (-pan).rem_euclid(step);
                        while y < end.y {
                            expected.push((x.to_bits(), y.to_bits()));
                            y += step;
                        }
                        x += step;
                    }
                }
                let mut actual = Vec::new();
                camera.ys_VisitGrid(origin, end, |p| {
                    actual.push((p.x.to_bits(), p.y.to_bits()));
                });
                assert_eq!(actual, expected);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 256);
    for width in [0.0f32, 10.0, 100.0, 1000.0] {
        for height in [0.0f32, 10.0, 100.0, 1000.0] {
            let viewport = Vec2::new(width, height);
            for right in [0.0f32, 30.0, 500.0, 2000.0] {
                for bottom in [0.0f32, 30.0, 500.0, 2000.0] {
                    let expected = (width / right).min(height / bottom).clamp(0.4, 1.0);
                    let actual = Camera::ys_Fitted(viewport, Vec2::new(right, bottom));
                    assert!(
                        actual.ys_Zoom().to_bits() == expected.to_bits()
                            || actual.ys_Zoom().is_nan() && expected.is_nan()
                    );
                    assert_eq!(actual.ys_Pan(), Vec2::ZERO);
                }
            }
        }
    }
}
