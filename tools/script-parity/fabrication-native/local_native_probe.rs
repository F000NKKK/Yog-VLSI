//! Local-only entry point: use the actual production quote and the existing
//! Rust probe; the generated Rust file is supplied by the source toolchain.
use super::Quote;
mod generated {
    include!("native_quote.g.rs");
}

fn generated_native(q: &Quote) -> [f64; 6] {
    generated::ys_Calculate(
        q.depths.clone(),
        q.subtotals.clone(),
        q.print_share,
        q.max_depth,
    )
    .try_into()
    .expect("six resources")
}

#[yog_api::yog_export]
fn run_local_quote_probe(_request: i32) -> bool {
    let mut state = 0x9056_1801_08a9_6b15u64;
    if !super::quotes_match(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    }) {
        return false;
    }
    yog_api::info!("VLSI quote PASS: 4096 live Rust-to-Script nested quotes");
    super::quote_bench::run_with_generated(Some(generated_native));
    true
}
