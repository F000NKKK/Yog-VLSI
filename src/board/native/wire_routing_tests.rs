use super::*;

fn reference_install(wire: Wire, wires: &mut Vec<Wire>, lifted: Option<&Pin>) -> bool {
    if let Some(old) = lifted {
        if !wires.iter().any(|w| w.from == wire.from && &w.to == old) {
            return false;
        }
        if old == &wire.to {
            return true;
        }
    }
    wires.retain(|w| {
        &w.to != lifted.unwrap_or(&wire.to)
            && w.to != wire.to
            && !(wire.to.node == Node::Out
                && w.from.node == Node::In
                && w.from.name == wire.to.name)
    });
    wires.push(wire);
    true
}

#[test]
fn authored_connection_edit_matches_previous_graph_rules() {
    let pins = [
        Pin::new(Node::In, "N"),
        Pin::new(Node::In, "S"),
        Pin::new(Node::Out, "N"),
        Pin::new(Node::Out, "S"),
        Pin::new(Node::Chip(0), "N"),
        Pin::new(Node::Chip(1), "N"),
        Pin::new(Node::Bus(0), "1"),
        Pin::new(Node::Bus(0), "01"),
    ];
    let mut random = 0x8a5c_190b_7626_23f1u64;
    let mut next = || {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        (random >> 32) as usize
    };
    let mut count = 0;
    for frame in 0..256 {
        let original: Vec<_> = (0..frame % 32)
            .map(|_| Wire {
                from: pins[next() % pins.len()].clone(),
                to: pins[next() % pins.len()].clone(),
            })
            .collect();
        for from in &pins {
            for to in &pins {
                let wire = Wire {
                    from: from.clone(),
                    to: to.clone(),
                };
                for old in std::iter::once(None).chain(pins.iter().map(Some)) {
                    let mut expected = original.clone();
                    let mut actual = original.clone();
                    assert_eq!(
                        wire.clone().install(&mut actual, old),
                        reference_install(wire.clone(), &mut expected, old)
                    );
                    assert_eq!(actual, expected);
                    count += 1;
                }
            }
        }
        for pin in &pins {
            assert_eq!(
                Wire::driver(&original, pin.node, &pin.name),
                original.iter().find(|wire| wire.to == *pin)
            );
        }
    }
    assert_eq!(count, 147_456);
}

#[test]
fn first_missing_source_does_not_fall_through_to_duplicate_driver() {
    let destination = Pin::new(Node::Chip(0), "A");
    let missing = Pin::new(Node::Chip(1), "Q");
    let present = Pin::new(Node::In, "N");
    let wires = [
        Wire {
            from: missing,
            to: destination.clone(),
        },
        Wire {
            from: present.clone(),
            to: destination.clone(),
        },
    ];
    let levels = HashMap::from([(present, 255)]);
    assert_eq!(
        Wire::driver(&wires, destination.node, &destination.name)
            .and_then(|wire| levels.get(&wire.from))
            .copied()
            .unwrap_or(0),
        0
    );
    let routing = YsBoardWireRouting::new();
    let mut visited = Vec::new();
    assert_eq!(
        routing.ys_FindDriver(10, |index| {
            visited.push(index);
            index == 3 || index == 8
        }),
        3
    );
    assert_eq!(visited, [0, 1, 2, 3]);
    assert_eq!(routing.ys_FindDriver(0, |_| panic!("empty board")), -1);
}
