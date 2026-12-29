use super::*;
use yog_script_native::{YsObserverFingerprint, YsObserverTransition};

#[test]
fn observer_fingerprint_preserves_all_bits_and_structural_power() {
    let mut code = 0x8000_0000_ffff_ffffu64;
    for _ in 0..65_536 {
        for power in [0u8, 1, 15, 127, 255] {
            let encoded =
                YsObserverFingerprint::new(code as i32, (code >> 32) as i32, i32::from(power))
                    .ys_Encode() as u32;
            assert_eq!(
                encoded,
                ((code ^ code >> 32) as u32).wrapping_mul(0x9E37_79B9) ^ (u32::from(power) << 24)
            );
        }
        code = code.wrapping_mul(6364136223846793005).wrapping_add(1);
    }
    for block in [
        BlockType::Air,
        BlockType::Solid,
        BlockType::Transparent,
        BlockType::Immovable,
        BlockType::RedstoneWire,
        BlockType::Source { power: 15 },
        BlockType::Container {
            slots: 255,
            solid: true,
            partner: Some(Facing::Up),
        },
        BlockType::Alu,
        BlockType::Bus,
        BlockType::Observer {
            facing: Facing::West,
        },
    ] {
        for power in 0..=u8::MAX {
            let mut cell = Cell::new(block);
            cell.power = power;
            let shown = if matches!(
                block,
                BlockType::Air | BlockType::Solid | BlockType::Transparent | BlockType::Immovable
            ) {
                0
            } else {
                u32::from(power)
            };
            let code = block.code();
            assert_eq!(
                cell.looks(),
                ((code ^ code >> 32) as u32).wrapping_mul(0x9E37_79B9) ^ (shown << 24)
            );
        }
    }
}

#[test]
fn observer_transition_matches_original_for_every_power_byte() {
    for previous in [0, 1, i32::MAX, i32::MIN, -1] {
        for current in [0, 1, i32::MAX, i32::MIN, -1] {
            for power in 0..=u8::MAX {
                for initialized in [false, true] {
                    let model = YsObserverTransition::new(previous, current, i32::from(power));
                    assert_eq!(
                        model.ys_NextPower(initialized, 15),
                        if initialized && previous != current && power == 0 {
                            15
                        } else {
                            0
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn observer_remembers_changes_during_pulse_without_retriggering() {
    let mut vm = RedstoneVM::new(16);
    vm.set_block(
        1,
        0,
        0,
        BlockType::Observer {
            facing: Facing::East,
        },
    );
    for (input, expected) in [(1, 0), (2, 15), (3, 0), (3, 0), (4, 15), (4, 0)] {
        vm.set_block(2, 0, 0, BlockType::Source { power: input });
        vm.step();
        assert_eq!(vm.cell(1, 0, 0).power, expected);
        assert_eq!(vm.cell(1, 0, 0).watched, vm.cell(2, 0, 0).looks());
    }
}
