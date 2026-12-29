//! Optional installed-chip backend. The full native VM remains authoritative.
mod batch_host;
mod checkpoint;
mod chip;
#[cfg(test)]
#[path = "../../Resident/Tests/journal_budget_tests.rs"]
mod journal_budget_tests;
#[cfg(test)]
#[path = "../../Resident/Tests/journal_host_tests.rs"]
mod journal_host_tests;
#[cfg(test)]
#[path = "../../Resident/Tests/journal_replay_tests.rs"]
mod journal_replay_tests;
mod nested_definition;
mod nested_proof;
#[cfg(test)]
#[path = "../../../Cables/Tests/port_input_tests.rs"]
mod port_input_tests;
#[cfg(test)]
#[path = "../../Resident/Tests/resident_outputs_tests.rs"]
mod resident_outputs_tests;
#[cfg(test)]
#[path = "../../Resident/Tests/resident_schedule_tests.rs"]
mod resident_schedule_tests;
#[cfg(test)]
#[path = "../../Resident/Tests/simulation_batch_tests.rs"]
mod simulation_batch_tests;
pub(crate) mod transport;

#[cfg(test)]
pub(crate) use checkpoint::inventory_checkpoint;
pub(crate) use checkpoint::supports_installed;
#[cfg(test)]
pub(crate) mod test_transport;
pub(crate) use chip::ResidentChip;
pub(crate) use nested_definition::NestedDefinition;
pub(crate) use transport::GameBus;

#[cfg(test)]
pub(crate) use super::tests::inventory_batch_snapshots::initial as inventory_fixture;

#[cfg(test)]
pub(in crate::vm) use batch_host::replay as replay_journal;
#[cfg(test)]
pub(in crate::vm) use yog_script_native::YsResidentJournal as Journal;

#[cfg(test)]
pub(crate) use super::tests::nested_recursive_snapshots::resident::assert_native_anchor as assert_nested_native;
#[cfg(test)]
pub(crate) use super::tests::nested_recursive_snapshots::{
    board as nested_fixture, keyed_board as keyed_nested_fixture,
};
