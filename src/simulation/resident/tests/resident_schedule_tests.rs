use std::cell::RefCell;
use yog_script_native::{YsResidentStepSchedule, YsResidentTickState, YsSimulationStepSchedule};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Advance(u32),
    Pending(bool),
    Expired(bool),
}

struct Trace {
    events: Vec<Event>,
    pending: bool,
    short_at: usize,
    expire_at: usize,
    advances: usize,
    deadlines: usize,
}

impl Trace {
    fn new(pending: bool, short_at: usize, expire_at: usize) -> Self {
        Self {
            events: Vec::new(),
            pending,
            short_at,
            expire_at,
            advances: 0,
            deadlines: 0,
        }
    }

    fn advance(&mut self, chunk: u32) -> u32 {
        self.events.push(Event::Advance(chunk));
        self.pending = false;
        if chunk == 0 {
            return 0;
        }
        self.advances += 1;
        if self.advances == self.short_at {
            chunk - 1
        } else {
            chunk
        }
    }

    fn pending(&mut self) -> bool {
        self.events.push(Event::Pending(self.pending));
        self.pending
    }

    fn expired(&mut self) -> bool {
        self.deadlines += 1;
        let expired = self.deadlines == self.expire_at;
        self.events.push(Event::Expired(expired));
        expired
    }
}

/// Historical Rust scheduling policy, retained as an independent test oracle.
fn reference(trace: &mut Trace, budget: u32, transient: bool, final_values: bool) -> u32 {
    if transient {
        trace.advance(0);
    }
    if budget == 0 {
        if final_values || trace.pending() {
            trace.advance(0);
        }
        return 0;
    }
    reference_native(trace, budget)
}

fn reference_native(trace: &mut Trace, budget: u32) -> u32 {
    let mut done = 0;
    while done < budget {
        let chunk = (budget - done).min(32);
        let steps = trace.advance(chunk);
        done += steps;
        if steps < chunk || trace.expired() {
            break;
        }
    }
    done
}

fn compare(
    budget: u32,
    transient: bool,
    final_values: bool,
    pending: bool,
    short: usize,
    expired: usize,
) {
    // Limit only the synthetic harness's huge-budget cases by scheduling
    // an actual deadline. The production loop has no added cap.
    let expired = if budget > 128 && expired == 0 {
        4
    } else {
        expired
    };
    let mut expected = Trace::new(pending, short, expired);
    let actual = RefCell::new(Trace::new(pending, short, expired));
    let schedule = YsResidentStepSchedule::new(budget, transient, final_values);
    let result = schedule.ys_Run(
        |chunk| actual.borrow_mut().advance(chunk as u32) as i32,
        || actual.borrow_mut().pending(),
        || actual.borrow_mut().expired(),
    );
    let answer = reference(&mut expected, budget, transient, final_values);
    assert_eq!(result, i64::from(answer));
    let actual = actual.into_inner();
    assert_eq!(actual.events, expected.events);
    assert_eq!(actual.pending, expected.pending);
}

#[test]
fn resident_step_schedule_preserves_complete_callback_order() {
    for budget in [0, 1, 2, 31, 32, 33, 63, 64, 65, 127, 128, u32::MAX] {
        for mask in 0..8 {
            for short in 0..5 {
                for expired in 0..5 {
                    compare(
                        budget,
                        mask & 1 != 0,
                        mask & 2 != 0,
                        mask & 4 != 0,
                        short,
                        expired,
                    );
                }
            }
        }
    }
}

#[test]
fn resident_tick_state_matches_inventory_and_nested_coalescing() {
    for nested in [false, true] {
        let mut tick = YsResidentTickState::new(nested);
        let mut expected = false;
        assert_eq!(tick.ys_Nested(), nested);
        let mut random = 0x594f475343617374u64;
        for _ in 0..65536 {
            random = random
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            match (random >> 32) % 4 {
                0 | 1 => {
                    tick.ys_Request();
                    if nested {
                        expected = true;
                    }
                }
                2 => assert_eq!(tick.ys_Take(), std::mem::take(&mut expected)),
                _ => assert_eq!(tick.ys_Pending(), expected),
            }
            assert_eq!(tick.ys_Pending(), expected);
        }
    }
}

#[test]
fn shared_simulation_schedule_does_not_observe_pending_or_deadline_at_zero_budget() {
    for budget in [0, 1, 2, 31, 32, 33, 63, 64, 65, 127, 128, u32::MAX] {
        for short in 0..5 {
            for expired in 0..5 {
                let expired = if budget > 128 && expired == 0 {
                    4
                } else {
                    expired
                };
                let mut expected = Trace::new(false, short, expired);
                let actual = RefCell::new(Trace::new(false, short, expired));
                let schedule = YsSimulationStepSchedule::new(budget);
                let result = schedule.ys_Run(
                    |chunk| actual.borrow_mut().advance(chunk as u32) as i32,
                    || actual.borrow_mut().expired(),
                );
                assert_eq!(result, i64::from(reference_native(&mut expected, budget)));
                assert_eq!(actual.into_inner().events, expected.events);
            }
        }
    }
}
