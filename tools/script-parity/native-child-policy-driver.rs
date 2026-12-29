include!("child-policy-generated.rs");
use std::cell::Cell;

fn expected(mask: u64, budget: i64, used: i64) -> ([i64; 5], i64) {
    if mask & 1 == 0 {
        return ([1, 0, 0, 0, budget], 0);
    }
    if mask & 2 != 0 {
        return ([1, 0, 0, 0, budget], 1);
    }
    if mask & 4 == 0 {
        return ([0, 0, 0, 0, budget], 12);
    }
    if budget == 0 {
        return ([1, 0, 1, 0, budget], 12);
    }
    if used < 0 || used > budget {
        return ([0, 0, 0, 0, budget], 123);
    }
    let settled = used < budget;
    (
        [1, 1, i64::from(!settled), i64::from(settled), budget - used],
        123,
    )
}

fn check(policy: &YsNestedChildStepPolicy, mask: u64, budget: i64, used: i64, digest: &mut u64) {
    let events = Cell::new(0);
    let r = policy.ys_Run(
        mask & 1 != 0,
        budget,
        || {
            events.set(events.get() * 10 + 1);
            mask & 2 != 0
        },
        || {
            events.set(events.get() * 10 + 2);
            mask & 4 != 0
        },
        |offered| {
            assert_eq!(offered, budget);
            events.set(events.get() * 10 + 3);
            used
        },
    );
    let actual = [
        i64::from(r.ys_Success()),
        i64::from(r.ys_Stepped()),
        i64::from(r.ys_Pending()),
        i64::from(r.ys_Settled()),
        r.ys_Left(),
    ];
    let (wanted, trace) = expected(mask, budget, used);
    assert_eq!(actual, wanted);
    assert_eq!(events.get(), trace);
    for value in actual.into_iter().chain([trace]) {
        *digest = (*digest ^ value as u64).wrapping_mul(1099511628211);
    }
}

fn main() {
    let policy = YsNestedChildStepPolicy::new();
    let mut digest = 0xcbf29ce484222325u64;
    let mut cases = 0;
    for budget in [
        0,
        1,
        2,
        127,
        255,
        i64::from(i32::MAX),
        i64::from(i32::MAX) + 1,
        i64::from(u32::MAX),
    ] {
        for mask in 0..8 {
            for used in [-1, 0, 1, budget - 1, budget, budget + 1] {
                check(&policy, mask, budget, used, &mut digest);
                cases += 1;
            }
        }
    }
    let mut seed = 0x7d74ef9a95c32u64;
    for i in 0..8192 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let budget = (seed >> 32) as i64;
        let used = match i % 6 {
            0 => -1,
            1 => 0,
            2 => budget - 1,
            3 => budget,
            4 => budget + 1,
            _ => budget / 2,
        };
        check(&policy, seed & 7, budget, used, &mut digest);
        cases += 1;
    }
    println!("PASS: {cases} child decisions, exact callback order, digest {digest:x}");
}
