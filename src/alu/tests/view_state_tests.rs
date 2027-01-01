use super::tests::view;
use super::*;
use crate::board::{ChipView, Wire};
use crate::content::Tier;
use crate::vm::PortMode;

#[test]
fn accepted_board_snapshot_moves_graph_storage_and_projects_binding_state() {
    let mut snapshot = view();
    snapshot.chips.push(ChipView {
        slot: 1,
        name: "Sleeping".into(),
        tier: Tier::ALL[0],
        pins: vec![("A".into(), PortMode::Input)],
        active: false,
    });
    snapshot.wires.push(Wire {
        from: Pin::new(Node::Chip(0), "S"),
        to: Pin::new(Node::Chip(1), "A"),
    });
    let tier = snapshot.tier;
    let chips = snapshot.chips.as_ptr();
    let wires = snapshot.wires.as_ptr();
    let mut graph = Graph::new(None);
    let session = graph.open();
    let summary = graph
        .apply(BoardFrame {
            session,
            view: snapshot,
        })
        .unwrap();
    let accepted = graph.view.as_ref().unwrap();
    assert_eq!(accepted.chips.as_ptr(), chips);
    assert_eq!(accepted.wires.as_ptr(), wires);
    assert_eq!(summary, (tier, 1, true));
    graph.view.as_mut().unwrap().wires.clear();
    assert!(summary.2);
}

#[test]
#[ignore = "local timing, not a CI assertion"]
fn compact_binding_snapshot_cost() {
    use std::{hint::black_box, time::Instant};

    for count in [0usize, 16, 256] {
        let mut board = view();
        board.tier = Tier::ALL[5];
        board.alu.dimension = "minecraft:overworld".into();
        board.wires = (0..count)
            .map(|i| Wire {
                from: Pin::new(Node::Chip(0), "S"),
                to: Pin::new(Node::Bus(2), (i + 1).to_string()),
            })
            .collect();
        board.levels = board.wires.iter().map(|w| (w.to.clone(), 1)).collect();
        let rounds = 4096;
        let mut previous = Vec::new();
        let mut compact = Vec::new();
        for _ in 0..7 {
            let start = Instant::now();
            for _ in 0..rounds {
                black_box(black_box(&board).clone());
            }
            previous.push(start.elapsed().as_nanos());
            let start = Instant::now();
            for _ in 0..rounds {
                let b = black_box(&board);
                black_box((
                    b.tier,
                    b.chips.iter().filter(|chip| chip.active).count(),
                    !b.wires.is_empty(),
                ));
            }
            compact.push(start.elapsed().as_nanos());
        }
        previous.sort_unstable();
        compact.sort_unstable();
        eprintln!(
            "wires {count} old {:.2} ns summary {:.2} ns",
            previous[3] as f64 / rounds as f64,
            compact[3] as f64 / rounds as f64,
        );
    }
}

#[test]
fn generated_alu_view_preserves_graph_and_inventory_contract() {
    use yog_api::ui::{Widget, inventory_ids, widget};
    use yog_kit::View as _;
    fn visit<'a>(item: &'a Widget, out: &mut Vec<&'a Widget>) {
        out.push(item);
        for child in &item.children {
            visit(child, out);
        }
    }
    let (_, root, _) = View::build();
    let mut widgets = Vec::new();
    visit(&root, &mut widgets);
    let mut slots: Vec<_> = widgets
        .iter()
        .filter_map(|w| w.id.as_deref().and_then(inventory_ids::read_slot))
        .collect();
    slots.sort_by_key(|s| s.0);
    assert_eq!(slots.len(), 8);
    let expected = ["wood", "stone", "iron", "gold", "diamond", "netherite"]
        .map(|tier| format!("yog-vlsi:chip_{tier}"));
    for (index, (slot, accepts)) in slots.into_iter().enumerate() {
        assert_eq!(slot, index);
        assert_eq!(accepts, expected);
    }
    let player = widgets
        .iter()
        .find(|w| w.id.as_deref() == Some(inventory_ids::PLAYER_INVENTORY))
        .unwrap();
    assert_eq!(
        player
            .children
            .iter()
            .map(|row| row.children.len())
            .collect::<Vec<_>>(),
        vec![9; 4]
    );
    assert_eq!(
        widgets
            .iter()
            .filter(|w| w.id.as_deref() == Some("graph")
                && std::mem::discriminant(&w.kind)
                    == std::mem::discriminant(&widget::surface(SURFACE_ID).kind))
            .count(),
        1
    );
}

#[test]
fn alu_service_wire_fixture() {
    use yog_api::Message;
    let snapshot = AluSnapshot {
        tier: "Алмаз".into(),
        working: 1,
        maximum: 4,
        has_wires: true,
        title_format: "АЛУ {tier}: {chips}/{max}".into(),
        slots_format: "Слоты 1–{max}".into(),
    };
    let flat = snapshot.to_bytes();
    let framed = (ApplyRequest { snapshot }).to_bytes();
    let expected = include_str!("../../../tools/script-parity/alu-codebehind/wire.hex");
    let actual = [&flat, &framed]
        .iter()
        .map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(actual, expected.trim_end());
}
