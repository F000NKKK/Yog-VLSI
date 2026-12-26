use yog_script_native::YsInventoryRandomState;

#[test]
fn inventory_draw_preserves_seed_and_rank_for_every_slot_count() {
    let seeds = [0, 1, u64::MAX, 1 << 63, (1 << 63) - 1];
    let mut random = 0x9e37_79b9_7f4a_7c15u64;
    for seed in seeds.into_iter().chain((0..65_536).map(|_| {
        random = random
            .wrapping_mul(2862933555777941757)
            .wrapping_add(3037000493);
        random
    })) {
        let expected = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let actual = YsInventoryRandomState::new(seed as i64).ys_Advance();
        assert_eq!(actual.ys_Seed() as u64, expected);
        assert_eq!(actual.ys_Draw() as u64, expected >> 33);
        for count in 1..=255 {
            assert_eq!(
                actual.ys_Draw() as usize % count,
                (expected >> 33) as usize % count
            );
        }
    }
}
