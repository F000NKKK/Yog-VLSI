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
    run_with_generated(None);
}

pub(super) fn run_with_generated(generated: Option<fn(&Quote) -> [f64; 6]>) {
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
        let mut paths: Vec<fn(&Quote) -> [f64; 6]> = vec![native, rust_bus, script];
        if let Some(generated) = generated {
            paths.push(generated);
        }
        for input in &inputs {
            let expected = native(input);
            for calculate in &paths {
                assert_eq!(expected, calculate(input));
            }
        }
        let rounds = match n {
            1 => 16_384,
            16 => 8_192,
            _ => 2_048,
        };
        let warmup = 3;
        let samples: usize = if generated.is_some() { 21 } else { 7 };
        let mut times = vec![vec![0.; samples]; paths.len()];
        let mut checksum = None;
        for i in 0..warmup + samples {
            for j in 0..paths.len() {
                let path = (i + j) % paths.len();
                let (ns, result) = sample(&inputs, rounds, paths[path]);
                assert_eq!(*checksum.get_or_insert(result), result);
                if i >= warmup {
                    times[path][i - warmup] = ns;
                }
            }
        }
        let statistics: Vec<_> = times
            .into_iter()
            .map(|mut rounds| {
                rounds.sort_by(f64::total_cmp);
                (
                    rounds[samples / 2],
                    rounds[(samples * 95).div_ceil(100) - 1],
                )
            })
            .collect();
        let (rust, rust_p95) = statistics[0];
        let (native_bus, native_bus_p95) = statistics[1];
        let (script_bus, script_bus_p95) = statistics[2];
        yog_api::info!(
            "VLSI-BENCH rows={n} rust_ns={rust:.1} native_bus_ns={native_bus:.1} script_bus_ns={script_bus:.1} checksum={}",
            checksum.unwrap_or(0.0),
        );
        if let Some((generated, generated_p95)) = statistics.get(3) {
            yog_api::info!("VLSI-GENERATED-DIRECT rows={n} owned_inputs_ns={generated:.1}");
            yog_api::info!(
                "VLSI-BLOCK-P95 rows={n} samples={samples} rust_ns={rust_p95:.1} native_bus_ns={native_bus_p95:.1} script_bus_ns={script_bus_p95:.1} generated_owned_ns={generated_p95:.1}"
            );
        }
    }
    yog_api::info!("VLSI-BENCH COMPLETE");
}
