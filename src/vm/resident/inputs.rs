use std::collections::BTreeMap;

/// Stable port IDs never move under a piston. A change back to the last
/// transmitted value still dirties the native VM, even with zero budget.
struct PortInput {
    sent: u8,
    desired: u8,
    first_change: Option<u8>,
}

pub(super) struct PendingInputs {
    ports: BTreeMap<u32, PortInput>,
}

pub(super) struct InputFrames {
    pub transient: Vec<i32>,
    pub final_values: Vec<i32>,
}

impl PendingInputs {
    pub(super) fn new(ports: impl Iterator<Item = (u32, u8)>) -> Self {
        Self {
            ports: ports
                .map(|(index, level)| {
                    (
                        index,
                        PortInput {
                            sent: level,
                            desired: level,
                            first_change: None,
                        },
                    )
                })
                .collect(),
        }
    }

    pub(super) fn set(&mut self, index: u32, level: u8) {
        let Some(port) = self.ports.get_mut(&index) else {
            return;
        };
        if port.desired == level {
            return;
        }
        port.desired = level;
        if port.first_change.is_none() {
            port.first_change = Some(level);
        }
    }

    pub(super) fn take(&mut self) -> InputFrames {
        let mut frames = InputFrames {
            transient: Vec::new(),
            final_values: Vec::new(),
        };
        for (&index, port) in &mut self.ports {
            let Some(first) = port.first_change.take() else {
                continue;
            };
            if port.sent == port.desired {
                frames.transient.extend([index as i32, i32::from(first)]);
            }
            frames
                .final_values
                .extend([index as i32, i32::from(port.desired)]);
            port.sent = port.desired;
        }
        frames
    }
}
