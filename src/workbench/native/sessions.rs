//! Server-owned Workbench interaction state. The client's packet selects
//! an operation, never an arbitrary world inventory.
use std::collections::HashMap;

use super::{BenchId, BenchState, WORKBENCH_ID};

const INVENTORY_MENU: &str = "yog:inventory";
// Matches YogInventoryBlockEntity.stillValid on supported Minecraft versions.
const CONTAINER_REACH_SQUARED: f64 = 64.0;

#[derive(Default)]
pub(super) struct Sessions {
    pending: HashMap<String, BenchId>,
    open: HashMap<String, Watcher>,
    next_id: u64,
}

struct Watcher {
    bench: BenchId,
    id: u64,
    generation: Option<u64>,
    last: Option<BenchState>,
}

impl Sessions {
    // Pre clears stale candidates even if another listener cancels Use.
    pub(super) fn begin_use(&mut self, player: &str) {
        self.pending.remove(player);
    }

    // Only the accepted Use Post can establish a candidate. The Loader's
    // vanilla inventory opening runs after this event, in the same tick.
    pub(super) fn accepted_use(&mut self, player: &str, bench: BenchId) {
        self.pending.insert(player.to_owned(), bench);
    }

    // A close of the preceding menu can occur during openMenu; keep the
    // pending candidate until the actual Open Post or the next server tick.
    pub(super) fn opened(&mut self, player: &str, container: &str, dimension: &str) {
        self.open.remove(player);
        if let Some(bench) = self.pending.remove(player)
            && container == INVENTORY_MENU
            && bench.dimension == dimension
        {
            // Never reuse an identity, including a replacement at identical
            // coordinates. Exhaustion refuses a new session instead of wrapping.
            let Some(id) = self.next_id.checked_add(1) else {
                return;
            };
            self.next_id = id;
            self.open.insert(
                player.to_owned(),
                Watcher {
                    bench,
                    id,
                    generation: None,
                    last: None,
                },
            );
        }
    }

    pub(super) fn closed(&mut self, player: &str) {
        self.open.remove(player);
    }

    pub(super) fn left(&mut self, player: &str) {
        self.closed(player);
        self.pending.remove(player);
    }

    pub(super) fn expire_pending(&mut self) {
        self.pending.clear();
    }

    pub(super) fn invalidate(&mut self, bench: &BenchId) {
        self.pending.retain(|_, candidate| candidate != bench);
        self.open.retain(|_, watcher| &watcher.bench != bench);
    }

    pub(super) fn clear(&mut self) {
        self.pending.clear();
        self.open.clear();
    }

    pub(super) fn authorizes(&self, player: &str, bench: &BenchId, id: u64) -> bool {
        self.open
            .get(player)
            .is_some_and(|watcher| &watcher.bench == bench && watcher.id == id)
    }

    /// The client binds its current screen generation to the server-owned
    /// watcher, never a client-selected block. A repeated handshake is
    /// idempotent; an older one must not displace a newer opening.
    pub(super) fn bind(&mut self, player: &str, bench: &BenchId, id: u64, generation: u64) -> bool {
        let Some(watcher) = self.open.get_mut(player) else {
            return false;
        };
        if &watcher.bench != bench || watcher.id != id {
            return false;
        }
        if let Some(previous) = watcher.generation {
            if previous == generation {
                return true;
            }
            // Serial-number arithmetic also supports the shared screen
            // session's unsigned wrap. The connection is ordered.
            if generation.wrapping_sub(previous) >= (1u64 << 63) {
                return false;
            }
        }
        watcher.generation = Some(generation);
        watcher.last = None;
        true
    }

    pub(super) fn target(&self, player: &str) -> Option<(BenchId, u64)> {
        self.open.get(player).map(|w| (w.bench.clone(), w.id))
    }

    pub(super) fn authorizes_command(
        &self,
        player: &str,
        bench: &BenchId,
        id: u64,
        generation: u64,
    ) -> bool {
        self.authorizes(player, bench, id)
            && self
                .open
                .get(player)
                .is_some_and(|w| w.generation == Some(generation))
    }

    pub(super) fn close_if_current(&mut self, player: &str, bench: &BenchId, id: u64) {
        if self.authorizes(player, bench, id) {
            self.closed(player);
        }
    }

    pub(super) fn watching(&self) -> Vec<(String, BenchId, u64, Option<u64>)> {
        self.open
            .iter()
            .map(|(player, watcher)| {
                (
                    player.clone(),
                    watcher.bench.clone(),
                    watcher.id,
                    watcher.generation,
                )
            })
            .collect()
    }

    pub(super) fn changed(&mut self, player: &str, state: &BenchState) -> bool {
        let Some(watcher) = self.open.get_mut(player) else {
            return false;
        };
        if watcher.bench != state.bench
            || watcher.id != state.session
            || watcher.generation != Some(state.generation)
            || watcher.last.as_ref() == Some(state)
        {
            return false;
        }
        watcher.last = Some(state.clone());
        true
    }

    pub(super) fn refresh(&mut self, player: &str, bench: &BenchId, id: u64) {
        if let Some(watcher) = self.open.get_mut(player)
            && &watcher.bench == bench
            && watcher.id == id
        {
            watcher.last = None;
        }
    }
}

impl BenchId {
    pub(super) fn within_reach(&self, dimension: &str, position: (f64, f64, f64)) -> bool {
        if self.dimension != dimension {
            return false;
        }
        let (x, y, z) = position;
        let dx = x - (f64::from(self.x) + 0.5);
        let dy = y - (f64::from(self.y) + 0.5);
        let dz = z - (f64::from(self.z) + 0.5);
        dx * dx + dy * dy + dz * dz <= CONTAINER_REACH_SQUARED
    }

    pub(super) fn is_live(&self, player: &str) -> bool {
        let Some(info) = yog_api::event::player::info(player)
            .and_then(|p| yog_api::event::entity::info(&p.uuid))
        else {
            return false;
        };
        self.within_reach(&info.dimension, (info.pos.x, info.pos.y, info.pos.z))
            && yog_api::event::block::state(&self.dimension, self.pos())
                .is_some_and(|state| self.is_workbench(&state))
    }

    pub(super) fn is_workbench(&self, state: &str) -> bool {
        state.split('[').next() == Some(WORKBENCH_ID)
    }
}

#[cfg(test)]
mod tests;
