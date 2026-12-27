use super::*;
use std::hint::black_box;

fn legacy_members(vm: &RedstoneVM, i: u32) -> Vec<u32> {
    let mut cells = vec![i];
    if let BlockType::Container {
        partner: Some(d), ..
    } = vm.get(i).block
        && let Some(p) = vm.at(i, d)
        && matches!(vm.get(p).block, BlockType::Container { partner: Some(back), .. } if back == d.opposite())
    {
        cells.push(p);
    }
    cells
}

fn legacy_fill(vm: &RedstoneVM, i: u32) -> u8 {
    let (mut sum, mut slots, mut any) = (0.0f32, 0usize, false);
    for c in legacy_members(vm, i) {
        for &(id, n) in vm.inventories.get(&c).into_iter().flatten() {
            slots += 1;
            if n > 0 {
                any = true;
                sum += n as f32 / max_stack(&vm.items[id as usize]) as f32;
            }
        }
    }
    if !any || slots == 0 {
        0
    } else {
        (1.0 + sum / slots as f32 * f32::from(MAX_POWER - 1)).floor() as u8
    }
}

fn legacy_insert(vm: &mut RedstoneVM, to: u32, item: u16) -> bool {
    let max = max_stack(&vm.items[item as usize]);
    let cells = legacy_members(vm, to);
    for pass in 0..2 {
        for &c in &cells {
            let Some(inv) = vm.inventories.get_mut(&c) else {
                continue;
            };
            if let Some(s) = inv.iter_mut().find(|s| {
                if pass == 0 {
                    s.1 > 0 && s.0 == item && s.1 < max
                } else {
                    s.1 == 0
                }
            }) {
                *s = (item, s.1 + 1);
                return true;
            }
        }
    }
    false
}

fn legacy_transfer(vm: &mut RedstoneVM, from: u32, to: Option<u32>, random: bool) -> bool {
    let Some(inv) = vm.inventories.get(&from) else {
        return false;
    };
    let mut full: Vec<usize> = inv
        .iter()
        .enumerate()
        .filter(|(_, s)| s.1 > 0)
        .map(|(k, _)| k)
        .collect();
    if random && !full.is_empty() {
        vm.rng = vm
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let pick = (vm.rng >> 33) as usize % full.len();
        full = vec![full[pick]];
    }
    for slot in full {
        let item = vm.inventories[&from][slot].0;
        if to.is_none_or(|to| legacy_insert(vm, to, item)) {
            if let Some(s) = vm.inventories.get_mut(&from).and_then(|v| v.get_mut(slot)) {
                s.1 -= 1;
            }
            return true;
        }
    }
    false
}

fn chest(slots: u8, partner: Option<Facing>) -> BlockType {
    BlockType::Container {
        slots,
        partner,
        solid: false,
    }
}

fn fixture(seed: u64) -> (RedstoneVM, [u32; 7]) {
    let mut vm = RedstoneVM::new(8);
    vm.set_block(0, 0, 0, chest(27, Some(Facing::East)));
    vm.set_block(1, 0, 0, chest(27, Some(Facing::West)));
    vm.set_block(2, 0, 0, chest(0, Some(Facing::East)));
    vm.set_block(3, 0, 0, chest(1, None));
    vm.set_block(
        4,
        0,
        0,
        BlockType::Hopper {
            facing: Facing::West,
        },
    );
    vm.set_block(
        5,
        0,
        0,
        BlockType::Dropper {
            facing: Facing::West,
            triggered: false,
        },
    );
    for item in ["minecraft:stone", "minecraft:egg", "minecraft:iron_pickaxe"] {
        vm.item_index(item);
    }
    vm.rng = seed;
    let ids = std::array::from_fn(|i| vm.idx(i as u32, 0, 0));
    let mut data = seed;
    for &id in &ids {
        if let Some(inv) = vm.inventories.get_mut(&id) {
            for (slot, (item, count)) in inv.iter_mut().enumerate() {
                data = data
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                *item = ((data >> 33) % 3) as u16;
                *count = match (seed % 11, slot % 4) {
                    (0, _) => 0,
                    (1, _) => max_stack(&vm.items[*item as usize]),
                    (2, _) => 255,
                    (_, 0) => 0,
                    _ => (data >> 40) as u8 % 65,
                };
            }
        }
    }
    (vm, ids)
}

#[test]
fn inventory_transfer_matches_previous_slot_order_and_rng() {
    let mut cases = 0;
    for seed in 0u64..128 {
        let (mut actual, ids) = fixture(seed.wrapping_mul(0x9E3779B97F4A7C15));
        let mut reference = actual.clone();
        let mut random = seed ^ u64::MAX;
        for _ in 0..128 {
            random = random
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let from = ids[((random >> 33) % 7) as usize];
            let to = ids.get(((random >> 40) % 8) as usize).copied();
            let choose = random & (1 << 20) != 0;
            assert_eq!(
                actual.transfer(from, to, choose),
                legacy_transfer(&mut reference, from, to, choose)
            );
            assert_eq!(actual.rng, reference.rng);
            assert_eq!(actual.inventories, reference.inventories);
            for &id in &ids {
                assert_eq!(actual.fill(id), legacy_fill(&reference, id));
            }
            cases += 1;
        }
    }
    assert_eq!(cases, 16384);
}

#[test]
#[ignore = "local release benchmark, not a CI assertion"]
fn inventory_hot_path_cost() {
    let (mut base, ids) = fixture(7);
    let from = ids[4];
    let to = ids[0];
    // Full destination: first-mode retries all eligible source slots;
    // random-mode chooses exactly one and advances RNG even on failure.
    for &id in &[ids[0], ids[1]] {
        base.inventories.get_mut(&id).unwrap().fill((0, 64));
    }
    base.inventories.get_mut(&from).unwrap().fill((1, 1));
    fn measure(base: &RedstoneVM, from: u32, to: u32, mode: usize, old: bool) -> f64 {
        let mut vm = base.clone();
        let n = 65536usize;
        let start = std::time::Instant::now();
        for _ in 0..n {
            match (mode, old) {
                (0, true) => {
                    black_box(legacy_fill(black_box(&vm), black_box(to)));
                }
                (0, false) => {
                    black_box(black_box(&vm).fill(black_box(to)));
                }
                (1, true) => {
                    black_box(legacy_transfer(black_box(&mut vm), from, Some(to), false));
                }
                (1, false) => {
                    black_box(black_box(&mut vm).transfer(from, Some(to), false));
                }
                (2, true) => {
                    black_box(legacy_transfer(black_box(&mut vm), from, Some(to), true));
                }
                (2, false) => {
                    black_box(black_box(&mut vm).transfer(from, Some(to), true));
                }
                (_, true) => {
                    black_box(legacy_transfer(black_box(&mut vm), from, Some(to), false));
                    black_box(legacy_transfer(black_box(&mut vm), to, Some(from), false));
                }
                (_, false) => {
                    black_box(black_box(&mut vm).transfer(from, Some(to), false));
                    black_box(black_box(&mut vm).transfer(to, Some(from), false));
                }
            }
        }
        start.elapsed().as_nanos() as f64 / n as f64
    }
    let mut available = base.clone();
    for &id in &[ids[0], ids[1]] {
        available.inventories.get_mut(&id).unwrap().fill((1, 0));
    }
    for (mode, label) in [
        (0, "paired fill"),
        (1, "blocked hopper"),
        (2, "blocked random"),
        (3, "successful transfer pair"),
    ] {
        let board = if mode == 3 { &available } else { &base };
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..7 {
            for before in [round % 2 == 0, round % 2 != 0] {
                let t = measure(board, from, to, mode, before);
                if before { old.push(t) } else { new.push(t) }
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("{label}: {:.3} -> {:.3} ns/operation", old[3], new[3]);
    }
}

#[test]
fn generated_container_fill_preserves_f32_bits_and_saturating_signal() {
    use yog_script_native::YsContainerFill;
    // A single native block has a u8 slot count and a double chest has at
    // most two halves. Include malformed/legacy overfilled inventory bytes.
    for seed in 0u64..4096 {
        let mut state = YsContainerFill::new(0.0, 0);
        let mut sum = 0.0f32;
        let mut any = false;
        let mut random = seed;
        for slot in 0..=(seed % 510) {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let count = (random >> 32) as u8;
            let maximum = [1u8, 16, 64][((random >> 40) % 3) as usize];
            if count > 0 {
                any = true;
                sum += f32::from(count) / f32::from(maximum);
            }
            state = if count > 0 {
                state.ys_AddFilled(i32::from(count), i32::from(maximum))
            } else {
                state.ys_AddEmpty()
            };
            assert_eq!(state.ys_Sum().to_bits(), sum.to_bits());
            assert_eq!(state.ys_Slots(), (slot + 1) as i32);
            assert_eq!(state.ys_HasItems(), any);
            let expected = if any {
                1.0 + sum / (slot + 1) as f32 * f32::from(MAX_POWER - 1)
            } else {
                0.0
            };
            let actual = state.ys_Signal(i32::from(MAX_POWER));
            assert_eq!(actual.to_bits(), expected.to_bits());
            assert_eq!(actual.floor() as u8, expected.floor() as u8);
        }
    }
    let empty = YsContainerFill::new(0.0, 0);
    assert_eq!(empty.ys_Signal(i32::from(MAX_POWER)), 0.0);
    assert_eq!(empty.ys_AddEmpty().ys_Signal(i32::from(MAX_POWER)), 0.0);
    assert_eq!(
        empty
            .ys_AddFilled(255, 1)
            .ys_Signal(i32::from(MAX_POWER))
            .floor() as u8,
        u8::MAX
    );
}
