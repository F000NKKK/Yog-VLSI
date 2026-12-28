//! Boundary for the authoritative native VM; the order and ownership of the
//! applied commands live in the authored SimulationBatch service.
use std::cell::RefCell;

use super::super::RedstoneVM;
use super::checkpoint::output_ports;
use yog_script_native::YsSimulationBatch;

pub(super) fn apply(batch: &YsSimulationBatch, native: &mut RedstoneVM) -> Vec<i32> {
    let native = RefCell::new(native);
    batch.ys_Apply(
        || native.borrow_mut().new_tick(),
        |index, power| {
            let mut native = native.borrow_mut();
            let (x, y, z) = native.pos(index as u32);
            native.set_port_input(x, y, z, power as u8);
        },
        |budget| {
            let mut native = native.borrow_mut();
            let steps = native.settle(budget);
            let mut result = vec![steps as i32, i32::from(native.quiet)];
            for (index, power) in output_ports(&native) {
                result.extend([index as i32, i32::from(power)]);
            }
            result
        },
    )
}
