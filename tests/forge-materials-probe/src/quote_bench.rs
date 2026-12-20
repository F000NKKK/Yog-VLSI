use super::Quote;
use std::{hint::black_box, time::Instant};

fn native(q: &Quote) -> [f64; 6] {
    let mut total = [0.0; 6];
    for (&depth, &row) in q.depths.iter().zip(q.subtotals.as_chunks::<6>().0) {
        let factor = q.print_share.powi(depth.min(q.max_depth));
        for (sum, units) in total.iter_mut().zip(row) {
            *sum += units * factor;
        }
    }
    total.map(f64::ceil)
}

#[yog_api::yog_export]
fn rust_quote_export(q: Quote) -> [f64; 6] {
    native(&q)
}

fn rust_bus(q: &Quote) -> [f64; 6] {
    yog_api::call_export("vlsi-fabrication-parity", "rust_quote_export", q)
        .expect("native fabrication quote export")
}

fn script(q: &Quote) -> [f64; 6] {
    yog_api::call_export("yog-vlsi", "fabrication_quote", q).expect("fabrication quote export")
}

fn sample(inputs: &[Quote], rounds: usize, calculate: impl Fn(&Quote) -> [f64; 6]) -> (f64, f64) {
    let start = Instant::now();
    let mut sum = 0.0;
    for i in 0..rounds {
        for value in black_box(calculate(black_box(&inputs[i & 31]))) {
            sum += value;
        }
    }
    (
        start.elapsed().as_nanos() as f64 / rounds as f64,
        black_box(sum),
    )
}

pub fn run() {
    for n in [1, 16, 128] {
        let inputs: Vec<_> = (0..32)
            .map(|p| Quote {
                depths: (0..n)
                    .map(|r| if r == 0 { 1 } else { 1 + (r + p) % 4 })
                    .collect(),
                subtotals: (0..n * 6)
                    .map(|i| f64::from((i * 97 + p * 53 + 7) % 10001) / 7.0)
                    .collect(),
                print_share: 0.5,
                max_depth: 4,
            })
            .collect();
        let paths: [fn(&Quote) -> [f64; 6]; 3] = [native, rust_bus, script];
        for input in &inputs {
            let expected = native(input);
            assert_eq!(expected, rust_bus(input));
            assert_eq!(expected, script(input));
        }
        let rounds = match n {
            1 => 16_384,
            16 => 8_192,
            _ => 2_048,
        };
        let mut times = [[0.; 7]; 3];
        let mut checksum = None;
        for i in 0..10 {
            for j in 0..paths.len() {
                let path = (i + j) % paths.len();
                let (ns, result) = sample(&inputs, rounds, paths[path]);
                assert_eq!(*checksum.get_or_insert(result), result);
                if i >= 3 {
                    times[path][i - 3] = ns;
                }
            }
        }
        let [rust, native_bus, script_bus] = times.map(|mut rounds| {
            rounds.sort_by(f64::total_cmp);
            rounds[3]
        });
        yog_api::info!(
            "VLSI-BENCH rows={n} rust_ns={rust:.1} native_bus_ns={native_bus:.1} script_bus_ns={script_bus:.1} checksum={}",
            checksum.unwrap_or(0.0),
        );
    }
    yog_api::info!("VLSI-BENCH COMPLETE");
}
