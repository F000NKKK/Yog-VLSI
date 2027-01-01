use super::{Layout, PinAt};
use crate::board::{Node, Pin};
use std::{hint::black_box, time::Instant};

fn add(layout: &mut Layout, node: Node, name: &str, source: bool, rank: f32) {
    layout.pins.push(PinAt {
        pin: Pin::new(node, name),
        x: rank,
        y: 0.0,
        reach_y: 1.0,
        source,
        usable: true,
    });
}

#[test]
fn indexed_pins_match_linear_order_including_duplicate_nodes() {
    let mut layout = Layout::default();
    let mut keys = vec![Node::In, Node::Out];
    keys.extend((0..=u8::MAX).map(Node::Chip));
    keys.extend((0..=u8::MAX).map(Node::Bus));
    for (rank, node) in keys.iter().copied().enumerate() {
        add(&mut layout, node, "one", true, rank as f32);
        add(&mut layout, node, "one", false, rank as f32 + 0.5);
    }
    add(&mut layout, Node::Chip(0), "later", true, 9999.0);
    add(&mut layout, Node::In, "one", true, 10000.0);
    layout.build_pin_ranges();
    for node in keys {
        for name in ["one", "later", "missing"] {
            for source in [false, true] {
                let pin = Pin::new(node, name);
                let expected = layout
                    .pins
                    .iter()
                    .find(|p| p.pin == pin && p.source == source)
                    .map(|p| p.x);
                assert_eq!(layout.pin(&pin, source).map(|p| p.x), expected);
            }
        }
    }
    let mut empty = Layout::default();
    empty.build_pin_ranges();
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
        let mut layout = Layout::default();
        for slot in 0..size {
            for (i, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
                add(
                    &mut layout,
                    Node::Chip(slot as u8),
                    name,
                    true,
                    (slot * 4 + i) as f32,
                );
            }
        }
        layout.build_pin_ranges();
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
                        black_box(&layout)
                            .pins
                            .iter()
                            .find(|p| p.pin == *black_box(query) && p.source)
                    } else {
                        black_box(&layout).pin(black_box(query), true)
                    };
                    checksum += black_box(result.unwrap().x);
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
    let mut layout = Layout::default();
    add(&mut layout, Node::In, "A", true, 1.0);
    layout.prepare_pin_ranges(1);
    assert!(layout.pin_ranges.is_none());
    assert!(layout.pin(&Pin::new(Node::In, "A"), true).is_some());
    for slot in 0..=u8::MAX {
        add(&mut layout, Node::Chip(slot), "A", true, f32::from(slot));
    }
    layout.prepare_pin_ranges(256);
    assert!(layout.pin_ranges.is_some());
    assert_eq!(
        layout.pin(&Pin::new(Node::Chip(255), "A"), true).unwrap().x,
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
