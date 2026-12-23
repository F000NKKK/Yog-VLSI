//! Real typed service projection against the native arithmetic contract.
use yog_api::Schema;

#[derive(Schema)]
struct Query {
    stored: Vec<i64>,
    cost: Vec<i64>,
    units: Vec<i64>,
    has_design: bool,
    chip_free: bool,
    vial_height: f32,
    full_log10: f32,
}

#[derive(Schema)]
struct Row {
    stored: String,
    required: String,
    vial: f32,
    cost_met: bool,
}

#[derive(Schema)]
struct Presentation {
    valid: bool,
    materials: Vec<Row>,
    can_fabricate: bool,
}

fn shown(units: u64, basis: u64) -> String {
    let whole = units / basis;
    let tenth = units % basis * 10 / basis;
    if whole < 10 && tenth > 0 {
        return format!("{whole}.{tenth}");
    }
    for (size, suffix) in [
        (1_000_000_000_000, "t"),
        (1_000_000_000, "b"),
        (1_000_000, "m"),
        (1_000, "k"),
    ] {
        if whole >= size {
            let n = whole / size;
            let tenth = whole % size * 10 / size;
            return if n < 10 && tenth > 0 {
                format!("{n}.{tenth}{suffix}")
            } else {
                format!("{n}{suffix}")
            };
        }
    }
    whole.to_string()
}

fn call(query: &Query) -> Option<Presentation> {
    yog_api::call_export("yog-vlsi", "workbench_presentation", query)
}

fn check() -> Option<bool> {
    let cases = [
        0,
        1,
        2,
        8,
        9,
        10,
        11,
        89,
        90,
        999,
        1000,
        1099,
        1100,
        9999,
        10_000,
        999_999,
        1_000_000,
        1_500_000,
        999_999_999,
        1_000_000_000,
        9_999_999_999,
        1_000_000_000_000,
        3_200_000_000_000,
        (1u64 << 63) - 1,
        1u64 << 63,
        u64::MAX,
    ];
    let mut count = 0;
    for basis in [1i64, 4, 9, 64] {
        for chunk in cases.chunks(6) {
            let stored: Vec<_> = chunk.iter().copied().map(|n| n as i64).collect();
            let cost: Vec<_> = chunk.iter().rev().copied().map(|n| n as i64).collect();
            for (has_design, chip_free) in [(true, true), (false, true), (true, false)] {
                let q = Query {
                    stored: stored.clone(),
                    cost: cost.clone(),
                    units: vec![basis; chunk.len()],
                    has_design,
                    chip_free,
                    vial_height: 16.0,
                    full_log10: 6.0,
                };
                let p = call(&q)?;
                let can = has_design
                    && chip_free
                    && stored
                        .iter()
                        .zip(&cost)
                        .all(|(&h, &n)| h as u64 >= n as u64);
                if !p.valid || p.materials.len() != chunk.len() || p.can_fabricate != can {
                    return Some(false);
                }
                for ((row, &have), &need) in p.materials.iter().zip(&stored).zip(&cost) {
                    let (have, need, basis) = (have as u64, need as u64, basis as u64);
                    let expected = 16.0 * (((have / basis) as f32 + 1.0).log10() / 6.0).min(1.0);
                    if row.stored != shown(have, basis)
                        || row.required != shown(need, basis)
                        || (row.vial - expected).abs() > 0.00001
                        || row.cost_met != (have >= need)
                    {
                        yog_api::error!(
                            "Workbench projection mismatch have={have}, need={need}, basis={basis}, shown={}",
                            row.stored
                        );
                        return Some(false);
                    }
                    count += 1;
                }
            }
        }
    }
    let q = Query {
        stored: vec![0, 1],
        cost: vec![1],
        units: vec![1, 1],
        has_design: true,
        chip_free: true,
        vial_height: 16.0,
        full_log10: 6.0,
    };
    let bad = call(&q)?;
    if bad.valid || bad.can_fabricate || !bad.materials.is_empty() {
        return Some(false);
    }
    let q = Query {
        stored: vec![0, 1],
        cost: vec![1, 1],
        units: vec![1, 0],
        has_design: true,
        chip_free: true,
        vial_height: 16.0,
        full_log10: 6.0,
    };
    let bad = call(&q)?;
    if bad.valid || bad.can_fabricate || !bad.materials.is_empty() {
        return Some(false);
    }
    yog_api::info!(
        "Workbench presentation matched {count} resource rows, unsigned extrema and rejected malformed inputs"
    );
    Some(true)
}

pub(super) fn verify(stage: &str) -> bool {
    if std::env::var_os("VLSI_WORKBENCH_MVVM_PROBE").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return true;
    }
    if check() == Some(true) {
        yog_api::info!("VLSI-WORKBENCH-MVVM {stage} PASS: actual typed presentation");
        true
    } else {
        yog_api::error!("VLSI-WORKBENCH-MVVM {stage} FAIL");
        false
    }
}
