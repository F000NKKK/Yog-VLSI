use super::*;
use yog_script_native::YsItemMoverTimer;

#[test]
fn generated_mover_timer_matches_every_host_byte() {
    for value in 0..=u8::MAX {
        let timer = YsItemMoverTimer::new(i32::from(value));
        assert_eq!(timer.ys_Pending(), value != 0);
        assert_eq!(timer.ys_HopperReady(), value <= 1);
        assert_eq!(timer.ys_DropperReady(), value == 1);
        assert_eq!(timer.ys_Next(), i32::from(value.saturating_sub(1)));
    }
}

fn chest() -> BlockType {
    BlockType::Container {
        slots: 1,
        solid: false,
        partner: None,
    }
}

#[test]
fn actual_hopper_timer_preserves_push_pull_order_and_power_gate() {
    for timer in 0..=u8::MAX {
        for powered in [false, true] {
            for blocked in [false, true] {
                let mut vm = RedstoneVM::new(8);
                vm.set_block(
                    1,
                    0,
                    0,
                    BlockType::Hopper {
                        facing: Facing::East,
                    },
                );
                vm.set_block(2, 0, 0, chest());
                vm.set_block(1, 1, 0, chest());
                vm.set_items(1, 0, 0, &[(0, "minecraft:stone".into(), 1)]);
                vm.set_items(1, 1, 0, &[(0, "minecraft:egg".into(), 1)]);
                if blocked {
                    vm.set_items(2, 0, 0, &[(0, "minecraft:stone".into(), 64)]);
                    vm.set_items(
                        1,
                        0,
                        0,
                        &(0..5)
                            .map(|slot| (slot, "minecraft:stone".into(), 64))
                            .collect::<Vec<_>>(),
                    );
                }
                if powered {
                    vm.set_block(0, 0, 0, BlockType::RedstoneBlock);
                }
                let index = vm.idx(1, 0, 0);
                assert_eq!(vm.received(index, true) > 0, powered);
                vm.get_mut(index).timer = timer;
                let initial = vm.inventories.clone();
                vm.move_items();
                if timer <= 1 && !powered && !blocked {
                    assert_eq!(vm.get(index).timer, 4);
                    assert_eq!(vm.items_at(2, 0, 0), [(0, "minecraft:stone".into(), 1)]);
                    assert_eq!(vm.items_at(1, 0, 0), [(0, "minecraft:egg".into(), 1)]);
                    assert!(vm.items_at(1, 1, 0).is_empty());
                } else {
                    assert_eq!(vm.get(index).timer, timer.saturating_sub(1));
                    assert_eq!(vm.inventories, initial);
                }
            }
        }
    }
}

#[test]
fn actual_dropper_only_transfers_on_expiry_and_advances_rng_once() {
    for timer in 0..=u8::MAX {
        let mut vm = RedstoneVM::new(8);
        vm.set_block(
            1,
            0,
            0,
            BlockType::Dropper {
                facing: Facing::East,
                triggered: false,
            },
        );
        vm.set_block(2, 0, 0, chest());
        vm.set_items(1, 0, 0, &[(0, "minecraft:iron_pickaxe".into(), 1)]);
        let index = vm.idx(1, 0, 0);
        vm.get_mut(index).timer = timer;
        let seed = vm.rng;
        vm.move_items();
        assert_eq!(vm.get(index).timer, timer.saturating_sub(1));
        if timer == 1 {
            assert_eq!(
                vm.rng,
                seed.wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407)
            );
            assert_eq!(
                vm.items_at(2, 0, 0),
                [(0, "minecraft:iron_pickaxe".into(), 1)]
            );
            assert!(vm.items_at(1, 0, 0).is_empty());
        } else {
            assert_eq!(vm.rng, seed);
            assert!(vm.items_at(2, 0, 0).is_empty());
            assert_eq!(
                vm.items_at(1, 0, 0),
                [(0, "minecraft:iron_pickaxe".into(), 1)]
            );
        }
    }
}
