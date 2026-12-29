//! Physical chip adapters for the authored two-phase board tick.
use super::{Board, Node, Pin, Wire};
use std::collections::HashMap;
use std::time::Instant;
use yog_script_native::YsBoardChipTick;

impl Board {
    pub(super) fn advance_chips(&mut self, before: &HashMap<Pin, u8>, deadline: Instant) {
        let count = self.saved.tier.max_chips().min(self.chips.len());
        let wires = &self.saved.wires;
        let chips = &mut self.chips;
        YsBoardChipTick::new().ys_Run(count as i32, |phase, slot| {
            let Some(chip) = &mut chips[slot as usize] else {
                return;
            };
            match phase {
                YsBoardChipTick::k_Inputs => {
                    // Port descriptors and the source snapshot are immutable
                    // while the physical VM receives its inputs.
                    for port in chip.circuit.ports.iter().filter(|p| p.dir.inputs()) {
                        let level = Wire::incoming_level(
                            wires,
                            before,
                            Node::Chip(slot as u8),
                            &port.label,
                        );
                        chip.sim.set_input(port.x, port.y, port.z, level);
                    }
                }
                YsBoardChipTick::k_Settle => {
                    chip.sim.new_tick();
                    chip.sim
                        .settle_until(chip.meta.tier.steps_per_tick(), deadline);
                }
                _ => unreachable!("unknown board chip phase"),
            }
        });
    }
}
