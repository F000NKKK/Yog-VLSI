use super::*;

#[test]
fn shortfalls_without_a_script_host_keep_native_behavior() {
    assert_eq!(
        shortfalls(
            [1, 3, 5, u64::MAX, 0, 1 << 63],
            [3, 3, 3, 1, u64::MAX, u64::MAX]
        ),
        [2, 0, 0, 0, u64::MAX, (1 << 63) - 1],
    );
}

#[test]
fn compact_numbers() {
    assert_eq!(compact(0), "0");
    assert_eq!(compact(999), "999");
    assert_eq!(compact(1_200), "1.2k");
    assert_eq!(compact(15_400), "15k");
    assert_eq!(compact(200_000), "200k");
    assert_eq!(compact(1_500_000), "1.5m");
    assert_eq!(compact(2_000_000_000), "2b");
}

#[test]
fn cost_in_resources() {
    let block = |state: &str| CircuitBlock {
        x: 0,
        y: 0,
        z: 0,
        state: state.into(),
        items: Vec::new(),
        redstone_port: None,
    };
    // Half of crafting, rounded up: 8 dust → 4 redstone; 4 repeaters
    // (3 redstone, 3 stone, ¼ log each) → 6, 6, 1.
    let c = cost(&vec![block("minecraft:redstone_wire"); 8]);
    assert_eq!(c, [4, 0, 0, 0, 0, 0]);
    let c = cost(&vec![block("minecraft:repeater[delay=1]"); 4]);
    assert_eq!(c[Resource::Redstone.index()], 6);
    assert_eq!(c[Resource::Stone.index()], 6);
    assert_eq!(c[Resource::Wood.index()], 1);
}

#[test]
fn any_wood_is_wood() {
    let block = |state: &str| CircuitBlock {
        x: 0,
        y: 0,
        z: 0,
        state: state.into(),
        items: Vec::new(),
        redstone_port: None,
    };
    assert_eq!(
        cost(&[
            block("minecraft:spruce_planks"),
            block("minecraft:cherry_planks")
        ]),
        [0, 0, 0, 0, 1, 0]
    );
    assert_eq!(
        cost(&[
            block("minecraft:stripped_birch_log"),
            block("minecraft:crimson_stem")
        ]),
        [0, 0, 0, 0, 1, 0]
    );
}

fn cost_fixture(chip_ids: impl IntoIterator<Item = &'static str>) -> crate::chip::CircuitData {
    use crate::chip::{ChipMeta, CircuitData, SavedAlu};
    use crate::content::Tier;
    let alus = chip_ids
        .into_iter()
        .map(|id| SavedAlu {
            x: 0,
            y: 0,
            z: 0,
            tier: Tier::Wood,
            chips: vec![(
                0,
                ChipMeta {
                    id: id.into(),
                    tier: Tier::Wood,
                    name: String::new(),
                    ports: Vec::new(),
                },
            )],
            wires: Vec::new(),
        })
        .collect();
    let block = CircuitBlock {
        x: 0,
        y: 0,
        z: 0,
        state: "minecraft:redstone_wire".into(),
        items: Vec::new(),
        redstone_port: None,
    };
    CircuitData {
        size: 16,
        blocks: vec![block; 16],
        alus,
        ..Default::default()
    }
}

#[test]
fn native_quote_keeps_the_depth_cutoff_and_skips_missing_chips() {
    let circuit = cost_fixture(["loop", "missing"]);
    let load = |id: &str| (id == "loop").then(|| circuit.clone());
    assert_eq!(
        fabrication_cost(&circuit, &load),
        reference_cost(&circuit, &load)
    );
    assert_eq!(
        fabrication_cost(&circuit, &load)[Resource::Redstone.index()],
        15
    );
}

#[test]
fn native_quote_validates_shape_and_preserves_nonfinite_values() {
    use yog_script_native::ys_Calculate;
    assert!(ys_Calculate(vec![0], vec![1.0; 6], PRINT_SHARE, 8).is_empty());
    assert!(ys_Calculate(vec![9], vec![1.0; 6], PRINT_SHARE, 8).is_empty());
    assert!(ys_Calculate(vec![1], vec![1.0; 5], PRINT_SHARE, 8).is_empty());
    assert!(ys_Calculate(vec![], vec![], PRINT_SHARE, 8).is_empty());
    let mut bill = yog_script_native::YsFabricationBill::new();
    assert!(!bill.ys_Add(PRINT_SHARE, &[1.0; 5], 0));
    assert!(!bill.ys_Add(PRINT_SHARE, &[1.0; 6], -1));
    assert!(!bill.ys_Add(PRINT_SHARE, &[1.0; 6], i32::MAX));
    let mut rounded = [0.0; 6];
    bill.ys_WriteRounded(&mut rounded);
    assert_eq!(rounded, [0.0; 6]);
    assert!(bill.ys_Add(PRINT_SHARE, &[f64::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0], 0));
    bill.ys_WriteRounded(&mut rounded);
    assert_eq!(rounded[0], f64::INFINITY);
    let mut wrong_size = [99.0; 5];
    bill.ys_WriteRounded(&mut wrong_size);
    assert_eq!(wrong_size, [99.0; 5]);
}

#[test]
fn large_quote_streams_without_changing_billing() {
    let child = cost_fixture([]);
    let circuit = cost_fixture(std::iter::repeat_n("child", 4097));
    let load = |id: &str| (id == "child").then(|| child.clone());
    assert_eq!(
        fabrication_cost(&circuit, &load),
        reference_cost(&circuit, &load)
    );
    assert_eq!(
        fabrication_cost(&circuit, &load)[Resource::Redstone.index()],
        8 + 4 * 4097u64
    );
}

#[test]
fn a_chip_in_an_alu_in_the_design_costs_another_half() {
    use crate::chip::{ChipMeta, CircuitData, SavedAlu};
    use crate::content::Tier;
    let block = |state: &str| CircuitBlock {
        x: 0,
        y: 0,
        z: 0,
        state: state.into(),
        items: Vec::new(),
        redstone_port: None,
    };
    // The inner chip: 64 dust — 32 redstone printed alone, 16 inside an ALU.
    let inner = CircuitData {
        size: 16,
        blocks: vec![block("minecraft:redstone_wire"); 64],
        ..Default::default()
    };
    let meta = ChipMeta {
        id: "inner".into(),
        tier: Tier::Wood,
        name: "x".into(),
        ports: Vec::new(),
    };
    let outer = CircuitData {
        size: 16,
        blocks: vec![block("minecraft:redstone_wire"); 8],
        ports: Vec::new(),
        alus: vec![SavedAlu {
            x: 0,
            y: 0,
            z: 0,
            tier: Tier::Wood,
            chips: vec![(0, meta)],
            wires: Vec::new(),
        }],
    };
    let load = |id: &str| (id == "inner").then(|| inner.clone());
    assert_eq!(circuit_cost(&inner, &load)[Resource::Redstone.index()], 32);
    // 8 dust → 4, and the inner 64 → 64 / 4 = 16: 20.
    assert_eq!(circuit_cost(&outer, &load)[Resource::Redstone.index()], 20);
}

fn reference_cost(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
) -> Amounts {
    fn visit(
        circuit: &crate::chip::CircuitData,
        load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
        depth: u32,
        share: f64,
        total: &mut CraftSubtotal,
    ) {
        for (t, x) in total.iter_mut().zip(craft(&circuit.blocks)) {
            *t += x * share;
        }
        if depth < crate::chip::MAX_NESTING {
            for alu in &circuit.alus {
                for (_, meta) in &alu.chips {
                    if let Some(inner) = load(&meta.id) {
                        visit(&inner, load, depth + 1, share * PRINT_SHARE, total);
                    }
                }
            }
        }
    }
    let mut total = [0.0; MATERIAL_COUNT];
    visit(circuit, load, 1, PRINT_SHARE, &mut total);
    total.map(|units| units.ceil() as u64)
}

#[test]
fn streaming_bill_matches_export_and_original_rounding_for_every_material() {
    use yog_script_native::{ys_Calculate, YsFabricationBill};
    assert_eq!(
        Resource::ALL,
        [
            Resource::Redstone,
            Resource::Iron,
            Resource::Gold,
            Resource::Quartz,
            Resource::Wood,
            Resource::Stone
        ]
    );
    assert_eq!(Resource::ALL.len(), MATERIAL_COUNT);
    assert_eq!(
        std::mem::size_of::<YsFabricationBill>(),
        6 * std::mem::size_of::<f64>()
    );

    let mut random = 0x5EED1234u32;
    for count in [1, 2, 16, 128, 1024, 4097] {
        let mut depths = Vec::with_capacity(count);
        let mut rows = Vec::with_capacity(count * MATERIAL_COUNT);
        let mut total = [0.0f64; MATERIAL_COUNT];
        let mut bill = YsFabricationBill::new();
        for row in 0..count {
            let depth = (row % crate::chip::MAX_NESTING as usize + 1) as i32;
            depths.push(depth);
            let subtotal: CraftSubtotal = std::array::from_fn(|_| {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                f64::from(random % 1_000_003) / 81.0
            });
            let share = PRINT_SHARE.powi(depth);
            for (current, value) in total.iter_mut().zip(subtotal) {
                *current += value * share;
            }
            assert!(bill.ys_Add(share, &subtotal, 0));
            rows.extend(subtotal);
        }
        let expected = total.map(f64::ceil);
        let mut rounded = [0.0; MATERIAL_COUNT];
        bill.ys_WriteRounded(&mut rounded);
        assert_eq!(rounded.map(f64::to_bits), expected.map(f64::to_bits));
        assert_eq!(
            ys_Calculate(depths, rows, PRINT_SHARE, crate::chip::MAX_NESTING as i32),
            expected
        );
    }
    // A round per row would charge two units, instead of one.
    let mut bill = YsFabricationBill::new();
    for _ in 0..2 {
        assert!(bill.ys_Add(0.5, &[0.5; MATERIAL_COUNT], 0));
    }
    let mut rounded = [0.0; MATERIAL_COUNT];
    bill.ys_WriteRounded(&mut rounded);
    assert_eq!(rounded, [1.0; MATERIAL_COUNT]);
}

#[test]
#[ignore = "local timing; not a CI benchmark"]
fn benchmark_streaming_billing_model() {
    use std::{hint::black_box, time::Instant};
    use yog_script_native::{ys_Calculate, YsFabricationBill};
    fn median(mut values: [f64; 9]) -> f64 {
        values.sort_by(f64::total_cmp);
        values[4]
    }
    for count in [1, 16, 128, 1024, 4097] {
        let depths: Vec<i32> = (0..count)
            .map(|row| row % crate::chip::MAX_NESTING as i32 + 1)
            .collect();
        let subtotals: Vec<CraftSubtotal> = (0..count)
            .map(|row| std::array::from_fn(|i| f64::from(row + 1) * (i + 1) as f64 / 81.0))
            .collect();
        // Isolate staging overhead by using the current public provider
        // with the previous staging shape (not an old binary). For larger
        // quotes compare the original streaming arithmetic instead.
        let reference = |depths: &[i32], subtotals: &[CraftSubtotal]| {
            let mut total = [0.0; MATERIAL_COUNT];
            if count <= 1024 {
                // Recreate the historical production staging: two vectors
                // grew while visiting rows, then native_quote cloned them.
                let mut staged_depths = Vec::new();
                let mut staged_costs = Vec::new();
                for (&depth, subtotal) in depths.iter().zip(subtotals) {
                    staged_depths.push(depth);
                    staged_costs.extend(subtotal);
                }
                let rounded = ys_Calculate(
                    staged_depths.clone(),
                    staged_costs.clone(),
                    PRINT_SHARE,
                    crate::chip::MAX_NESTING as i32,
                );
                return rounded.try_into().expect("six materials");
            }
            for (&depth, row) in depths.iter().zip(subtotals) {
                for (value, subtotal) in total.iter_mut().zip(row) {
                    *value += subtotal * PRINT_SHARE.powi(depth);
                }
            }
            total.map(f64::ceil)
        };
        let stream = |depths: &[i32], subtotals: &[CraftSubtotal]| {
            let mut bill = YsFabricationBill::new();
            for (&depth, subtotal) in depths.iter().zip(subtotals) {
                let added = bill.ys_Add(PRINT_SHARE.powi(depth), subtotal, 0);
                debug_assert!(added);
            }
            let mut rounded = [0.0; MATERIAL_COUNT];
            bill.ys_WriteRounded(&mut rounded);
            rounded
        };
        assert_eq!(stream(&depths, &subtotals), reference(&depths, &subtotals));
        let iterations = (262144 / count).max(64);
        let mut baseline = [0.0; 9];
        let mut migrated = [0.0; 9];
        for (sample, (before, after)) in baseline.iter_mut().zip(&mut migrated).enumerate() {
            for old in [sample % 2 == 0, sample % 2 != 0] {
                let start = Instant::now();
                for _ in 0..iterations {
                    black_box(if old {
                        reference(black_box(&depths), black_box(&subtotals))
                    } else {
                        stream(black_box(&depths), black_box(&subtotals))
                    });
                }
                let elapsed = start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations);
                if old {
                    *before = elapsed;
                } else {
                    *after = elapsed;
                }
            }
        }
        println!(
            "{count} rows staged/reference-stream {:.2} ns, model-stream {:.2} ns",
            median(baseline),
            median(migrated)
        );
    }

    // The full production path resolves each actual resource recipe and
    // nested CircuitData through the same host adapter, not synthetic rows.
    let child = cost_fixture([]);
    for children in [0, 16, 128, 4097] {
        let circuit = cost_fixture(std::iter::repeat_n("child", children));
        let load = |id: &str| (id == "child").then(|| child.clone());
        assert_eq!(
            circuit_cost(&circuit, &load),
            reference_cost(&circuit, &load)
        );
        let iterations = (2048 / (children + 1)).max(4);
        let mut baseline = [0.0; 9];
        let mut migrated = [0.0; 9];
        for (sample, (before, after)) in baseline.iter_mut().zip(&mut migrated).enumerate() {
            for old in [sample % 2 == 0, sample % 2 != 0] {
                let start = Instant::now();
                for _ in 0..iterations {
                    black_box(if old {
                        reference_cost(black_box(&circuit), &load)
                    } else {
                        circuit_cost(black_box(&circuit), &load)
                    });
                }
                let elapsed = start.elapsed().as_secs_f64() * 1e6 / iterations as f64;
                if old {
                    *before = elapsed;
                } else {
                    *after = elapsed;
                }
            }
        }
        println!(
            "{} actual circuits baseline {:.2} us, model {:.2} us",
            children + 1,
            median(baseline),
            median(migrated)
        );
    }
}
