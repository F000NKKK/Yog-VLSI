use yog_script_native::YsJournalBudget;

#[test]
fn journal_budget_matches_native_saturation_and_limit_changes() {
    for tier in [0, 1, 31, 32, 33, u32::MAX] {
        let mut budget = YsJournalBudget::new(u64::MAX, tier);
        let mut words = 0u64;
        let mut steps = 0u32;
        let mut limit = u64::MAX;
        let mut random = 0x594f475343617374u64;
        for index in 0..65536 {
            random = random
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            if index % 17 == 0 {
                budget.ys_Clear();
                words = 0;
                steps = 0;
            }
            if index % 7 == 0 {
                limit = if index % 2 == 0 {
                    random
                } else {
                    random & 0xffff
                };
                budget.ys_ResetLimit(limit);
            }
            assert_eq!(budget.ys_Due(), words >= limit || steps >= tier.max(32));
            let update_words = (random as i32) & i32::MAX;
            let reply_words = random.rotate_left(27);
            let step_budget = (random >> 32) as u32;
            let new_tick = random & 1 != 0;
            budget.ys_Record(update_words, reply_words, step_budget, new_tick);
            words = words
                .saturating_add(update_words as u64)
                .saturating_add(reply_words)
                .saturating_add(1 + u64::from(new_tick));
            steps = steps.saturating_add(step_budget);
            assert_eq!(budget.ys_Words(), words);
            assert_eq!(budget.ys_Steps(), u64::from(steps));
            assert_eq!(budget.ys_Due(), words >= limit || steps >= tier.max(32));
        }
    }
}

#[test]
fn journal_budget_preserves_zero_frame_and_minimum_step_limit() {
    let mut budget = YsJournalBudget::new(0, 1);
    assert!(budget.ys_Due());
    budget.ys_ResetLimit(100);
    assert!(!budget.ys_Due());
    budget.ys_Record(4, 5, 31, false);
    assert_eq!(budget.ys_Words(), 10);
    assert_eq!(budget.ys_Steps(), 31);
    assert!(!budget.ys_Due());
    budget.ys_Record(0, 0, 1, true);
    assert_eq!(budget.ys_Words(), 12);
    assert!(budget.ys_Due());
    budget.ys_Clear();
    assert!(!budget.ys_Due());
    budget.ys_ResetLimit(1);
    budget.ys_Record(0, 0, 0, false);
    assert!(budget.ys_Due());
    budget.ys_Clear();
    assert!(!budget.ys_Due());
}
