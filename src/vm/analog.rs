//! Immutable analog contacts in ascending-run and BFS order. The JVM
//! authored topology uses the same four ranges; the host retains native
//! packed IDs until the shared model can compile into both partitions.
use super::{BlockType, Facing, FastSet, RedstoneVM};
#[cfg(test)]
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

struct AnalogRun {
    cables: Range<usize>,
    inputs: Range<usize>,
    outputs: Range<usize>,
    faces: Range<usize>,
}

#[derive(Default)]
pub(super) struct AnalogCablePlan {
    cables: Vec<u32>,
    inputs: Vec<u32>,
    outputs: Vec<u32>,
    faces: Vec<(u32, Facing)>,
    runs: Vec<AnalogRun>,
}

impl AnalogCablePlan {
    fn build(vm: &RedstoneVM) -> Self {
        let mut plan = Self::default();
        let mut seen = FastSet::default();
        for &start in &vm.cables {
            if vm.get(start).block == BlockType::Cable && seen.insert(start) {
                let run = plan.trace(vm, start, &mut seen);
                plan.runs.push(run);
            }
        }
        plan
    }

    fn trace(&mut self, vm: &RedstoneVM, start: u32, seen: &mut FastSet<u32>) -> AnalogRun {
        let c = self.cables.len();
        let i = self.inputs.len();
        let o = self.outputs.len();
        let f = self.faces.len();
        self.cables.push(start);
        let mut cursor = c;
        while cursor < self.cables.len() {
            let at = self.cables[cursor];
            cursor += 1;
            for face in Facing::ALL {
                let Some(next) = vm.at(at, face) else {
                    continue;
                };
                match vm.get(next).block {
                    BlockType::Cable if seen.insert(next) => self.cables.push(next),
                    BlockType::Alu => self.faces.push((next, face.opposite())),
                    BlockType::RedstonePort { output: false } => self.inputs.push(next),
                    BlockType::RedstonePort { output: true } => self.outputs.push(next),
                    _ => {}
                }
            }
        }
        AnalogRun {
            cables: c..self.cables.len(),
            inputs: i..self.inputs.len(),
            outputs: o..self.outputs.len(),
            faces: f..self.faces.len(),
        }
    }

    fn sample(&self, vm: &RedstoneVM, run: &AnalogRun) -> u8 {
        let mut level = 0;
        for &input in &self.inputs[run.inputs.clone()] {
            level = level.max(vm.received(input, true));
        }
        for &(cell, face) in &self.faces[run.faces.clone()] {
            level = level.max(vm.get(cell).emits(face).0);
        }
        level
    }

    fn publish(&self, vm: &mut RedstoneVM, run: &AnalogRun, level: u8) {
        for &cell in self.cables[run.cables.clone()]
            .iter()
            .chain(&self.outputs[run.outputs.clone()])
        {
            vm.get_mut(cell).power = level;
        }
    }
}

impl RedstoneVM {
    pub(super) fn cable_networks(&mut self) {
        if self.cables.is_empty() {
            return;
        }
        let plan = self
            .analog
            .take()
            .unwrap_or_else(|| Arc::new(AnalogCablePlan::build(self)));
        // All source levels must be sampled before any publication: a port may
        // be shared by disconnected runs, and the final run wins.
        let mut levels = std::mem::take(&mut self.analog_levels);
        levels.clear();
        levels.extend(plan.runs.iter().map(|run| plan.sample(self, run)));
        for (run, &level) in plan.runs.iter().zip(&levels) {
            plan.publish(self, run, level);
        }
        self.analog_levels = levels;
        self.analog = Some(plan);
    }

    /// 5a. Analog cables: each run carries the strongest level put into it
    /// — by an input Redstone Port (the redstone around it) or an ALU's face
    /// — to the ALUs' faces on it and out of its output ports. Worked out
    /// from its sources each step: a source gone, the level goes.
    #[cfg(test)]
    pub(super) fn cable_networks_reference(&mut self) {
        let mut seen: FastSet<u32> = FastSet::default();
        let mut changes: Vec<(u32, u8)> = Vec::new();
        for k in 0..self.cables.len() {
            let start = self.cables[k];
            if self.get(start).block != BlockType::Cable || !seen.insert(start) {
                continue;
            }
            let (mut run, mut outs, mut level) = (vec![start], Vec::new(), 0u8);
            let mut queue = VecDeque::from([start]);
            while let Some(i) = queue.pop_front() {
                for d in Facing::ALL {
                    let Some(n) = self.at(i, d) else { continue };
                    match self.get(n).block {
                        BlockType::Cable => {
                            if seen.insert(n) {
                                run.push(n);
                                queue.push_back(n);
                            }
                        }
                        BlockType::Alu => level = level.max(self.get(n).emits(d.opposite()).0),
                        BlockType::RedstonePort { output: false } => {
                            level = level.max(self.received(n, true))
                        }
                        BlockType::RedstonePort { output: true } => outs.push(n),
                        _ => {}
                    }
                }
            }
            changes.extend(run.into_iter().chain(outs).map(|i| (i, level)));
        }
        for (i, level) in changes {
            self.get_mut(i).power = level;
        }
    }
}

#[cfg(test)]
#[path = "tests/analog_plan.rs"]
mod tests;
