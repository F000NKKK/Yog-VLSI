use std::cell::RefCell;
use std::time::Instant;

use super::super::{RedstoneVM, MAX_POWER};
use super::batch_host;
use super::checkpoint::{inventory_checkpoint, pending_inputs, resident_outputs};
use super::nested_definition::NestedDefinition;
use super::nested_proof::NestedProof;
use super::transport::{InventoryOpenRequest, ResidentTransport, Session};
use yog_script_native::{
    YsPendingInputs, YsResidentJournal, YsResidentOutputs, YsResidentStepSchedule,
    YsResidentTickState, YsSimulationBatch as SimulationBatch,
};

/// A root installed chip: resident outputs, full native recovery anchor and
/// a bounded journal. Never Clone: duplicating a remote lease is not ownership.
pub(crate) struct ResidentChip<T: ResidentTransport> {
    native: RedstoneVM,
    transport: T,
    lease: Option<Session>,
    input: YsPendingInputs,
    outputs: YsResidentOutputs,
    journal: YsResidentJournal,
    tick: YsResidentTickState,
}

impl<T: ResidentTransport> ResidentChip<T> {
    pub(crate) fn new(native: RedstoneVM, mut transport: T, tier_steps: u32) -> Self {
        let checkpoint = inventory_checkpoint(&native);
        let frame_words = checkpoint.as_ref().map_or(0, Vec::len);
        let lease = checkpoint.and_then(|frame| Self::open(&mut transport, frame));
        let input = pending_inputs(&native);
        let outputs = resident_outputs(&native);
        Self {
            native,
            transport,
            lease,
            input,
            outputs,
            journal: YsResidentJournal::new(frame_words as u64, tier_steps),
            tick: YsResidentTickState::new(false),
        }
    }

    pub(crate) fn new_nested(
        native: RedstoneVM,
        mut transport: T,
        definition: NestedDefinition,
        tier_steps: u32,
    ) -> Self {
        let frame_words = definition.indices.len()
            + definition.state.len()
            + definition.alus.len()
            + definition.routes.len()
            + definition.children.len();
        let session = Self::session();
        let request = session.open_nested(definition);
        let lease = match transport.open_nested(&request) {
            Some(epoch) if !epoch.is_empty() => Some(Session { epoch, ..session }),
            _ => {
                transport.close(&session.close());
                None
            }
        };
        let input = pending_inputs(&native);
        let outputs = resident_outputs(&native);
        let mut chip = Self {
            native,
            transport,
            lease,
            input,
            outputs,
            journal: YsResidentJournal::new(frame_words as u64, tier_steps),
            tick: YsResidentTickState::new(true),
        };
        // Prove the freshly opened lease before exposing resident outputs.
        chip.reconcile();
        chip
    }

    fn session() -> Session {
        Session {
            owner: uuid::Uuid::new_v4().to_string(),
            token: uuid::Uuid::new_v4().to_string(),
            epoch: String::new(),
        }
    }

    fn open(transport: &mut T, frame: Vec<i32>) -> Option<Session> {
        let session = Self::session();
        let request = InventoryOpenRequest {
            owner: session.owner.clone(),
            token: session.token.clone(),
            frame,
        };
        match transport.open_inventory(&request) {
            Some(epoch) if !epoch.is_empty() => Some(Session { epoch, ..session }),
            _ => {
                // A missing successful open response must not strand a lease.
                transport.close(&session.close());
                None
            }
        }
    }

    pub(crate) fn set_input(&mut self, x: u32, y: u32, z: u32, level: u8) {
        if self.lease.is_none() {
            self.native.set_port_input(x, y, z, level);
        } else if self.native.in_bounds(x as i32, y as i32, z as i32) {
            self.input
                .ys_Set(self.native.idx(x, y, z), level.min(MAX_POWER));
        }
    }

    pub(crate) fn output(&self, x: u32, y: u32, z: u32) -> u8 {
        if self.lease.is_none() {
            return self.native.get_port_output(x, y, z);
        }
        if !self.native.in_bounds(x as i32, y as i32, z as i32) {
            return 0;
        }
        self.outputs.ys_Get(self.native.idx(x, y, z))
    }

    pub(crate) fn new_tick(&mut self) {
        if self.lease.is_none() {
            self.native.new_tick();
        } else {
            self.tick.ys_Request();
        }
    }

    fn drain_inputs(&mut self) -> (Vec<i32>, Vec<i32>) {
        let mut transient = Vec::new();
        let mut final_values = Vec::new();
        self.input.ys_Take(
            |index, level| transient.extend([index, level]),
            |index, level| final_values.extend([index, level]),
        );
        (transient, final_values)
    }

    pub(crate) fn settle_until(&mut self, budget: u32, deadline: Instant) -> u32 {
        if self.lease.is_none() {
            if self.tick.ys_Take() {
                self.native.new_tick();
            }
            return self.native.settle_until(budget, deadline);
        }
        let (transient, mut final_values) = self.drain_inputs();
        let mut first = (!transient.is_empty()).then_some(transient);
        let schedule =
            YsResidentStepSchedule::new(budget, first.is_some(), !final_values.is_empty());
        // The schedule controls ordering. The host moves the first pending
        // frame into its real transport, then the final frame exactly once.
        let chip = RefCell::new(self);
        schedule.ys_Run(
            |chunk| {
                let updates = first
                    .take()
                    .unwrap_or_else(|| std::mem::take(&mut final_values));
                chip.borrow_mut().advance(updates, chunk as u32) as i32
            },
            || chip.borrow().tick.ys_Pending(),
            || Instant::now() >= deadline,
        ) as u32
    }

    fn advance(&mut self, updates: Vec<i32>, budget: u32) -> u32 {
        let new_tick = self.tick.ys_Take();
        let Some(lease) = &self.lease else {
            return batch_host::apply(
                &SimulationBatch::new(updates, budget, new_tick),
                &mut self.native,
            )[0] as u32;
        };
        let (updates, reply) = if self.tick.ys_Nested() {
            let request = lease.advance_nested(updates, budget as i32, new_tick);
            let reply = self.transport.advance_nested(&request);
            (request.updates, reply)
        } else {
            let request = lease.advance(updates, budget as i32);
            let reply = self.transport.advance_inventory(&request);
            (request.updates, reply)
        };
        if let Some(reply) = reply.filter(|reply| self.outputs.ys_TryApply(budget, reply)) {
            let steps = reply[0] as u32;
            self.journal.ys_Record(updates, budget, new_tick, reply);
            if self.journal.ys_Due() {
                return self.reconcile().unwrap_or(steps);
            }
            return steps;
        }
        // Never retry an uncertain remote request. The confirmed journal and
        // this one native batch (including any tick reset) recover exactly once.
        self.recover();
        batch_host::apply(
            &SimulationBatch::new(updates, budget, new_tick),
            &mut self.native,
        )[0] as u32
    }

    fn reconcile(&mut self) -> Option<u32> {
        let lease = self.lease.as_ref()?;
        let remote = if self.tick.ys_Nested() {
            self.transport.inspect_nested(&lease.request())
        } else {
            self.transport.snapshot_inventory(&lease.request())
        };
        let replay = batch_host::replay(&mut self.journal, &mut self.native);
        let verified_size = if self.tick.ys_Nested() {
            remote
                .as_ref()
                .filter(|proof_frame| {
                    NestedProof::capture(&self.native)
                        .is_some_and(|proof| proof.matches(proof_frame))
                })
                .map(Vec::len)
        } else {
            inventory_checkpoint(&self.native)
                .filter(|expected| remote.as_ref() == Some(expected))
                .map(|expected| expected.len())
        };
        match verified_size {
            Some(words) if replay.ys_Matched() => self.journal.ys_ResetLimit(words as u64),
            _ => self.close_lease(),
        }
        replay
            .ys_HasLastSteps()
            .then(|| replay.ys_LastSteps() as u32)
    }

    fn recover(&mut self) {
        batch_host::replay(&mut self.journal, &mut self.native);
        self.close_lease();
    }

    fn close_lease(&mut self) {
        if let Some(lease) = self.lease.take() {
            self.transport.close(&lease.close());
        }
    }

    #[cfg(test)]
    pub(crate) fn live(&self) -> bool {
        self.lease.is_some()
    }

    #[cfg(test)]
    pub(crate) fn verify_checkpoint(&mut self) -> bool {
        self.reconcile();
        self.lease.is_some()
    }

    #[cfg(test)]
    pub(crate) fn into_native(mut self) -> RedstoneVM {
        // Test inspection materializes the complete native state without
        // ever reading projected fields back into the authoritative VM.
        let (transient, final_values) = self.drain_inputs();
        self.recover();
        let new_tick = self.tick.ys_Take();
        batch_host::apply(
            &SimulationBatch::new(transient, 0, new_tick),
            &mut self.native,
        );
        batch_host::apply(
            &SimulationBatch::new(final_values, 0, false),
            &mut self.native,
        );
        self.native.clone()
    }
}

impl<T: ResidentTransport> Drop for ResidentChip<T> {
    fn drop(&mut self) {
        self.close_lease();
    }
}
