use std::collections::BTreeMap;
use std::time::Instant;

use super::super::{MAX_POWER, RedstoneVM};
use super::batch::SimulationBatch;
use super::checkpoint::{input_ports, inventory_checkpoint, output_ports};
use super::inputs::PendingInputs;
use super::journal::Journal;
use super::transport::{InventoryOpenRequest, InventoryTransport, Session};

/// A root installed chip: resident outputs, full native recovery anchor and
/// a bounded journal. Never Clone: duplicating a remote lease is not ownership.
pub(crate) struct ResidentChip<T: InventoryTransport> {
    native: RedstoneVM,
    transport: T,
    lease: Option<Session>,
    input: PendingInputs,
    outputs: BTreeMap<u32, u8>,
    journal: Journal,
}

impl<T: InventoryTransport> ResidentChip<T> {
    pub(crate) fn new(native: RedstoneVM, mut transport: T, tier_steps: u32) -> Self {
        let checkpoint = inventory_checkpoint(&native);
        let frame_words = checkpoint.as_ref().map_or(0, Vec::len);
        let lease = checkpoint.and_then(|frame| Self::open(&mut transport, frame));
        let input = PendingInputs::new(input_ports(&native));
        let outputs = output_ports(&native).collect();
        Self {
            native,
            transport,
            lease,
            input,
            outputs,
            journal: Journal::new(frame_words, tier_steps),
        }
    }

    fn open(transport: &mut T, frame: Vec<i32>) -> Option<Session> {
        let session = Session {
            owner: uuid::Uuid::new_v4().to_string(),
            token: uuid::Uuid::new_v4().to_string(),
            epoch: String::new(),
        };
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
                .set(self.native.idx(x, y, z), level.min(MAX_POWER));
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
        // Eligible root chips have no nested budget to reset.
        if self.lease.is_none() {
            self.native.new_tick();
        }
    }

    pub(crate) fn settle_until(&mut self, budget: u32, deadline: Instant) -> u32 {
        if self.lease.is_none() {
            return self.native.settle_until(budget, deadline);
        }
        let frames = self.input.take();
        if !frames.transient.is_empty() {
            self.advance(frames.transient, 0);
        }
        if budget == 0 {
            if !frames.final_values.is_empty() {
                self.advance(frames.final_values, 0);
            }
            return 0;
        }
        // Match native settle_until: the first chunk runs, then the deadline
        // is observed between chunks. An individual synchronous JNI call
        // cannot be preempted; this experimental route is not default.
        let mut done = 0;
        let mut updates = frames.final_values;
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
        let Some(lease) = &self.lease else {
            return self.advance_native(updates, budget);
        };
        let request = lease.advance(updates, budget as i32);
        let reply = self.transport.advance_inventory(&request);
        if let Some(reply) = reply.filter(|reply| self.valid(budget, reply)) {
            let steps = reply[0] as u32;
            for &[id, level] in reply[2..].as_chunks::<2>().0 {
                if let Some(output) = self.outputs.get_mut(&(id as u32)) {
                    *output = level as u8;
                }
            }
            self.journal
                .record(SimulationBatch::new(request.updates, budget, false), reply);
            if self.journal.due() {
                return self.reconcile().unwrap_or(steps);
            }
            return steps;
        }
        // An uncertain remote request is never retried. Replay only the
        // confirmed journal, close the lease, then execute this one once.
        self.recover();
        self.advance_native(request.updates, budget)
    }

    fn advance_native(&mut self, updates: Vec<i32>, budget: u32) -> u32 {
        let reply = SimulationBatch::new(updates, budget, false).apply(&mut self.native);
        reply[0] as u32
    }

    fn reconcile(&mut self) -> Option<u32> {
        let lease = self.lease.as_ref()?;
        let remote = self.transport.snapshot_inventory(&lease.request());
        let replay = self.journal.replay(&mut self.native);
        let expected = inventory_checkpoint(&self.native);
        if !replay.matched || expected.is_none() || remote != expected {
            self.close_lease();
        } else if let Some(expected) = expected {
            self.journal.reset_limit(expected.len());
        }
        replay.last_steps
    }

    fn recover(&mut self) {
        self.journal.replay(&mut self.native);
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
        let frames = self.input.take();
        self.recover();
        SimulationBatch::new(frames.transient, 0, false).apply(&mut self.native);
        SimulationBatch::new(frames.final_values, 0, false).apply(&mut self.native);
        self.native.clone()
    }
}

impl<T: InventoryTransport> Drop for ResidentChip<T> {
    fn drop(&mut self) {
        self.close_lease();
    }
}
