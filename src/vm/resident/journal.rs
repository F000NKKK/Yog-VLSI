use super::super::RedstoneVM;
use super::checkpoint::native_advance;
use super::transport::AdvanceRequest;

struct Confirmed {
    request: AdvanceRequest,
    reply: Vec<i32>,
}

/// Bound recovery by the chip's existing tier step allowance and by the
/// size of its complete checkpoint. This is not a new simulation limit:
/// reconciliation advances the native anchor and clears confirmed history.
pub(super) struct Journal {
    entries: Vec<Confirmed>,
    words: usize,
    steps: u32,
    word_limit: usize,
    step_limit: u32,
}

pub(super) struct Replay {
    pub matched: bool,
    pub last_steps: Option<u32>,
}

impl Journal {
    pub(super) fn new(frame_words: usize, tier_steps: u32) -> Self {
        Self {
            entries: Vec::new(),
            words: 0,
            steps: 0,
            word_limit: frame_words,
            step_limit: tier_steps.max(32),
        }
    }

    pub(super) fn push(&mut self, request: AdvanceRequest, reply: Vec<i32>) {
        self.words = self
            .words
            .saturating_add(request.updates.len() + reply.len() + 1);
        self.steps = self.steps.saturating_add(request.budget as u32);
        self.entries.push(Confirmed { request, reply });
    }

    pub(super) fn due(&self) -> bool {
        self.words >= self.word_limit || self.steps >= self.step_limit
    }

    pub(super) fn reset_limit(&mut self, frame_words: usize) {
        self.word_limit = frame_words;
    }

    pub(super) fn replay(&mut self, native: &mut RedstoneVM) -> Replay {
        let mut report = Replay {
            matched: true,
            last_steps: None,
        };
        for entry in self.entries.drain(..) {
            let result =
                native_advance(native, &entry.request.updates, entry.request.budget as u32);
            report.matched &= result == entry.reply;
            report.last_steps = result.first().map(|&steps| steps as u32);
        }
        self.steps = 0;
        self.words = 0;
        report
    }
}
