use super::*;

fn previous_hit(layout: &Layout, x: f32, y: f32) -> Option<&YsGraphContact> {
    layout
        .ys_Contacts()
        .iter()
        .filter(|p| {
            (p.ys_Position().y - y).abs() <= p.ys_Reach()
                && (p.ys_Position().x - x).abs() <= REACH * 2.0
        })
        .min_by(|a, b| {
            (a.ys_Position().x - x)
                .abs()
                .total_cmp(&(b.ys_Position().x - x).abs())
        })
}

fn contact(index: usize, x: f32, y: f32, reach: f32) -> YsGraphContact {
    YsGraphContact::new(
        node_key(Node::Chip(0)),
        index.to_string(),
        Vec2::new(x, y),
        reach,
        index.is_multiple_of(2),
        !index.is_multiple_of(3),
    )
}

fn assert_hit(layout: &Layout, x: f32, y: f32) {
    match (previous_hit(layout, x, y), layout.hit(x, y)) {
        (Some(expected), Some(actual)) => assert!(std::ptr::eq(expected, actual)),
        (None, None) => {}
        _ => panic!("hit mismatch at ({x}, {y})"),
    }
}

#[test]
fn hit_matches_existing_order_and_edge_semantics() {
    let edge = |index, x, y| contact(index, x, y, 5.0);
    let layout = Layout::new(
        0.0,
        Vec::new(),
        vec![
            edge(0, -0.0, 0.0),
            edge(1, 0.0, 0.0),
            edge(2, 12.0, 0.0),
            edge(3, -12.0, 0.0),
            edge(4, f32::NAN, 0.0),
            edge(5, 0.0, f32::NAN),
            edge(6, f32::INFINITY, 0.0),
            contact(7, 0.0, 0.0, f32::NAN),
            contact(8, 1.0, 0.0, -1.0),
        ],
    );
    for x in [
        -12.01,
        -12.0,
        -6.0,
        -0.0,
        0.0,
        6.0,
        12.0,
        12.01,
        f32::NAN,
        f32::INFINITY,
    ] {
        for y in [-5.01, -5.0, 0.0, 5.0, 5.01, f32::NAN, f32::INFINITY] {
            assert_hit(&layout, x, y);
        }
    }
    assert!(std::ptr::eq(
        layout.hit(0.0, 0.0).unwrap(),
        &layout.ys_Contacts()[0]
    ));
    let layout = Layout::new(0.0, Vec::new(), Vec::new());
    assert_hit(&layout, 0.0, 0.0);
}

#[test]
fn hit_matches_real_graph_before_and_after_zoom() {
    let view = crate::ui::alu::tests::view();
    let edits = Edits::default();
    for zoom in [0.4, 1.0, 1.75, 3.0] {
        let camera = Camera::new(zoom, graph_point((17.0, -9.0)));
        let layout = layout(&view, &edits, 460.0, camera, &|s| s.len() as f32 * 6.0);
        for pin in layout.ys_Contacts() {
            for dx in [-12.1, -12.0, -6.0, 0.0, 6.0, 12.0, 12.1] {
                for dy in [-pin.ys_Reach(), 0.0, pin.ys_Reach(), pin.ys_Reach() + 0.1] {
                    assert_hit(&layout, pin.ys_Position().x + dx, pin.ys_Position().y + dy);
                }
            }
        }
        for y in (0..220).step_by(7) {
            for x in (0..460).step_by(7) {
                assert_hit(&layout, x as f32, y as f32);
            }
        }
    }
}

#[test]
#[ignore = "local release hit-testing benchmark"]
fn pin_hit_cost() {
    use std::{hint::black_box, time::Instant};

    for count in [16, 256, 1024] {
        let layout = Layout::new(
            0.0,
            Vec::new(),
            (0..count)
                .map(|i| contact(i, (i % 16) as f32 * 32.0, (i / 16) as f32 * 10.0, 5.0))
                .collect(),
        );
        for (name, x, y) in [
            ("early", 0.0, 0.0),
            (
                "late",
                layout.ys_Contacts()[count - 1].ys_Position().x,
                layout.ys_Contacts()[count - 1].ys_Position().y,
            ),
            ("miss", -32.0, -32.0),
            ("near", 1.0, 0.0),
        ] {
            let mut old = Vec::new();
            let mut new = Vec::new();
            for round in 0..7 {
                let measure = |legacy| {
                    let start = Instant::now();
                    for _ in 0..8192 {
                        let (x, y) = black_box((x, y));
                        black_box(if legacy {
                            previous_hit(black_box(&layout), x, y)
                        } else {
                            black_box(&layout).hit(x, y)
                        });
                    }
                    start.elapsed().as_nanos() as f64 / 8192.0
                };
                if round % 2 == 0 {
                    old.push(measure(true));
                    new.push(measure(false));
                } else {
                    new.push(measure(false));
                    old.push(measure(true));
                }
            }
            old.sort_by(f64::total_cmp);
            new.sort_by(f64::total_cmp);
            eprintln!("{count} {name}: {:.2} -> {:.2} ns", old[3], new[3]);
        }
    }
}
