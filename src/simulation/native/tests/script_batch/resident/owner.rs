use super::{
    checkpoint,
    inventory::{inventory_checkpoint, inventory_open_request},
    motion::{motion_checkpoint, motion_open_request},
    native_advance, open_request, *,
};
use std::cell::RefCell;
use std::rc::Rc;
use transport::{AdvanceRequest, Session, Transport};

#[derive(Clone, Copy)]
enum Mode {
    Static,
    Motion,
    Inventory,
}

/// Test-only resident owner. The native checkpoint and complete request
/// journal remain authoritative; a missing reply never causes a retry of the
/// remote mutation. No gameplay path constructs this gateway yet.
pub(super) struct Owner<T: Transport> {
    transport: Rc<RefCell<T>>,
    pub session: Session,
    native: RedstoneVM,
    journal: Vec<AdvanceRequest>,
    closed: bool,
    mode: Mode,
}

impl<T: Transport> Owner<T> {
    pub(super) fn open(transport: Rc<RefCell<T>>, native: RedstoneVM) -> Option<Self> {
        Self::open_for(transport, native, uuid::Uuid::new_v4().to_string())
    }

    pub(super) fn open_for(
        transport: Rc<RefCell<T>>,
        native: RedstoneVM,
        owner: String,
    ) -> Option<Self> {
        Self::open_mode(transport, native, owner, Mode::Static)
    }

    pub(super) fn open_motion_for(
        transport: Rc<RefCell<T>>,
        native: RedstoneVM,
        owner: String,
    ) -> Option<Self> {
        Self::open_mode(transport, native, owner, Mode::Motion)
    }

    pub(super) fn open_inventory_for(
        transport: Rc<RefCell<T>>,
        native: RedstoneVM,
        owner: String,
    ) -> Option<Self> {
        Self::open_mode(transport, native, owner, Mode::Inventory)
    }

    fn open_mode(
        transport: Rc<RefCell<T>>,
        native: RedstoneVM,
        owner: String,
        mode: Mode,
    ) -> Option<Self> {
        let token = uuid::Uuid::new_v4().to_string();
        let epoch = match mode {
            Mode::Static => transport
                .borrow_mut()
                .open(&open_request(&native, &owner, &token)),
            Mode::Motion => transport
                .borrow_mut()
                .open_motion(&motion_open_request(&native, &owner, &token)?),
            Mode::Inventory => transport
                .borrow_mut()
                .open_inventory(&inventory_open_request(&native, &owner, &token)?),
        };
        let mut session = Session {
            owner,
            token,
            epoch: String::new(),
        };
        match epoch {
            Some(epoch) if !epoch.is_empty() => session.epoch = epoch,
            _ => {
                transport.borrow_mut().close(&session.close());
                return None;
            }
        }
        Some(Self {
            transport,
            session,
            native,
            journal: Vec::new(),
            closed: false,
            mode,
        })
    }

    fn replay(&self) -> RedstoneVM {
        let mut native = self.native.clone();
        for frame in &self.journal {
            native_advance(&mut native, &frame.updates, frame.budget);
        }
        native
    }

    pub(super) fn native(&self) -> &RedstoneVM {
        assert!(self.closed);
        &self.native
    }

    fn valid(&self, updates: &[i32], budget: i32) -> bool {
        let (pairs, rest) = updates.as_chunks::<2>();
        budget >= 0
            && rest.is_empty()
            && pairs.windows(2).all(|p| p[0][0] < p[1][0])
            && pairs.iter().all(|&[index, power]| {
                u32::try_from(index).is_ok_and(|index| {
                    self.native.active.binary_search(&index).is_ok()
                        && matches!(
                            self.native.get(index).block,
                            BlockType::Port(PortMode::Input | PortMode::Bidirectional)
                        )
                }) && (0..=15).contains(&power)
            })
    }

    fn valid_reply(&self, budget: i32, reply: &[i32]) -> bool {
        let Some((&steps, tail)) = reply.split_first() else {
            return false;
        };
        let Some((&quiet, rows)) = tail.split_first() else {
            return false;
        };
        let (rows, rest) = rows.as_chunks::<2>();
        let outputs = self
            .native
            .active
            .iter()
            .copied()
            .filter(|&i| self.native.get(i).is_output_port());
        steps >= 0
            && steps <= budget
            && (quiet == 1 || (quiet == 0 && steps == budget))
            && rest.is_empty()
            && rows.len() == outputs.clone().count()
            && rows
                .iter()
                .zip(outputs)
                .all(|(&[i, p], expected)| i == expected as i32 && (0..=15).contains(&p))
    }

    pub(super) fn advance(&mut self, updates: &[i32], budget: i32) -> Vec<i32> {
        if !self.valid(updates, budget) {
            return Vec::new();
        }
        if self.closed {
            return native_advance(&mut self.native, updates, budget);
        }
        let frame = self.session.advance(updates.to_vec(), budget);
        let reply = match self.mode {
            Mode::Static => self.transport.borrow_mut().advance(&frame),
            Mode::Motion => self.transport.borrow_mut().advance_motion(&frame),
            Mode::Inventory => self.transport.borrow_mut().advance_inventory(&frame),
        };
        // Even a missing reply may mean the request executed. Keep it
        // separate from the confirmed journal, never retry it remotely.
        // On fallback replay confirmed requests, then apply this one once.
        if let Some(reply) = reply.filter(|reply| self.valid_reply(budget, reply)) {
            self.journal.push(frame);
            return reply;
        }
        self.close();
        native_advance(&mut self.native, updates, budget)
    }

    pub(super) fn checkpoint(&mut self) -> bool {
        if self.closed {
            return true;
        }
        let native = self.replay();
        let request = self.session.request();
        let (actual, expected) = match self.mode {
            Mode::Static => (
                self.transport.borrow_mut().snapshot(&request),
                checkpoint(&native),
            ),
            Mode::Motion => (
                self.transport.borrow_mut().snapshot_motion(&request),
                motion_checkpoint(&native),
            ),
            Mode::Inventory => (
                self.transport.borrow_mut().snapshot_inventory(&request),
                inventory_checkpoint(&native).expect("supported native inventory"),
            ),
        };
        if actual.as_deref() != Some(expected.as_slice()) {
            self.close();
            return false;
        }
        // Keep a full native VM, including dirty/component scheduling state,
        // not an approximation reconstructed from projected electrical cells.
        self.native = native;
        self.journal.clear();
        true
    }

    pub(super) fn close(&mut self) {
        if !self.closed {
            self.native = self.replay();
            self.journal.clear();
            self.transport.borrow_mut().close(&self.session.close());
            self.closed = true;
        }
    }
}

impl<T: Transport> Drop for Owner<T> {
    fn drop(&mut self) {
        self.close();
    }
}
