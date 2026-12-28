use super::super::RedstoneVM;
use super::batch_host;
use yog_script_native::YsSimulationBatch as SimulationBatch;

struct Confirmed {
    batch: SimulationBatch,
    reply: Vec<i32>,
}

/// Bound recovery by the chip's existing tier step allowance and by the
/// size of its complete checkpoint. This is not a new simulation limit:
/// reconciliation advances the native anchor and clears confirmed history.
pub(in crate::vm) struct Journal {
    entries: Vec<Confirmed>,
    words: usize,
    steps: u32,
    word_limit: usize,
    step_limit: u32,
}

pub(in crate::vm) struct Replay {
    pub matched: bool,
    pub last_steps: Option<u32>,
}

impl Journal {
    pub(in crate::vm) fn new(frame_words: usize, tier_steps: u32) -> Self {
        Self {
            entries: Vec::new(),
            words: 0,
            steps: 0,
            word_limit: frame_words,
            step_limit: tier_steps.max(32),
        }
    }

    pub(in crate::vm) fn record(&mut self, batch: SimulationBatch, reply: Vec<i32>) {
        self.words = self.words.saturating_add(
            batch.ys_WordCount() as usize + reply.len() + 1 + usize::from(batch.ys_NewTick()),
        );
        self.steps = self.steps.saturating_add(batch.ys_Budget());
        self.entries.push(Confirmed { batch, reply });
    }

    pub(in crate::vm) fn due(&self) -> bool {
        self.words >= self.word_limit || self.steps >= self.step_limit
    }

    pub(in crate::vm) fn reset_limit(&mut self, frame_words: usize) {
        self.word_limit = frame_words;
    }

    pub(in crate::vm) fn replay(&mut self, native: &mut RedstoneVM) -> Replay {
        let mut report = Replay {
            matched: true,
            last_steps: None,
        };
        for entry in self.entries.drain(..) {
            let result = batch_host::apply(&entry.batch, native);
            report.matched &= result == entry.reply;
            report.last_steps = result.first().map(|&steps| steps as u32);
        }
        self.steps = 0;
        self.words = 0;
        report
    }
}
