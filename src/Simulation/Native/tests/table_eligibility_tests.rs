use super::*;
use yog_script_native::{YsBlockCode, YsTableEligibility};

fn variants() -> Vec<(BlockType, u64)> {
    use BlockType::*;
    let mut cases = vec![
        (Air, 0),
        (Solid, 1),
        (Transparent, 2),
        (RedstoneWire, 3),
        (RedstoneLamp, 7),
        (RedstoneBlock, 8),
        (Slime, 15),
        (Honey, 16),
        (Immovable, 17),
        (Alu, 24),
        (Cable, 25),
        (Bus, 27),
    ];
    for power in 0..=u8::MAX {
        let v = u64::from(power) << 8;
        cases.extend([
            (PressurePlate { power }, 11 | v),
            (TargetBlock { power }, 13 | v),
            (Source { power }, 14 | v),
        ]);
        for (f, facing) in Facing::ALL.into_iter().enumerate() {
            cases.push((
                Repeater {
                    delay_ticks: power,
                    facing,
                },
                5 | v | (f as u64) << 16,
            ));
        }
        for solid in [false, true] {
            for (p, partner) in Facing::ALL
                .into_iter()
                .map(Some)
                .enumerate()
                .chain(std::iter::once((7, None)))
            {
                cases.push((
                    Container {
                        slots: power,
                        solid,
                        partner,
                    },
                    20 | v | (solid as u64) << 16 | (p as u64) << 17,
                ));
            }
        }
    }
    for (f, facing) in Facing::ALL.into_iter().enumerate() {
        let f = f as u64;
        cases.extend([
            (Observer { facing }, 12 | f << 8),
            (Hopper { facing }, 21 | f << 8),
        ]);
        for bit in [false, true] {
            let b = bit as u64;
            cases.extend([
                (
                    RedstoneTorch {
                        lit: bit,
                        attach: facing,
                    },
                    4 | b << 8 | f << 9,
                ),
                (
                    Lever {
                        on: bit,
                        attach: facing,
                    },
                    9 | b << 8 | f << 9,
                ),
                (
                    Button {
                        pressed: bit,
                        attach: facing,
                    },
                    10 | b << 8 | f << 9,
                ),
                (
                    PistonHead {
                        facing,
                        sticky: bit,
                    },
                    19 | f << 8 | b << 12,
                ),
                (
                    Dropper {
                        facing,
                        triggered: bit,
                    },
                    22 | f << 8 | b << 12,
                ),
            ]);
            for extended in [false, true] {
                cases.push((
                    Piston {
                        facing,
                        sticky: bit,
                        extended,
                    },
                    18 | f << 8 | b << 12 | (extended as u64) << 13,
                ));
            }
        }
        for (mode, m) in [(ComparatorMode::Compare, 0), (ComparatorMode::Subtract, 1)] {
            cases.push((Comparator { mode, facing }, 6 | m << 8 | f << 9));
        }
    }
    for (mode, m) in [
        (PortMode::Input, 0),
        (PortMode::Output, 1),
        (PortMode::Bidirectional, 2),
    ] {
        cases.push((Port(mode), 23 | m << 8));
    }
    for output in [false, true] {
        cases.push((RedstonePort { output }, 26 | (output as u64) << 8));
    }
    cases
}

fn legacy_reason(block: BlockType) -> Option<&'static str> {
    match block {
        BlockType::Observer { .. } => Some("an observer"),
        BlockType::Piston { .. }
        | BlockType::PistonHead { .. }
        | BlockType::Slime
        | BlockType::Honey => Some("pistons"),
        BlockType::Container { .. } | BlockType::Hopper { .. } | BlockType::Dropper { .. } => {
            Some("items")
        }
        BlockType::Button { .. } => Some("a button"),
        BlockType::Alu | BlockType::Bus => Some("it holds ALUs"),
        _ => None,
    }
}

fn legacy_resident(block: BlockType) -> bool {
    matches!(
        block,
        BlockType::Piston { .. }
            | BlockType::PistonHead { .. }
            | BlockType::Container { .. }
            | BlockType::Hopper { .. }
            | BlockType::Dropper { .. }
    )
}

#[test]
fn shared_block_codes_preserve_every_native_variant_and_payload() {
    let cases = variants();
    for &(block, code) in &cases {
        assert_eq!(block.code(), code, "{block:?}");
        assert_eq!(block.kind(), (code & 255) as i32, "{block:?}");
        assert_eq!(YsBlockCode::ys_Kind(code as i32), block.kind());
    }
    eprintln!("{} exact native packed codes", cases.len());
}

#[test]
fn table_and_resident_selection_match_real_ordered_topologies() {
    let mut kinds = [BlockType::Air; 28];
    for (block, code) in variants() {
        kinds[(code & 255) as usize] = block;
    }
    let mut comparisons = 0;
    for &first in &kinds {
        for &second in &kinds {
            let mut vm = RedstoneVM::new(4);
            // Put later cell first, ensuring decisions follow active grid
            // order rather than insertion order.
            vm.set_block(1, 0, 0, second);
            vm.set_block(0, 0, 0, first);
            let reason = legacy_reason(first).or_else(|| legacy_reason(second));
            assert_eq!(vm.tabulable().err(), reason, "{first:?} {second:?}");
            assert_eq!(
                resident::supports_installed(&vm),
                legacy_resident(first) || legacy_resident(second)
            );
            comparisons += 1;
        }
    }
    let service = YsTableEligibility::new();
    assert_eq!(
        service.ys_Check(true, 100, |_| panic!("nested must not scan")),
        YsTableEligibility::k_NestedAlu
    );
    assert!(!service.ys_SupportsInventoryResident(true, 100, |_| panic!("nested must not scan")));
    assert_eq!(
        service.ys_Check(false, 0, |_| panic!("empty must not scan")),
        YsTableEligibility::k_Eligible
    );
    assert!(!service.ys_SupportsInventoryResident(false, 0, |_| panic!("empty must not scan")));
    assert_eq!(
        service.ys_Check(false, 100, |i| {
            assert_eq!(i, 0);
            12
        }),
        YsTableEligibility::k_Observer
    );
    assert!(service.ys_SupportsInventoryResident(false, 100, |i| {
        assert_eq!(i, 0);
        18
    }));
    eprintln!("{comparisons} exact real native topology pairs");
}
