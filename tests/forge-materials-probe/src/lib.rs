use yog_api::{Mod, Registry, Schema};

#[derive(Schema)]
struct Balances {
    stored: [i64; 6],
    cost: [i64; 6],
}

struct Probe;

impl Mod for Probe {
    fn register(registry: &mut Registry) {
        registry.on::<yog_api::event::server::life::Started, _>(|_, _| {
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
        });
    }
}
yog_api::export_mod!(Probe);
