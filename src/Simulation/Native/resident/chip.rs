use std::collections::BTreeMap;
use std::time::Instant;

use super::super::{MAX_POWER, RedstoneVM};
use super::batch_host;
use super::checkpoint::{inventory_checkpoint, output_ports, pending_inputs};
use super::nested_definition::NestedDefinition;
use super::nested_proof::NestedProof;
use super::transport::{InventoryOpenRequest, ResidentTransport, Session};
use yog_script_native::{YsPendingInputs, YsResidentJournal, YsSimulationBatch as SimulationBatch};

enum ResidentMode {
    Inventory,
    Nested { new_tick: bool },
}

/// A root installed chip: resident outputs, full native recovery anchor and
/// a bounded journal. Never Clone: duplicating a remote lease is not ownership.
pub(crate) struct ResidentChip<T: ResidentTransport> {
    native: RedstoneVM,
    transport: T,
    lease: Option<Session>,
    input: YsPendingInputs,
    outputs: BTreeMap<u32, u8>,
    journal: YsResidentJournal,
    mode: ResidentMode,
}

impl<T: ResidentTransport> ResidentChip<T> {
    pub(crate) fn new(native: RedstoneVM, mut transport: T, tier_steps: u32) -> Self {
        let checkpoint = inventory_checkpoint(&native);
        let frame_words = checkpoint.as_ref().map_or(0, Vec::len);
        let lease = checkpoint.and_then(|frame| Self::open(&mut transport, frame));
        let input = pending_inputs(&native);
        let outputs = output_ports(&native).collect();
        Self {
            native,
            transport,
            lease,
            input,
            outputs,
            journal: YsResidentJournal::new(frame_words as u64, tier_steps),
            mode: ResidentMode::Inventory,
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
        let outputs = output_ports(&native).collect();
        let mut chip = Self {
            native,
            transport,
            lease,
            input,
            outputs,
            journal: YsResidentJournal::new(frame_words as u64, tier_steps),
            mode: ResidentMode::Nested { new_tick: false },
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
        self.outputs
            .get(&self.native.idx(x, y, z))
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn new_tick(&mut self) {
        if self.lease.is_none() {
            self.native.new_tick();
        } else if let ResidentMode::Nested { new_tick, .. } = &mut self.mode {
            *new_tick = true;
        }
    }

    fn take_tick(&mut self) -> bool {
        match &mut self.mode {
            ResidentMode::Inventory => false,
            ResidentMode::Nested { new_tick, .. } => std::mem::take(new_tick),
        }
    }

    fn has_pending_tick(&self) -> bool {
        matches!(self.mode, ResidentMode::Nested { new_tick: true, .. })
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
            if self.take_tick() {
                self.native.new_tick();
            }
            return self.native.settle_until(budget, deadline);
        }
        let (transient, final_values) = self.drain_inputs();
        if !transient.is_empty() {
            self.advance(transient, 0);
        }
        if budget == 0 {
            if !final_values.is_empty() || self.has_pending_tick() {
                self.advance(final_values, 0);
            }
            return 0;
        }
        // Match native settle_until: the first chunk runs, then the deadline
        // is observed between chunks. An individual synchronous JNI call
        // cannot be preempted; this experimental route is not default.
        let mut done = 0;
        let mut updates = final_values;
        while done < budget {
            let chunk = (budget - done).min(32);
            let steps = self.advance(std::mem::take(&mut updates), chunk);
            done += steps;
            if steps < chunk || Instant::now() >= deadline {
                break;
            }
        }
        done
    }

    fn valid(&self, budget: u32, reply: &[i32]) -> bool {
        let [steps, quiet, rows @ ..] = reply else {
            return false;
        };
        let (rows, rest) = rows.as_chunks::<2>();
        *steps >= 0
            && *steps <= budget as i32
            && (*quiet == 1 || (*quiet == 0 && *steps == budget as i32))
            && rest.is_empty()
            && rows.len() == self.outputs.len()
            && rows
                .iter()
                .zip(self.outputs.keys())
                .all(|(&[index, value], &expected)| {
                    index == expected as i32 && (0..=i32::from(MAX_POWER)).contains(&value)
                })
    }

    fn advance(&mut self, updates: Vec<i32>, budget: u32) -> u32 {
        let new_tick = self.take_tick();
        let Some(lease) = &self.lease else {
            return batch_host::apply(
                &SimulationBatch::new(updates, budget, new_tick),
                &mut self.native,
            )[0] as u32;
        };
        let (updates, reply) = match &self.mode {
            ResidentMode::Inventory => {
                let request = lease.advance(updates, budget as i32);
                let reply = self.transport.advance_inventory(&request);
                (request.updates, reply)
            }
            ResidentMode::Nested { .. } => {
                let request = lease.advance_nested(updates, budget as i32, new_tick);
                let reply = self.transport.advance_nested(&request);
                (request.updates, reply)
            }
        };
        if let Some(reply) = reply.filter(|reply| self.valid(budget, reply)) {
            let steps = reply[0] as u32;
            for &[id, level] in reply[2..].as_chunks::<2>().0 {
                if let Some(output) = self.outputs.get_mut(&(id as u32)) {
                    *output = level as u8;
                }
            }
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
        let remote = match &self.mode {
            ResidentMode::Inventory => self.transport.snapshot_inventory(&lease.request()),
            ResidentMode::Nested { .. } => self.transport.inspect_nested(&lease.request()),
        };
        let replay = batch_host::replay(&mut self.journal, &mut self.native);
        let verified_size = match &self.mode {
            ResidentMode::Inventory => inventory_checkpoint(&self.native)
                .filter(|expected| remote.as_ref() == Some(expected))
                .map(|expected| expected.len()),
            ResidentMode::Nested { .. } => remote
                .as_ref()
                .filter(|proof_frame| {
                    NestedProof::capture(&self.native)
                        .is_some_and(|proof| proof.matches(proof_frame))
                })
                .map(Vec::len),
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
        let new_tick = self.take_tick();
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
