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
    assert_eq!(other.session, None);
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
