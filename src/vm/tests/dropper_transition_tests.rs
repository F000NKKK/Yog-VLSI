use super::*;
use yog_script_native::YsDropperTransition;

#[test]
fn native_dropper_timer_matches_every_host_byte_and_edge() {
    for old in [false, true] {
        for powered in [false, true] {
            for timer in 0..=u8::MAX {
                for delay in 0..=u8::MAX {
                    let state = YsDropperTransition::new(old, powered, i32::from(timer));
                    assert_eq!(
                        state.ys_NextTimer(i32::from(delay)),
                        i32::from(if powered && !old { delay } else { timer })
                    );
                }
            }
        }
    }
}

#[test]
fn dropper_rearms_after_power_falls_without_losing_pending_item() {
    let mut vm = RedstoneVM::new(16);
    vm.set_block(
        1,
        0,
        0,
        BlockType::Dropper {
            facing: Facing::East,
            triggered: false,
        },
    );
    vm.set_items(1, 0, 0, &[(0, "minecraft:stone".into(), 3)]);
    vm.set_block(
        2,
        0,
        0,
        BlockType::Container {
            slots: 27,
            solid: false,
            partner: None,
        },
    );
    vm.set_block(0, 0, 0, LEVER_ON);
    vm.step();
    vm.set_block(0, 0, 0, BlockType::Air);
    for _ in 0..6 {
        vm.step();
    }
    assert_eq!(vm.items_at(2, 0, 0), [(0, "minecraft:stone".into(), 1)]);
    vm.set_block(0, 0, 0, LEVER_ON);
    for _ in 0..6 {
        vm.step();
    }
    assert_eq!(vm.items_at(2, 0, 0), [(0, "minecraft:stone".into(), 2)]);
    assert_eq!(vm.items_at(1, 0, 0), [(0, "minecraft:stone".into(), 1)]);
}
