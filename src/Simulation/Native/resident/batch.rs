use super::super::RedstoneVM;
use super::checkpoint::output_ports;

/// Owned simulation command. The journal records this, not a remote lease
/// request; provider generations and message IDs are transport concerns.
pub(in crate::vm) struct SimulationBatch {
    pub updates: Vec<i32>,
    pub budget: u32,
    pub new_tick: bool,
}

impl SimulationBatch {
    pub fn new(updates: Vec<i32>, budget: u32, new_tick: bool) -> Self {
        Self {
            updates,
            budget,
            new_tick,
        }
    }

    /// The native VM remains authoritative. No projected state is imported
    /// from a remote response, including after an uncertain request.
    pub fn apply(&self, native: &mut RedstoneVM) -> Vec<i32> {
        if self.new_tick {
            native.new_tick();
        }
        for &[index, power] in self.updates.as_chunks::<2>().0 {
            let (x, y, z) = native.pos(index as u32);
            native.set_port_input(x, y, z, power as u8);
        }
        let steps = native.settle(self.budget);
        let mut result = vec![steps as i32, i32::from(native.quiet)];
        for (index, power) in output_ports(native) {
            result.extend([index as i32, i32::from(power)]);
        }
        result
    }
}
