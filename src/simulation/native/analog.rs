//! Immutable analog contacts in ascending-run and BFS order. Authored
//! shared YS records describe the same ranges and directional contacts on
//! the native and JVM paths. Sparse traversal moves its packed columns into
//! the shared authored read-only models without copying the buffers.
use super::{BlockType, Facing, FastSet, RedstoneVM};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use yog_script_native::{
    YsAnalogCableFace, YsAnalogCableFaceColumn, YsAnalogCableRange, YsAnalogCableRun,
    YsCellRankColumn,
};

fn span(start: usize, end: usize) -> Option<YsAnalogCableRange> {
    Some(YsAnalogCableRange::new(
        i32::try_from(start).ok()?,
        i32::try_from(end).ok()?,
    ))
}

fn bounds(range: YsAnalogCableRange) -> Range<i32> {
    range.ys_Start()..range.ys_End()
}

pub(super) struct AnalogCablePlan {
    cables: YsCellRankColumn,
    inputs: YsCellRankColumn,
    outputs: YsCellRankColumn,
    faces: YsAnalogCableFaceColumn,
    runs: Vec<YsAnalogCableRun>,
}

#[derive(Default)]
struct AnalogCableTraversal {
    cables: Vec<i32>,
    inputs: Vec<i32>,
    outputs: Vec<i32>,
    faces: Vec<YsAnalogCableFace>,
    runs: Vec<YsAnalogCableRun>,
}

impl AnalogCableTraversal {
    fn trace(
        &mut self,
        vm: &RedstoneVM,
        start: u32,
        seen: &mut FastSet<u32>,
    ) -> Option<YsAnalogCableRun> {
        let c = self.cables.len();
        let i = self.inputs.len();
        let o = self.outputs.len();
        let f = self.faces.len();
        self.cables.push(start as i32);
        let mut cursor = c;
        while cursor < self.cables.len() {
            let at = self.cables[cursor] as u32;
            cursor += 1;
            for face in Facing::ALL {
                let Some(next) = vm.at(at, face) else {
                    continue;
                };
                match vm.get(next).block {
                    BlockType::Cable if seen.insert(next) => self.cables.push(next as i32),
                    BlockType::Alu => self.faces.push(YsAnalogCableFace::new(
                        next as i32,
                        face.opposite().index() as i32,
                    )),
                    BlockType::RedstonePort { output: false } => self.inputs.push(next as i32),
                    BlockType::RedstonePort { output: true } => self.outputs.push(next as i32),
                    _ => {}
                }
            }
        }
        Some(YsAnalogCableRun::new(
            span(c, self.cables.len())?,
            span(i, self.inputs.len())?,
            span(o, self.outputs.len())?,
            span(f, self.faces.len())?,
        ))
    }

    fn finish(self) -> Option<AnalogCablePlan> {
        let cable_count = i32::try_from(self.cables.len()).ok()?;
        let input_count = i32::try_from(self.inputs.len()).ok()?;
        let output_count = i32::try_from(self.outputs.len()).ok()?;
        let face_count = i32::try_from(self.faces.len()).ok()?;
        Some(AnalogCablePlan {
            cables: YsCellRankColumn::new(self.cables, cable_count),
            inputs: YsCellRankColumn::new(self.inputs, input_count),
            outputs: YsCellRankColumn::new(self.outputs, output_count),
            faces: YsAnalogCableFaceColumn::new(self.faces, face_count),
            runs: self.runs,
        })
    }
}

impl AnalogCablePlan {
    fn build(vm: &RedstoneVM) -> Option<Self> {
        let mut traversal = AnalogCableTraversal::default();
        let mut seen = FastSet::default();
        for &start in &vm.cables {
            if vm.get(start).block == BlockType::Cable && seen.insert(start) {
                let run = traversal.trace(vm, start, &mut seen)?;
                traversal.runs.push(run);
            }
        }
        traversal.finish()
    }

    fn sample(&self, vm: &RedstoneVM, run: &YsAnalogCableRun) -> u8 {
        let mut level = 0;
        for index in bounds(run.ys_Inputs()) {
            level = level.max(vm.received(self.inputs.ys_get_Item(index) as u32, true));
        }
        for index in bounds(run.ys_AluFaces()) {
            let contact = self.faces.ys_get_Item(index);
            // Packed u32 host IDs retain their bits in the signed shared
            // record; the face is one of the six authored directions.
            let cell = contact.ys_Rank() as u32;
            let face = Facing::ALL[contact.ys_Face() as usize];
            level = level.max(vm.get(cell).emits(face).0);
        }
        level
    }

    fn publish(&self, vm: &mut RedstoneVM, run: &YsAnalogCableRun, level: u8) {
        for index in bounds(run.ys_Cables()) {
            vm.get_mut(self.cables.ys_get_Item(index) as u32).power = level;
        }
        for index in bounds(run.ys_Outputs()) {
            vm.get_mut(self.outputs.ys_get_Item(index) as u32).power = level;
        }
    }
}

impl RedstoneVM {
    pub(super) fn cable_networks(&mut self) {
        if self.cables.is_empty() {
            return;
        }
        let plan = if let Some(plan) = self.analog.take() {
            plan
        } else if let Some(plan) = AnalogCablePlan::build(self) {
            Arc::new(plan)
        } else {
            // The authored range uses JVM-compatible i32 indices. Preserve
            // arbitrary host sizes without truncating or imposing a limit.
            self.cable_networks_reference();
            return;
        };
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
