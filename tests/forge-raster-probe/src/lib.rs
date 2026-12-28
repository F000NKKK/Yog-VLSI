use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use yog_api::{Mod, Registry, Schema};

#[path = "../../../src/Graphics/Native/mod.rs"]
#[allow(dead_code)]
mod gpu;

#[derive(Schema)]
struct Request {
    width: i32,
    height: i32,
    commands: Vec<i32>,
}
#[derive(Schema)]
struct Reply {
    #[data(with = "yog_api::yog_data::with::Raw")]
    rgba: Vec<u8>,
}

fn fixture(bytes: &[u8]) -> (Request, Vec<gpu::Op>) {
    let mut ints = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| i32::from_le_bytes(*b));
    let width = ints.next().unwrap();
    let height = ints.next().unwrap();
    let count = ints.next().unwrap();
    let commands: Vec<_> = ints.collect();
    assert_eq!(commands.len(), count as usize);
    let ops = commands
        .as_chunks::<6>()
        .0
        .iter()
        .map(|&[kind, x, y, x1, y1, color]| match kind {
            0 => gpu::Op::Clear {
                color: color as u8,
                width: width as u16,
                height: height as u16,
            },
            3 => gpu::Op::Pixel {
                x: x as u16,
                y: y as u16,
                color: color as u8,
            },
            4 => gpu::Op::Line {
                from: (x as u16, y as u16),
                to: (x1 as u16, y1 as u16),
                color: color as u8,
            },
            _ => panic!("bad fixture"),
        })
        .collect();
    (
        Request {
            width,
            height,
            commands,
        },
        ops,
    )
}
fn script(q: &Request) -> Option<Reply> {
    yog_api::call_export("vlsi-raster-parity", "render_2d", q)
}
fn timed(mut run: impl FnMut()) -> f64 {
    let start = Instant::now();
    let mut n = 0;
    while start.elapsed() < Duration::from_millis(200) {
        run();
        n += 1;
    }
    start.elapsed().as_nanos() as f64 / n as f64
}
struct Probe;
impl Mod for Probe {
    fn register(registry: &mut Registry) {
        registry.on::<yog_api::event::server::life::Started, _>(|_, _| {
            for bytes in [
                include_bytes!("../fixtures/frame-64.bin").as_slice(),
                include_bytes!("../fixtures/frame-256.bin"),
                include_bytes!("../fixtures/frame-1024.bin"),
            ] {
                let (q, ops) = fixture(bytes);
                let expected = gpu::render(&ops, 0.0).2;
                let Some(reply) = script(&q) else {
                    yog_api::error!("VLSI RASTER FAIL: no script reply at {}", q.width);
                    return;
                };
                if reply.rgba != expected {
                    yog_api::error!(
                        "VLSI RASTER FAIL: {} differs; {} vs {} bytes",
                        q.width,
                        reply.rgba.len(),
                        expected.len()
                    );
                    return;
                }
                yog_api::info!(
                    "VLSI RASTER PASS: {}x{} {} bytes",
                    q.width,
                    q.height,
                    expected.len()
                );
                // Full native computation vs actual Rust→script bus, not a game tick.
                let mut native = Vec::new();
                let mut bus = Vec::new();
                for _ in 0..3 {
                    timed(|| {
                        black_box(gpu::render(&ops, 0.0));
                    });
                    timed(|| {
                        black_box(script(&q).expect("script reply"));
                    });
                }
                for round in 0..7 {
                    if round % 2 == 0 {
                        native.push(timed(|| {
                            black_box(gpu::render(&ops, 0.0));
                        }));
                        bus.push(timed(|| {
                            black_box(script(&q).expect("script reply"));
                        }));
                    } else {
                        bus.push(timed(|| {
                            black_box(script(&q).expect("script reply"));
                        }));
                        native.push(timed(|| {
                            black_box(gpu::render(&ops, 0.0));
                        }));
                    }
                }
                native.sort_by(f64::total_cmp);
                bus.sort_by(f64::total_cmp);
                yog_api::info!(
                    "VLSI RASTER BENCH {} native_ns={} script_bus_ns={}",
                    q.width,
                    native[3],
                    bus[3]
                );
            }
            yog_api::info!("VLSI RASTER COMPLETE");
        });
    }
}
yog_api::export_mod!(Probe);
