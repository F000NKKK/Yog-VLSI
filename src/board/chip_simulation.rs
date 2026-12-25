//! Root installed-chip dispatch. Fixed stepped trees can opt into a resident
//! lease; compiled lookup-table circuits retain ChipSim.
use crate::compile::ChipSim;
use crate::vm::resident::{
    supports_installed, transport::ResidentTransport, GameBus, NestedDefinition, ResidentChip,
};
use crate::vm::RedstoneVM;
use std::ffi::OsStr;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BackendPreference {
    Native,
    Script,
}

impl BackendPreference {
    pub(super) fn from_value(value: Option<&OsStr>) -> Self {
        if value == Some(OsStr::new("1")) {
            Self::Script
        } else {
            Self::Native
        }
    }

    pub(super) fn configured() -> Self {
        Self::from_value(std::env::var_os("YOG_VLSI_SCRIPT_SIMULATION").as_deref())
    }
}

/// Only Installed owns a remote lease, never the clonable nested ChipSim.
pub(super) enum BoardChipSimulation<T: ResidentTransport = GameBus> {
    Native(ChipSim),
    Resident(ResidentChip<T>),
}

impl<T: ResidentTransport> BoardChipSimulation<T> {
    pub(super) fn select(
        vm: RedstoneVM,
        inputs: Vec<(u32, u32, u32)>,
        outputs: Vec<(u32, u32, u32)>,
        key: &str,
        tier_steps: u32,
        preference: BackendPreference,
        transport: T,
    ) -> Self {
        if preference == BackendPreference::Script {
            if supports_installed(&vm) {
                return Self::Resident(ResidentChip::new(vm, transport, tier_steps));
            }
            if let Some(definition) = NestedDefinition::capture(&vm) {
                return Self::Resident(ResidentChip::new_nested(
                    vm, transport, definition, tier_steps,
                ));
            }
        }
        Self::Native(ChipSim::new(vm, inputs, outputs, Some(key)))
    }

    pub(super) fn set_input(&mut self, x: u32, y: u32, z: u32, level: u8) {
        match self {
            Self::Native(sim) => sim.set_input(x, y, z, level),
            Self::Resident(sim) => sim.set_input(x, y, z, level),
        }
    }

    pub(super) fn output(&self, x: u32, y: u32, z: u32) -> u8 {
        match self {
            Self::Native(sim) => sim.output(x, y, z),
            Self::Resident(sim) => sim.output(x, y, z),
        }
    }

    pub(super) fn new_tick(&mut self) {
        match self {
            Self::Native(sim) => sim.new_tick(),
            Self::Resident(sim) => sim.new_tick(),
        }
    }

    pub(super) fn settle_until(&mut self, budget: u32, deadline: Instant) -> u32 {
        match self {
            Self::Native(sim) => sim.settle_until(budget, deadline),
            Self::Resident(sim) => sim.settle_until(budget, deadline),
        }
    }
}

#[cfg(test)]
mod tests;
