//! A compiled circuit table owns snapshots and dense output frames.

use std::collections::HashMap;
use yog_script_native::YsTableOutputLayout;

use crate::vm::RedstoneVM;

/// One transition: where it ends, its steps, the outputs after each.
pub(super) struct Move {
    pub(super) next: usize,
    pub(super) steps: u32,
    /// Byte offset of the first frame in the table's contiguous trail.
    pub(super) output_start: usize,
}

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
    /// What applying a mask in a state does: `moves[state][mask]`.
    pub(super) moves: Vec<Vec<Move>>,
    /// Each state's fingerprint, to find a running VM's place in it.
    pub(super) fingerprints: HashMap<u64, usize>,
}

impl Table {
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
    pub(super) fn transition_output(&self, transition: &Move, step: u32, port: usize) -> u8 {
        assert!(
            step > 0 && step <= transition.steps,
            "output step is outside the transition"
        );
        self.trail[self.output_offset(transition.output_start, step as usize - 1, port)]
    }
}
