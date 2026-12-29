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
    let expected = AluViewState::from(&snapshot);
    let chips = snapshot.chips.as_ptr();
    let wires = snapshot.wires.as_ptr();
    let mut graph = Graph::new(None);
    let session = graph.open();
    let mut vm = AluVm::default();
    vm.apply(
        &mut graph,
        BoardFrame {
            session,
            view: snapshot,
        },
    );
    let accepted = graph.view.as_ref().unwrap();
    assert_eq!(accepted.chips.as_ptr(), chips);
    assert_eq!(accepted.wires.as_ptr(), wires);
    assert_eq!(vm.view.as_ref(), Some(&expected));
    assert_eq!(expected.working, 1);
    assert!(vm.has_wires());
    assert_eq!(
        vm.title(),
        Strings::screen_alu_title(expected.tier.name(), 1, expected.tier.max_chips())
    );
    assert_eq!(
        vm.slots_text(),
        Strings::screen_alu_slots(expected.tier.max_chips())
    );
    // Optimistic graph edits must not rewrite authoritative bindings before
    // the next accepted frame (same behavior as the separate full snapshot).
    graph.view.as_mut().unwrap().wires.clear();
    assert!(vm.has_wires());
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
                black_box(AluViewState::from(black_box(&board)));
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
