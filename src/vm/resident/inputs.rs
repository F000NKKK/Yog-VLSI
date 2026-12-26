use std::collections::BTreeMap;
use yog_script_native::YsPortInputState;

/// Stable port IDs and ordered frame serialization belong to the transport.
/// The generated Yog Script model owns each port's coalescing state.
pub(super) struct PendingInputs {
    ports: BTreeMap<u32, YsPortInputState>,
    pending: bool,
}

pub(super) struct InputFrames {
    pub transient: Vec<i32>,
    pub final_values: Vec<i32>,
}

impl PendingInputs {
    pub(super) fn new(ports: impl Iterator<Item = (u32, u8)>) -> Self {
        Self {
            ports: ports
                .map(|(index, level)| (index, YsPortInputState::new(level)))
                .collect(),
            pending: false,
        }
    }

    pub(super) fn set(&mut self, index: u32, level: u8) {
        let Some(port) = self.ports.get_mut(&index) else {
            return;
        };
        self.pending |= port.ys_Set(level);
    }

    pub(super) fn take(&mut self) -> InputFrames {
        let mut frames = InputFrames {
            transient: Vec::new(),
            final_values: Vec::new(),
        };
        if !std::mem::take(&mut self.pending) {
            return frames;
        }
        for (&index, port) in &mut self.ports {
            if !port.ys_Pending() {
                continue;
            }
            if port.ys_HasTransient() {
                frames
                    .transient
                    .extend([index as i32, i32::from(port.ys_FirstChange())]);
            }
            frames
                .final_values
                .extend([index as i32, i32::from(port.ys_Desired())]);
            port.ys_Commit();
        }
        frames
    }
}

#[cfg(test)]
#[path = "../../Simulation/Tests/port_input_tests.rs"]
mod tests;
