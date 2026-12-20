mod quote_bench;
use yog_api::{Mod, Registry, Schema};

#[derive(Schema)]
struct Balances {
    stored: [i64; 6],
    cost: [i64; 6],
}

#[derive(Schema)]
struct Quote {
    depths: Vec<i32>,
    subtotals: Vec<f64>,
    print_share: f64,
    max_depth: i32,
}

fn quotes_match(mut sample: impl FnMut() -> u64) -> bool {
    for case in 0..4096 {
        let mut quote = Quote {
            depths: Vec::new(),
            subtotals: Vec::new(),
            print_share: 0.5,
            max_depth: 4,
        };
        let mut expected = [0.0f64; 6];
        for row in 0..(1 + case % 23) {
            let depth = if row == 0 {
                1
            } else {
                (1 + sample() % 4) as i32
            };
            quote.depths.push(depth);
            for (material, total) in expected.iter_mut().enumerate() {
                let units = if case < 8 {
                    if material == 0 {
                        1.0
                    } else {
                        material as f64 / 3.0
                    }
                } else {
                    (sample() % 1_000_001) as f64 / (1 + sample() % 17) as f64
                };
                quote.subtotals.push(units);
                *total += units / f64::from(1u32 << depth);
            }
        }
        let expected = expected.map(f64::ceil);
        let actual = yog_api::call_export::<_, [f64; 6]>("yog-vlsi", "fabrication_quote", &quote);
        if actual != Some(expected) {
            yog_api::error!("VLSI quote parity failed at case {case}: {actual:?} != {expected:?}");
            return false;
        }
    }
    true
}

struct Probe;

impl Mod for Probe {
    fn register(registry: &mut Registry) {
        registry.on::<yog_api::event::server::life::Started, _>(|_, _| {
            if std::env::var_os("YOG_QUOTE_BENCH").is_some() {
                quote_bench::run();
                return;
            }
            let edge = [
                0u64,
                1,
                2,
                127,
                128,
                i64::MAX as u64,
                1 << 63,
                u64::MAX - 1,
                u64::MAX,
            ];
            let mut rng = 0x883b7867de734623u64;
            let mut sample = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };
            for idx in 0..8192 {
                let have: [u64; 6] = std::array::from_fn(|i| {
                    if idx < 81 {
                        edge[(idx / 9 + i) % 9]
                    } else {
                        sample()
                    }
                });
                let want: [u64; 6] = std::array::from_fn(|i| {
                    if idx < 81 {
                        edge[(idx % 9 + i) % 9]
                    } else {
                        sample()
                    }
                });
                let input = Balances {
                    stored: have.map(|n| n as i64),
                    cost: want.map(|n| n as i64),
                };
                let expected: [i64; 6] =
                    std::array::from_fn(|i| want[i].saturating_sub(have[i]) as i64);
                let actual = yog_api::call_export::<_, [i64; 6]>(
                    "yog-vlsi",
                    "fabrication_shortfalls",
                    &input,
                );
                if actual != Some(expected) {
                    yog_api::error!("VLSI parity failed at case {idx}: {actual:?} != {expected:?}");
                    return;
                }
            }
            yog_api::info!("VLSI parity PASS: 8192 live Rust-to-Script fabricator calls");
            if quotes_match(sample) {
                yog_api::info!("VLSI quote PASS: 4096 live Rust-to-Script nested quotes");
            }
        });
    }
}
yog_api::export_mod!(Probe);
