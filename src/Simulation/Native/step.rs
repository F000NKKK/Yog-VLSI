//! Settling and stepping: a step is one redstone tick; settling steps
//! until nothing changes, skipping the ticks only timers count down.

use std::cell::RefCell;

use super::grid::cell_at_mut;
use super::{BlockType, FNV_OFFSET, RedstoneVM};
use yog_script_native::{YsCircuitFingerprint, YsSimulationSettleLoop, YsSimulationStepSchedule};

impl RedstoneVM {
    /// A new server tick: every nested ALU's chips get their tier's steps
    /// again (all the way down).
    pub fn new_tick(&mut self) {
        for alu in self.nested.values_mut() {
            for c in &mut alu.chips {
                c.left = c.budget;
                c.sim.new_tick();
            }
        }
    }

    /// Steps until the circuit settles — a step changes nothing — or for
    /// `budget` steps; how many it took. A circuit answers its inputs in
    /// the steps it needs, not one a server tick.
    pub fn settle(&mut self, budget: u32) -> u32 {
        self.settle_with(budget, None)
    }

    /// [`settle`](Self::settle), stopping early at `deadline` (looked at
    /// every 32 steps) — the server's tick comes first; the circuit goes on
    /// next tick, as if out of steps.
    pub fn settle_until(&mut self, budget: u32, deadline: std::time::Instant) -> u32 {
        YsSimulationStepSchedule::new(budget).ys_Run(
            |chunk| self.settle(chunk as u32) as i32,
            || std::time::Instant::now() >= deadline,
        ) as u32
    }

    /// [`settle`](Self::settle), `after` called after each step.
    pub(crate) fn settle_traced(&mut self, budget: u32, after: &mut dyn FnMut(&RedstoneVM)) -> u32 {
        self.settle_with(budget, Some(after))
    }

    /// Settling; `after` (when there is one) is called after every step, so
    /// no step is skipped — else steps that would only count timers down
    /// are passed over in one go.
    pub(super) fn settle_with(
        &mut self,
        budget: u32,
        mut after: Option<&mut dyn FnMut(&RedstoneVM)>,
    ) -> u32 {
        let settle = YsSimulationSettleLoop::new(budget, self.quiet, after.is_some());
        // The callbacks borrow the same authoritative VM for one operation
        // at a time; no owned state or callback escapes the synchronous call.
        let vm = RefCell::new(self);
        settle.ys_Run(
            || vm.borrow().state_fingerprint(),
            || {
                let mut vm = vm.borrow_mut();
                vm.step();
                if let Some(trace) = after.as_mut() {
                    trace(&vm);
                }
            },
            || {
                let mut vm = vm.borrow_mut();
                vm.quiet = vm.nested.values().all(|alu| alu.stable);
            },
            || vm.borrow().idle_but_timers(),
            || i64::from(vm.borrow().min_timer()),
            |count| vm.borrow_mut().count_down(count as u32),
        ) as u32
    }

    /// Nothing but timers would move: no ALU, reader or channel waiting.
    pub(super) fn idle_but_timers(&self) -> bool {
        self.dirty.is_empty()
            && self.unstable.is_empty()
            && self.dirty_readers.is_empty()
            && self.nested.values().all(|a| a.stable)
    }

    /// The smallest running timer (0: none).
    pub(super) fn min_timer(&self) -> u32 {
        self.components
            .iter()
            .chain(&self.movers)
            .map(|&i| u32::from(self.get(i).timer))
            .filter(|&t| t > 0)
            .min()
            .unwrap_or(0)
    }

    /// `k` steps of timers only: each running timer `k` lower, the clock `k` on.
    pub(super) fn count_down(&mut self, k: u32) {
        // A dropper appears in both indexes. Keep both visits in their
        // original order while borrowing the cell storage independently.
        for &i in self.components.iter().chain(&self.movers) {
            let c = cell_at_mut(&mut self.layers, self.shift, i);
            if c.timer > 0 {
                c.timer -= k as u8;
            }
        }
        self.tick += u64::from(k);
    }

    /// Everything that decides what it does next: its cells, whether it's
    /// settled, what its input ports get. Two VMs of one circuit with the
    /// same fingerprint go on alike.
    pub(crate) fn fingerprint(&self, inputs: &[(u32, u32, u32)]) -> u64 {
        let mut fingerprint = self
            .state_fingerprint()
            .ys_WithQuiet((u64::from(self.quiet) << 63) as i64);
        for &(x, y, z) in inputs {
            let v = if self.in_bounds(x as i32, y as i32, z as i32) {
                self.get(self.idx(x, y, z)).port_in
            } else {
                0
            };
            fingerprint = fingerprint.ys_Mix(i64::from(v));
        }
        fingerprint.ys_Full() as u64
    }

    /// Whether a table can stand for it ([`crate::compile`]): only redstone
    /// whose next step is its cells' business — no items or randomness, no
    /// observers (they count steps), no pistons, no ALUs inside.
    pub(crate) fn tabulable(&self) -> Result<(), &'static str> {
        if !self.nested.is_empty() {
            return Err("it holds ALUs");
        }
        for &i in &self.active {
            match self.get(i).block {
                BlockType::Observer { .. } => return Err("an observer"),
                BlockType::Piston { .. }
                | BlockType::PistonHead { .. }
                | BlockType::Slime
                | BlockType::Honey => return Err("pistons"),
                BlockType::Container { .. }
                | BlockType::Hopper { .. }
                | BlockType::Dropper { .. } => return Err("items"),
                BlockType::Button { .. } => return Err("a button"),
                BlockType::Alu | BlockType::Bus => return Err("it holds ALUs"),
                _ => {}
            }
        }
        Ok(())
    }

    /// Test projection of the two fingerprints used by historical native oracles.
    #[cfg(test)]
    pub(super) fn state_parts(&self) -> (u64, u64) {
        let fingerprint = self.state_fingerprint();
        (
            fingerprint.ys_Full() as u64,
            fingerprint.ys_Untimed() as u64,
        )
    }

    /// The generated value record performs the wrapping hash. Borrow each live
    /// cell directly; no packed array or allocation is needed.
    #[inline]
    fn state_fingerprint(&self) -> YsCircuitFingerprint {
        let changes = self.alu_changes as i64;
        let mut result =
            YsCircuitFingerprint::new(FNV_OFFSET as i64, FNV_OFFSET as i64).ys_Mix(changes);
        for &i in &self.logic {
            let c = self.get(i);
            let code = c.block.code();
            let untimed = u64::from(c.power)
                | u64::from(c.strong) << 8
                | u64::from(c.weak) << 16
                | u64::from(i) << 32;
            result = result.ys_IncludeCell(
                code as i64,
                untimed as i64,
                i64::from(c.timer),
                i64::from(c.watched),
            );
        }
        // A nested ALU still running (a clock in a chip, a chip out of
        // steps): the circuit isn't settled.
        if self.nested.values().any(|a| !a.stable) {
            result = result.ys_Mix(self.tick as i64);
        }
        result.ys_Finish(changes)
    }

    pub fn step(&mut self) {
        self.tick += 1;
        self.shape_wire();
        self.strong_power();
        self.settle_wire();
        self.wire_power();
        self.read_power();
        self.settle_components();
        self.move_items();
    }
}
