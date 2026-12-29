use std::cell::RefCell;
use yog_script_native::{YsTableAnalysis, YsTableAnalysisOutcome, YsTableAnalysisStep};

#[derive(Clone, Copy, Debug)]
struct Scenario {
    width: i32,
    target: i32,
    every: i32,
    fail_at: i32,
    slow_at: i32,
}

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Transition(i32, i32),
    Forecast(i64, i64),
}

struct Probe {
    scenario: Scenario,
    known: i32,
    attempted: i32,
    rows: i32,
    trace: Vec<Event>,
}

impl Probe {
    fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            known: 1,
            attempted: 0,
            rows: 0,
            trace: Vec::new(),
        }
    }

    fn transition(&mut self, state: i32, mask: i32) -> YsTableAnalysisStep {
        self.trace.push(Event::Transition(state, mask));
        self.attempted += 1;
        if self.attempted == self.scenario.fail_at {
            return YsTableAnalysisStep::new(false, self.known);
        }
        if self.known < self.scenario.target && self.attempted % self.scenario.every == 0 {
            self.known += 1;
        }
        YsTableAnalysisStep::new(true, self.known)
    }

    fn forecast(&mut self, total: i64, done: i64) -> bool {
        self.trace.push(Event::Forecast(total, done));
        self.rows += 1;
        self.rows != self.scenario.slow_at
    }
}

// Previous state-major traversal, including its whole-row forecast.
fn previous(probe: &mut Probe) -> (i32, i32) {
    let width = probe.scenario.width;
    let mut state = 0;
    let mut done = 0;
    while state < probe.known {
        for mask in 0..width {
            if !probe.transition(state, mask).ys_Settled() {
                return (1, probe.known);
            }
            done += 1;
        }
        state += 1;
        let total = i64::from(probe.known) * i64::from(width);
        if total > 4096 {
            return (2, probe.known);
        }
        if !probe.forecast(total, done) {
            return (3, probe.known);
        }
    }
    (0, probe.known)
}

fn actual(probe: &RefCell<Probe>, width: i32) -> YsTableAnalysisOutcome {
    YsTableAnalysis::new().ys_Explore(
        width,
        |state, mask| probe.borrow_mut().transition(state, mask),
        |total, done| probe.borrow_mut().forecast(total, done),
    )
}

#[test]
fn exploration_matches_every_ordered_transition_and_forecast() {
    let mut cases = 0;
    let mut events = 0;
    for bits in 0..=12 {
        let width = 1 << bits;
        let capacity = 4096 / width;
        for target in [1, 2, capacity, capacity + 1, capacity + width] {
            for every in [1, 2, width + 1] {
                for (fail_at, slow_at) in [
                    (0, 0),
                    (1, 0),
                    (width, 0),
                    (width + 1, 0),
                    (0, 1),
                    (0, 2),
                    (0, capacity),
                    (width + 1, 1),
                ] {
                    let scenario = Scenario {
                        width,
                        target,
                        every,
                        fail_at,
                        slow_at,
                    };
                    let mut expected = Probe::new(scenario);
                    let oracle = previous(&mut expected);
                    let probe = RefCell::new(Probe::new(scenario));
                    let outcome = actual(&probe, width);
                    let probe = probe.into_inner();
                    assert_eq!(
                        (outcome.ys_Reason(), outcome.ys_KnownStates()),
                        oracle,
                        "{scenario:?}"
                    );
                    assert_eq!(probe.trace, expected.trace, "{scenario:?}");
                    cases += 1;
                    events += probe.trace.len();
                }
            }
        }
    }
    eprintln!("{cases} exploration scenarios; {events} exact transition/forecast callbacks");
}

#[test]
fn exploration_never_forecasts_an_unsettled_or_oversized_row() {
    let policy = YsTableAnalysis::new();
    let result = policy.ys_Explore(
        4096,
        |_, _| YsTableAnalysisStep::new(true, 2),
        |_, _| panic!("over-limit row must not forecast"),
    );
    assert_eq!(
        (result.ys_Reason(), result.ys_KnownStates()),
        (YsTableAnalysis::k_TooManyTransitions, 2)
    );

    let mut seen = 0;
    let result = policy.ys_Explore(
        4096,
        |state, mask| {
            assert_eq!(state, 0);
            assert_eq!(mask, seen);
            seen += 1;
            YsTableAnalysisStep::new(mask != 17, 1)
        },
        |_, _| panic!("unsettled row must not forecast"),
    );
    assert_eq!(seen, 18);
    assert_eq!(result.ys_Reason(), YsTableAnalysis::k_Unsettled);
}
