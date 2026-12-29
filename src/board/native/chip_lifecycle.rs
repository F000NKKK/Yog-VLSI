//! Inventory and VM ownership at the physical boundary.
use super::{AluId, Board, Installed};
use crate::{
    chip::{ChipMeta, CircuitData},
    content::Tier,
};
use yog_script_native::YsBoardChipLifecycle;

impl Board {
    /// Looks at every physical slot, including inactive slots. An existing
    /// chip keeps its running VM when the item still names the same circuit.
    pub(super) fn sync_chips(&mut self, alu: &AluId) {
        self.refresh_chips(
            |slot| {
                yog_api::event::block::inventory_slot(&alu.dimension, alu.pos(), u32::from(slot))
                    .filter(|s| Tier::from_chip(s.item.as_str()).is_some())
                    .and_then(|s| ChipMeta::from_nbt(&s.snbt))
            },
            |meta| {
                let circuit = CircuitData::load_for_chip(&meta.id)
                    .unwrap_or_else(|| CircuitData::empty(meta.tier));
                let vm = circuit.vm_with(&CircuitData::load_for_chip, 1);
                Installed::new(meta, circuit, vm)
            },
        );
    }

    fn refresh_chips(
        &mut self,
        mut read: impl FnMut(u8) -> Option<ChipMeta>,
        mut install: impl FnMut(ChipMeta) -> Installed,
    ) {
        let policy = YsBoardChipLifecycle::new();
        for (slot, entry) in self.chips.iter_mut().enumerate() {
            let candidate = read(slot as u8);
            let decision = policy.ys_Plan(
                entry.is_some(),
                entry.as_ref().map_or("", |c| c.meta.id.as_str()),
                candidate.is_some(),
                candidate.as_ref().map_or("", |meta| meta.id.as_str()),
            );
            match decision {
                YsBoardChipLifecycle::k_Keep => {}
                YsBoardChipLifecycle::k_Remove => *entry = None,
                YsBoardChipLifecycle::k_Install => {
                    let meta = candidate.expect("install requires a candidate");
                    *entry = Some(install(meta));
                }
                _ => unreachable!("unknown chip lifecycle decision"),
            }
        }
    }
}

#[cfg(test)]
mod tests;
