//! A compiled circuit table owns snapshots and dense output frames.

use std::collections::HashMap;
use yog_script_native::{YsTableAnalysisStep, YsTableMove, YsTableOutputLayout};

use super::{append_outputs, transition_rows::TransitionRows, MAX_STEPS, ON};
use crate::vm::RedstoneVM;

/// A circuit's table.
pub struct Table {
    /// Each state's VM, and its outputs.
    pub(super) snapshots: Vec<RedstoneVM>,
    pub(super) outputs: Vec<u8>,
    /// All traced output steps, contiguous in transition order.
    pub(super) trail: Vec<u8>,
    pub(super) output_layout: YsTableOutputLayout,
    /// The inputs each state was reached with (as a mask).
    pub(super) inputs: Vec<u32>,
    /// What applying a mask in a state does, in dense state/mask order.
    pub(super) moves: TransitionRows,
    /// Each state's fingerprint, to find a running VM's place in it.
    pub(super) fingerprints: HashMap<u64, usize>,
}

impl Table {
    /// Attempt exactly one transition in state-major, mask-minor order.
    /// The analysis service decides which transition is next.
    pub(super) fn explore_transition(
        &mut self,
        state: usize,
        mask: u32,
        ins: &[(u32, u32, u32)],
        outs: &[(u32, u32, u32)],
    ) -> YsTableAnalysisStep {
        if mask == 0 {
            self.moves.reserve_row();
        }
        let mut vm = self.snapshots[state].clone();
        for (i, &(x, y, z)) in ins.iter().enumerate() {
            vm.set_port_input(x, y, z, if mask >> i & 1 == 1 { ON } else { 0 });
        }
        let output_start = self.trail.len();
        let steps = vm.settle_traced(MAX_STEPS, &mut |vm| {
            append_outputs(&mut self.trail, vm, outs)
        });
        if steps == MAX_STEPS {
            return YsTableAnalysisStep::new(false, self.snapshots.len() as i32);
        }
        let fingerprint = vm.fingerprint(ins);
        let next = match self.fingerprints.get(&fingerprint) {
            Some(&known) => known,
            None => {
                let next = self.snapshots.len();
                self.fingerprints.insert(fingerprint, next);
                append_outputs(&mut self.outputs, &vm, outs);
                self.inputs.push(mask);
                self.snapshots.push(vm);
                next
            }
        };
        self.moves.push(next, steps, output_start);
        YsTableAnalysisStep::new(true, self.snapshots.len() as i32)
    }

    /// A frame must have been appended in full before the table is shared.
    /// The generated layout retains the per-frame port bound of the old rows.
    #[inline]
    fn output_offset(&self, start: usize, frame: usize, port: usize) -> usize {
        let port = i64::try_from(port).expect("output port index");
        assert!(
            self.output_layout.ys_ContainsPort(port),
            "output port is outside the frame"
        );
        self.output_layout
            .ys_Offset(start as i64, frame as i64, port) as usize
    }

    #[inline]
    pub(super) fn state_output(&self, state: usize, port: usize) -> u8 {
        self.outputs[self.output_offset(0, state, port)]
    }

    #[inline]
    pub(super) fn transition_output(&self, transition: &YsTableMove, step: u32, port: usize) -> u8 {
        assert!(
            step > 0 && step <= transition.ys_Steps() as u32,
            "output step is outside the transition"
        );
        self.trail[self.output_offset(
            transition.ys_OutputStart() as usize,
            step as usize - 1,
            port,
        )]
    }
}
