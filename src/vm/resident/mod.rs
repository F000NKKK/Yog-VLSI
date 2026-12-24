//! Optional installed-chip backend. The full native VM remains authoritative.
mod batch;
mod checkpoint;
mod chip;
mod inputs;
mod journal;
pub(crate) mod transport;

#[cfg(test)]
pub(crate) use checkpoint::inventory_checkpoint;
pub(crate) use checkpoint::supports_installed;
#[cfg(test)]
pub(crate) mod test_transport;
pub(crate) use chip::ResidentChip;
pub(crate) use transport::GameBus;

#[cfg(test)]
pub(crate) use super::tests::inventory_batch_snapshots::initial as inventory_fixture;

#[cfg(test)]
pub(in crate::vm) use batch::SimulationBatch;
#[cfg(test)]
pub(in crate::vm) use journal::Journal;
