//! Write the common deterministic fixtures and benchmark the real Rust renderer.
#[path = "../../../src/graphics/native/mod.rs"]
#[allow(dead_code)]
mod gpu;

use gpu::Op;
use std::{
    fs,
    hint::black_box,
    path::Path,
    time::{Duration, Instant},
};

fn fixture(size: u16, count: usize) -> (Vec<Op>, Vec<i32>) {
    let mut ops = vec![Op::Clear {
        color: 43,
        width: size,
        height: size,
    }];
    let mut rows = vec![0, 0, 0, 0, 0, 43];
    let mut seed = 0x7d57_5961u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let span = u32::from(size) + u32::from(size) / 4;
    for i in 0..count {
        let x = (next() % span) as u16;
        let y = (next() % span) as u16;
        let x1 = (next() % span) as u16;
        let y1 = (next() % span) as u16;
        let color = next() as u8;
        if i % 4 == 0 {
            ops.push(Op::Pixel { x, y, color });
            rows.extend([3, i32::from(x), i32::from(y), 0, 0, i32::from(color)]);
        } else {
            ops.push(Op::Line {
                from: (x, y),
                to: (x1, y1),
                color,
            });
            rows.extend([
                4,
                i32::from(x),
                i32::from(y),
                i32::from(x1),
                i32::from(y1),
                i32::from(color),
            ]);
        }
    }
    (ops, rows)
}

fn measure(ops: &[Op], duration: Duration) -> (u64, Duration) {
    let start = Instant::now();
    let mut n = 0;
    while start.elapsed() < duration {
        black_box(gpu::render(black_box(ops), 0.0));
        n += 1;
    }
    (n, start.elapsed())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("fixtures|bench");
    let directory = args.next().expect("output directory");
    let root = Path::new(&directory);
    fs::create_dir_all(root).unwrap();
    for (size, count) in [(64, 64), (256, 256), (1024, 1024)] {
        let (ops, rows) = fixture(size, count);
        if mode == "fixtures" {
            let mut input = Vec::new();
            for i in [i32::from(size), i32::from(size), rows.len() as i32]
                .into_iter()
                .chain(rows)
            {
                input.extend(i.to_le_bytes());
            }
            fs::write(root.join(format!("frame-{size}.bin")), input).unwrap();
            fs::write(
                root.join(format!("frame-{size}.rgba")),
                gpu::render(&ops, 0.0).2,
            )
            .unwrap();
        } else if mode == "bench" {
            measure(&ops, Duration::from_secs(2));
            for round in 0..3 {
                let (n, elapsed) = measure(&ops, Duration::from_secs(2));
                println!(
                    "rust,{size},{count},{round},{:.3}",
                    elapsed.as_nanos() as f64 / n as f64
                );
            }
        } else {
            panic!("expected fixtures or bench")
        }
    }
}
