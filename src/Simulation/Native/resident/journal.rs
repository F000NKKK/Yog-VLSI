use super::super::RedstoneVM;
use super::batch_host;
use yog_script_native::{YsJournalBudget, YsSimulationBatch as SimulationBatch};

struct Confirmed {
    batch: SimulationBatch,
    reply: Vec<i32>,
}

/// Bound recovery by the chip's existing tier step allowance and by the
/// size of its complete checkpoint. This is not a new simulation limit:
/// reconciliation advances the native anchor and clears confirmed history.
pub(in crate::vm) struct Journal {
    entries: Vec<Confirmed>,
    budget: YsJournalBudget,
}

pub(in crate::vm) struct Replay {
    pub matched: bool,
    pub last_steps: Option<u32>,
}

impl Journal {
    pub(in crate::vm) fn new(frame_words: usize, tier_steps: u32) -> Self {
        Self {
            entries: Vec::new(),
            budget: YsJournalBudget::new(frame_words as u64, tier_steps),
        }
    }

    pub(in crate::vm) fn record(&mut self, batch: SimulationBatch, reply: Vec<i32>) {
        self.budget.ys_Record(
            batch.ys_WordCount(),
            reply.len() as u64,
            batch.ys_Budget(),
            batch.ys_NewTick(),
        );
        self.entries.push(Confirmed { batch, reply });
    }

    pub(in crate::vm) fn due(&self) -> bool {
        self.budget.ys_Due()
    }

    pub(in crate::vm) fn reset_limit(&mut self, frame_words: usize) {
        self.budget.ys_ResetLimit(frame_words as u64);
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
        self.budget.ys_Clear();
        report
    }
}
