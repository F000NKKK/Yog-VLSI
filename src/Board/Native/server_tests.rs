use super::*;

#[test]
fn watchers_send_only_their_current_opening_and_resend_after_reconnect() {
    let alu = AluId {
        dimension: String::new(),
        x: 0,
        y: 0,
        z: 0,
    };
    let board = Board::new(Tier::ALL[0]);
    let view = board.view(&alu);
    let mut watching = Watching::new(alu.clone());
    assert!(watching.frame(view.clone()).is_none());
    watching.watch(1);
    let first = watching.frame(view.clone()).unwrap();
    assert_eq!(
        first,
        BoardFrame {
            session: 1,
            view: view.clone()
        }
    );
    assert!(watching.frame(view.clone()).is_none());
    watching.watch(2);
    let second = watching.frame(view.clone()).unwrap();
    assert_eq!(
        second,
        BoardFrame {
            session: 2,
            view: view.clone()
        }
    );
    watching.last = None;
    assert_eq!(watching.frame(view.clone()).unwrap(), second);
    let other = Watching::new(AluId { x: 1, ..alu });
    assert_eq!(other.session.ys_Current(), None);
    assert!(other.last.is_none());
}

#[test]
fn authored_tick_schedule_matches_rotating_order_and_duration_shares() {
    use std::{cell::Cell, time::Duration};

    let schedule = YsBoardTickSchedule::new();
    let ticks = [0, 1, 3, 4, 9, 10, 11, 127, 128, 1 << 63, u64::MAX];
    let mut visits = 0;
    for tick in ticks {
        assert_eq!(schedule.ys_SyncDue(tick), tick % 10 == 0);
        assert_eq!(schedule.ys_SendDue(tick), tick % 4 == 0);
        for count in 0..=128 {
            let mut expected = (0..count).collect::<Vec<_>>();
            expected.rotate_left((tick % (count.max(1) as u64)) as usize);
            for (start, increment) in [(0, 0), (0, 123_457), (9_999_999, 13), (i64::MAX, 0)] {
                let elapsed = |index: usize| start + increment * index as i64;
                let reads = Cell::new(0);
                let mut actual = Vec::new();
                schedule.ys_Run(
                    tick,
                    count as i64,
                    || {
                        let index = reads.get();
                        reads.set(index + 1);
                        elapsed(index)
                    },
                    |index, share| {
                        assert_eq!(reads.get(), actual.len() + 1);
                        let left = count - actual.len();
                        let spent = Duration::from_nanos(elapsed(actual.len()) as u64);
                        let expected_share =
                            Duration::from_millis(10).saturating_sub(spent) / left as u32;
                        assert_eq!(share as u128, expected_share.as_nanos());
                        actual.push(index as usize);
                    },
                );
                assert_eq!(actual, expected);
                assert_eq!(reads.get(), count);
                visits += count;
            }
        }
    }
    assert_eq!(visits, 363_264);
}

#[test]
fn shared_screen_session_matches_unsigned_generation_and_lazy_frame_rules() {
    use std::cell::Cell;
    let mut actual = YsBoardScreenSession::new();
    let mut generation = 0u64;
    let mut active = false;
    let mut state = 0x1234_5678_9abc_def0u64;
    let boundaries = [0, 1, u64::MAX - 1, u64::MAX, 1u64 << 63, (1u64 << 63) - 1];
    let mut comparisons = 0;
    for i in 0..65_536usize {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let id = if i % 3 == 0 {
            boundaries[(i / 3) % boundaries.len()]
        } else {
            state
        };
        match (state >> 60) % 4 {
            0 => {
                generation = generation.wrapping_add(1);
                active = true;
                assert_eq!(actual.ys_Open(), generation);
            }
            1 => {
                generation = id;
                active = true;
                actual.ys_Watch(id);
            }
            2 => {
                assert_eq!(actual.ys_Close(), active.then_some(generation));
                active = false;
            }
            _ => {}
        }
        assert_eq!(actual.ys_IsOpen(), active);
        assert_eq!(actual.ys_Current(), active.then_some(generation));
        for candidate in [generation, generation.wrapping_add(1), id, 0, u64::MAX] {
            let matches = active && generation == candidate;
            assert_eq!(actual.ys_Matches(candidate), matches);
            for choice in [false, true] {
                let reads = Cell::new(0);
                assert_eq!(
                    actual.ys_Accept(candidate, || {
                        reads.set(reads.get() + 1);
                        choice
                    }),
                    matches && choice
                );
                assert_eq!(reads.get(), i32::from(matches));
                reads.set(0);
                assert_eq!(
                    actual.ys_Frame(|| {
                        reads.set(reads.get() + 1);
                        choice
                    }),
                    (active && !choice).then_some(generation)
                );
                assert_eq!(reads.get(), i32::from(active));
                comparisons += 2;
            }
        }
    }
    assert_eq!(comparisons, 1_310_720);
}

#[test]
fn stale_unwatch_does_not_remove_a_new_session_even_when_it_wraps_to_zero() {
    let key = "test-screen-watch-wrap";
    let alu = AluId {
        dimension: "test".into(),
        x: 0,
        y: 1,
        z: 2,
    };
    let view = Board::new(Tier::Wood).view(&alu);
    let mut watching = Watching::new(alu);
    watching.watch(u64::MAX);
    assert_eq!(watching.frame(view.clone()).unwrap().session, u64::MAX);
    watching.watch(0);
    assert_eq!(watching.frame(view.clone()).unwrap().session, 0);
    assert!(watching.frame(view).is_none());
    WATCHERS.lock().insert(key.into(), watching);
    unwatch(key, u64::MAX);
    assert!(WATCHERS.lock().get(key).unwrap().session.ys_Matches(0));
    unwatch(key, 0);
    assert!(!WATCHERS.lock().contains_key(key));
}
