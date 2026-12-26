// Actual generated face model and projection adapter. Host-side role lookup,
// not circuit settling, IPC or Minecraft FPS.
use std::{hint::black_box, time::Instant};
extern crate self as yog_script_native;
mod generated {
    include!(env!("VLSI_FACE_ROLES_GENERATED"));
}
pub use generated::YsBoardFaceRoles;

mod board {
    pub const SIDES: [&str; 6] = ["N", "S", "E", "W", "U", "D"];
    #[derive(PartialEq, Eq, Clone, Copy)]
    pub enum Node {
        In,
        Out,
        Chip(u8),
        Bus(u8),
    }
    pub struct Pin {
        pub node: Node,
        pub name: String,
    }
    pub struct Wire {
        pub from: Pin,
        pub to: Pin,
    }
    mod server {
        use super::SIDES;
        pub(super) fn side_index(name: &str) -> Option<u8> {
            SIDES.iter().position(|s| *s == name).map(|i| i as u8)
        }
    }
    mod face_roles {
        include!(env!("VLSI_FACE_ROLES_ADAPTER"));
    }
    pub fn projection(wires: &[Wire]) -> super::YsBoardFaceRoles {
        face_roles::project(wires)
    }
}
use board::{Node, Pin, Wire, SIDES};
fn old(wires: &[Wire]) -> u64 {
    let output = |side: &str| {
        wires
            .iter()
            .any(|w| w.to.node == Node::Out && w.to.name == side)
    };
    let mut digest = 0;
    for _ in 0..3 {
        for (index, side) in SIDES.iter().enumerate() {
            digest += u64::from(black_box(output(side))) << index;
        }
    }
    for (index, side) in SIDES.iter().enumerate() {
        if wires.iter().any(|w| {
            [&w.from, &w.to]
                .iter()
                .any(|p| matches!(p.node, Node::In | Node::Out) && p.name == *side)
        }) {
            digest += 1 << (index + 6);
            digest += u64::from(black_box(output(side))) << (index + 12);
        }
    }
    digest
}
fn new(wires: &[Wire]) -> u64 {
    let roles = board::projection(wires);
    let mut digest = 0;
    for _ in 0..3 {
        for index in 0..SIDES.len() {
            digest += u64::from(black_box(roles.ys_IsOutput(index as i32))) << index;
        }
    }
    let view = board::projection(wires);
    for index in 0..SIDES.len() {
        if view.ys_IsWired(index as i32) {
            digest += 1 << (index + 6);
            digest += u64::from(black_box(view.ys_IsOutput(index as i32))) << (index + 12);
        }
    }
    digest
}
fn wire(from: Node, f: &str, to: Node, t: &str) -> Wire {
    Wire {
        from: Pin {
            node: from,
            name: f.into(),
        },
        to: Pin {
            node: to,
            name: t.into(),
        },
    }
}
fn sample(n: usize, early: bool) -> Vec<Wire> {
    let mut wires = Vec::with_capacity(n + 6);
    let sides = || {
        SIDES
            .iter()
            .enumerate()
            .map(|(i, s)| wire(Node::In, s, Node::Out, SIDES[(i + 2) % 6]))
    };
    if early {
        wires.extend(sides());
    }
    for i in 0..n {
        wires.push(wire(
            Node::Chip((i % 8) as u8),
            "Q",
            Node::Bus((i % 6) as u8),
            "1",
        ));
    }
    if !early {
        wires.extend(sides());
    }
    wires
}
fn time(f: fn(&[Wire]) -> u64, inputs: [&[Wire]; 2], iterations: usize) -> f64 {
    let now = Instant::now();
    let mut digest = 0u64;
    for i in 0..iterations {
        digest = digest.wrapping_add(black_box(f(black_box(inputs[i % 2]))));
    }
    black_box(digest);
    now.elapsed().as_secs_f64() * 1e9 / iterations as f64
}
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
fn main() {
    for n in [0, 8, 64, 256, 1024] {
        for early in [true, false] {
            let a = sample(n, early);
            let mut b = sample(n, early);
            b.pop();
            for w in [&a[..], &b[..]] {
                assert_eq!(old(w), new(w));
            }
            let iterations = (2_000_000 / (n + 6)).clamp(2000, 100000);
            let mut before = vec![];
            let mut after = vec![];
            for i in 0..9 {
                if i % 2 == 0 {
                    before.push(time(old, [&a, &b], iterations));
                    after.push(time(new, [&a, &b], iterations));
                } else {
                    after.push(time(new, [&a, &b], iterations));
                    before.push(time(old, [&a, &b], iterations));
                }
            }
            let before = median(before);
            let after = median(after);
            println!(
                "wires={} sides_early={} baseline={before:.2}ns model={after:.2}ns ratio={:.2}x",
                n + 6,
                early,
                before / after
            );
        }
    }
}
