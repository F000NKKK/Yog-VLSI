use super::{Layout, LayoutAccess, Vec2, YsGraphContact, node_key};
use crate::board::{Node, Pin};
use std::{hint::black_box, time::Instant};

fn add(contacts: &mut Vec<YsGraphContact>, node: Node, name: &str, source: bool, rank: f32) {
    contacts.push(YsGraphContact::new(
        node_key(node),
        name.to_string(),
        Vec2::new(rank, 0.0),
        1.0,
        source,
        true,
    ));
}

#[test]
fn indexed_pins_match_linear_order_including_duplicate_nodes() {
    let mut contacts = Vec::new();
    let mut keys = vec![Node::In, Node::Out];
    keys.extend((0..=u8::MAX).map(Node::Chip));
    keys.extend((0..=u8::MAX).map(Node::Bus));
    for (rank, node) in keys.iter().copied().enumerate() {
        add(&mut contacts, node, "one", true, rank as f32);
        add(&mut contacts, node, "one", false, rank as f32 + 0.5);
    }
    add(&mut contacts, Node::Chip(0), "later", true, 9999.0);
    add(&mut contacts, Node::In, "one", true, 10000.0);
    let mut layout = Layout::new(0.0, Vec::new(), contacts);
    layout.ys_Prepare(u64::MAX);
    for node in keys {
        for name in ["one", "later", "missing"] {
            for source in [false, true] {
                let pin = Pin::new(node, name);
                let expected = layout
                    .ys_Contacts()
                    .iter()
                    .find(|p| {
                        p.ys_Key() == node_key(pin.node)
                            && p.ys_Name() == pin.name
                            && p.ys_Source() == source
                    })
                    .map(|p| p.ys_Position().x);
                assert_eq!(
                    layout.pin(&pin, source).map(|p| p.ys_Position().x),
                    expected
                );
            }
        }
    }
    let mut empty = Layout::new(0.0, Vec::new(), Vec::new());
    empty.ys_Prepare(u64::MAX);
    assert!(
        empty
            .pin(&Pin::new(Node::Bus(255), "none"), false)
            .is_none()
    );
}

#[test]
#[ignore = "local timing, not a CI assertion"]
fn pin_lookup_cost() {
    for size in [4usize, 16, 64, 256] {
        let mut contacts = Vec::new();
        for slot in 0..size {
            for (i, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
                add(
                    &mut contacts,
                    Node::Chip(slot as u8),
                    name,
                    true,
                    (slot * 4 + i) as f32,
                );
            }
        }
        let mut layout = Layout::new(0.0, Vec::new(), contacts);
        layout.ys_Prepare(u64::MAX);
        let queries: Vec<_> = (0..4096)
            .map(|i| Pin::new(Node::Chip((i % size) as u8), ["A", "B", "C", "D"][i % 4]))
            .collect();
        let mut timings = [Vec::new(), Vec::new()];
        for iteration in 0..7 {
            for mode in [iteration % 2, 1 - iteration % 2] {
                let start = Instant::now();
                let mut checksum = 0.0;
                for query in &queries {
                    let result = if mode == 0 {
                        black_box(&layout).ys_Contacts().iter().find(|p| {
                            p.ys_Key() == node_key(black_box(query).node)
                                && p.ys_Name() == query.name
                                && p.ys_Source()
                        })
                    } else {
                        black_box(&layout).pin(black_box(query), true)
                    };
                    checksum += black_box(result.unwrap().ys_Position().x);
                }
                black_box(checksum);
                timings[mode].push(start.elapsed().as_nanos() as f64 / queries.len() as f64);
            }
        }
        for data in &mut timings {
            data.sort_by(f64::total_cmp);
        }
        println!(
            "{size} chips: {:.2} -> {:.2} ns/lookup",
            timings[0][3], timings[1][3]
        );
    }
}

#[test]
fn tiny_or_sparse_layouts_skip_the_dense_allocation() {
    let mut contacts = Vec::new();
    add(&mut contacts, Node::In, "A", true, 1.0);
    let mut layout = Layout::new(0.0, Vec::new(), contacts);
    layout.ys_Prepare(1);
    assert!(!layout.ys_Indexed());
    assert!(layout.pin(&Pin::new(Node::In, "A"), true).is_some());
    let mut contacts = Vec::new();
    add(&mut contacts, Node::In, "A", true, 1.0);
    for slot in 0..=u8::MAX {
        add(&mut contacts, Node::Chip(slot), "A", true, f32::from(slot));
    }
    let mut layout = Layout::new(0.0, Vec::new(), contacts);
    layout.ys_Prepare(256);
    assert!(layout.ys_Indexed());
    assert_eq!(
        layout
            .pin(&Pin::new(Node::Chip(255), "A"), true)
            .unwrap()
            .ys_Position()
            .x,
        255.0
    );
}

#[test]
fn protocol_node_keys_round_trip_all_panels_chips_and_buses() {
    use super::{node_from_key, node_key};
    for node in [Node::In, Node::Out]
        .into_iter()
        .chain((0..=u8::MAX).flat_map(|slot| [Node::Chip(slot), Node::Bus(slot)]))
    {
        assert_eq!(node_from_key(node_key(node)), node);
    }
}

#[test]
fn shared_index_policy_preserves_saturating_host_threshold_and_exact_lookup() {
    use yog_script_native::{YsGraphPinRange, YsGraphPinRanges};
    let words = 2 * (2 + 2 * 256);
    for contacts in (0..=2048).chain([i32::MAX - 1, i32::MAX]) {
        let c = contacts as u64;
        let threshold = (c + words) / c.max(1);
        for wires in [
            0,
            1,
            threshold.saturating_sub(1),
            threshold,
            threshold + 1,
            u64::MAX,
        ] {
            assert_eq!(
                YsGraphPinRanges::ys_ShouldIndex(contacts, wires),
                wires.saturating_mul(c) > c.saturating_add(words),
                "contacts={contacts}, wires={wires}",
            );
        }
    }
    assert!(!YsGraphPinRanges::ys_ShouldIndex(-1, u64::MAX));

    let mut contacts = Vec::new();
    for (i, (node, name, source)) in [
        (Node::Chip(0), "α", true),
        (Node::Bus(7), "α", true),
        (Node::Chip(0), "α", true),
        (Node::Chip(0), "α", false),
        (Node::Chip(0), "β", true),
    ]
    .into_iter()
    .enumerate()
    {
        add(&mut contacts, node, name, source, i as f32);
    }
    let key = node_key(Node::Chip(0));
    for (start, end, expected) in [
        (0, 5, 0),
        (1, 5, 2),
        (1, 1, -1),
        (-1, 1, 0),
        (4, 3, 0),
        (1, 6, 0),
    ] {
        assert_eq!(
            YsGraphPinRanges::ys_Find(&contacts, YsGraphPinRange::new(start, end), key, "α", true),
            expected,
        );
    }
    let mut layout = Layout::new(0.0, Vec::new(), contacts);
    layout.ys_Prepare(u64::MAX);
    let actual = layout.pin(&Pin::new(Node::Chip(0), "α"), true).unwrap();
    assert!(std::ptr::eq(actual, &layout.ys_Contacts()[0]));
}

#[test]
fn authored_layout_moves_original_collections_and_lazily_indexes_them() {
    use yog_script_native::{YsGraphNode, YsGraphNodeGeometry};
    let names = ["α", "β", "γ"];
    let mut contacts = Vec::new();
    for (i, name) in names.into_iter().enumerate() {
        add(&mut contacts, Node::In, name, true, i as f32);
    }
    let origin = contacts.as_ptr();
    let name = contacts[1].ys_Name().as_ptr();
    let geometry = YsGraphNodeGeometry::new(Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0), 2.0, 1.0);
    let nodes = vec![YsGraphNode::new(
        node_key(Node::In),
        geometry,
        "Inputs".into(),
        true,
        Vec::new(),
    )];
    let node = nodes.as_ptr();
    let mut layout = Layout::new(-0.0, nodes, contacts);
    assert_eq!(layout.ys_WorldWidth().to_bits(), (-0.0f32).to_bits());
    assert_eq!(layout.ys_Nodes().as_ptr(), node);
    assert_eq!(layout.ys_Contacts().as_ptr(), origin);
    assert_eq!(layout.ys_Contacts()[1].ys_Name().as_ptr(), name);
    layout.ys_Prepare(1);
    assert!(!layout.ys_Indexed());
    for wires in [u64::MAX, 1, 0, u64::MAX] {
        layout.ys_Prepare(wires);
        assert!(layout.ys_Indexed());
        assert_eq!(layout.ys_Nodes().as_ptr(), node);
        assert_eq!(layout.ys_Contacts().as_ptr(), origin);
        assert_eq!(layout.ys_Contacts()[1].ys_Name().as_ptr(), name);
        assert!(std::ptr::eq(
            layout.pin(&Pin::new(Node::In, "β"), true).unwrap(),
            &layout.ys_Contacts()[1],
        ));
    }
}
