//! Boundary for the authoritative native VM. Authored services own the frame
//! and recovery history; this adapter only exposes native VM actions.
use std::cell::RefCell;

use super::super::RedstoneVM;
use super::checkpoint::output_ports;
use yog_script_native::{YsResidentJournal, YsResidentReplay, YsSimulationBatch};

struct BatchHost<'a> {
    native: RefCell<&'a mut RedstoneVM>,
}

impl<'a> BatchHost<'a> {
    fn new(native: &'a mut RedstoneVM) -> Self {
        Self {
            native: RefCell::new(native),
        }
    }

    fn begin(&self) {
        self.native.borrow_mut().new_tick();
    }

    fn input(&self, index: i32, power: i32) {
        let mut native = self.native.borrow_mut();
        let (x, y, z) = native.pos(index as u32);
        native.set_port_input(x, y, z, power as u8);
    }

    fn settle(&self, budget: u32) -> Vec<i32> {
        let mut native = self.native.borrow_mut();
        let steps = native.settle(budget);
        let mut result = vec![steps as i32, i32::from(native.quiet)];
        for (index, power) in output_ports(&native) {
            result.extend([index as i32, i32::from(power)]);
        }
        result
    }
}

pub(super) fn apply(batch: &YsSimulationBatch, native: &mut RedstoneVM) -> Vec<i32> {
    let host = BatchHost::new(native);
    batch.ys_Apply(
        || host.begin(),
        |index, power| host.input(index, power),
        |budget| host.settle(budget),
    )
}

pub(in super::super) fn replay(
    journal: &mut YsResidentJournal,
    native: &mut RedstoneVM,
) -> YsResidentReplay {
    let host = BatchHost::new(native);
    journal.ys_Replay(
        || host.begin(),
        |index, power| host.input(index, power),
        |budget| host.settle(budget),
    )
}
