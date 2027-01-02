use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use yog_script_native::YsResidentJournal;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Begin,
    Input(i32, i32),
    Settle(u32),
}

#[test]
fn journal_replay_preserves_order_match_and_last_steps() {
    let mut random = 0x594f475343617374u64;
    let mut journal = YsResidentJournal::new(u64::MAX, u32::MAX);
    for case in 0..1024 {
        let mut events = Vec::new();
        let mut replies = Vec::new();
        let mut matched = true;
        let mut words = 0u64;
        let mut steps = 0u32;
        for frame in 0..7 {
            random = random
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let budget = (random >> 32) as u32;
            let tick = random & 1 != 0;
            let updates = [random as i32, 255, -1, 16, 3, 0, 99][..(case + frame) % 8].to_vec();
            let reply = match (case + frame) % 4 {
                0 => vec![],
                1 => vec![budget as i32],
                _ => vec![budget as i32, 1, -1, 15],
            };
            let mut expected = reply.clone();
            if (case + frame).is_multiple_of(13) {
                expected.push(99);
                matched = false;
            }
            words += updates.len() as u64 + expected.len() as u64 + 1 + u64::from(tick);
            steps = steps.saturating_add(budget);
            if tick {
                events.push(Event::Begin);
            }
            for &[id, level] in updates.as_chunks::<2>().0 {
                events.push(Event::Input(id, level));
            }
            events.push(Event::Settle(budget));
            replies.push(reply);
            journal.ys_Record(updates, budget, tick, expected);
        }
        assert_eq!(journal.ys_Count(), 7);
        assert_eq!(journal.ys_Words(), words);
        assert_eq!(journal.ys_Steps(), u64::from(steps));
        let last = replies.last().and_then(|reply| reply.first()).copied();
        let seen = RefCell::new(Vec::new());
        let mut replies = replies.into_iter();
        let report = journal.ys_Replay(
            || seen.borrow_mut().push(Event::Begin),
            |id, level| seen.borrow_mut().push(Event::Input(id, level)),
            |budget| {
                seen.borrow_mut().push(Event::Settle(budget));
                replies.next().unwrap()
            },
        );
        assert_eq!(seen.into_inner(), events);
        assert!(replies.next().is_none());
        assert_eq!(report.ys_Matched(), matched);
        assert_eq!(report.ys_HasLastSteps(), last.is_some());
        assert_eq!(report.ys_LastSteps(), last.unwrap_or(0));
        assert_eq!(journal.ys_Count(), 0);
        assert_eq!(journal.ys_Words(), 0);
        assert_eq!(journal.ys_Steps(), 0);
    }
}

#[test]
fn journal_fault_consumes_entries_but_retains_budget_until_success() {
    let mut journal = YsResidentJournal::new(8, 1);
    journal.ys_Record(vec![4, 9], 7, true, vec![7, 0]);
    journal.ys_Record(vec![6, 12], 8, false, vec![8, 0]);
    journal.ys_Record(vec![8, 15], 9, true, vec![9, 0]);
    assert!(journal.ys_Due());
    let words = journal.ys_Words();
    let steps = journal.ys_Steps();
    let mut applied = Vec::new();
    let fault = catch_unwind(AssertUnwindSafe(|| {
        journal.ys_Replay(
            || {},
            |_, _| {},
            |budget| {
                applied.push(budget);
                if budget == 8 {
                    panic!("native fault");
                }
                vec![budget as i32, 0]
            },
        );
    }));
    assert!(fault.is_err());
    assert_eq!(applied, [7, 8]);
    assert_eq!(journal.ys_Count(), 0);
    assert_eq!(journal.ys_Words(), words);
    assert_eq!(journal.ys_Steps(), steps);
    assert!(journal.ys_Due());
    journal.ys_ResetLimit(u64::MAX);
    assert!(!journal.ys_Due());
    let empty = journal.ys_Replay(
        || panic!("empty begin"),
        |_, _| panic!("empty input"),
        |_| panic!("empty settle"),
    );
    assert!(empty.ys_Matched());
    assert!(!empty.ys_HasLastSteps());
    assert_eq!(journal.ys_Words(), 0);
    assert_eq!(journal.ys_Steps(), 0);
    journal.ys_Record(vec![], u32::MAX, false, vec![i32::MIN]);
    let actual = journal.ys_Replay(|| {}, |_, _| {}, |_| vec![i32::MIN]);
    assert!(actual.ys_Matched());
    assert_eq!(actual.ys_LastSteps() as u32, 0x80000000);
}
