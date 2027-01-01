//! Native SDK module graph; the crate root and registrations are generated.

#[path = "../board/native/mod.rs"]
pub(crate) mod board;
#[path = "../cables/native/mod.rs"]
pub(crate) mod cables;
#[path = "../chip/native/mod.rs"]
pub(crate) mod chip;
#[path = "../infrastructure/commands/mod.rs"]
pub(crate) mod commands;
#[path = "../compilation/native/mod.rs"]
pub(crate) mod compile;
#[path = "../chip/designs/mod.rs"]
pub(crate) mod designs;
#[path = "../display/controller/native/mod.rs"]
pub(crate) mod display;
#[path = "../editor/native/mod.rs"]
pub(crate) mod editor;
#[path = "../graphics/native/mod.rs"]
pub(crate) mod gpu;
#[path = "../infrastructure/lifecycle/native/mod.rs"]
pub(crate) mod lifecycle;
#[path = "../infrastructure/nbt/native/mod.rs"]
pub(crate) mod nbt;
#[path = "../infrastructure/resources/native/mod.rs"]
pub(crate) mod resources;
#[path = "../infrastructure/persistence/mod.rs"]
pub(crate) mod saved;
#[path = "../infrastructure/ui/mod.rs"]
pub(crate) mod ui;
pub(crate) use ui::port;
#[path = "../simulation/native/mod.rs"]
pub mod vm;

#[cfg(test)]
#[path = "../infrastructure/tests/alloc.rs"]
pub(crate) mod test_alloc;

// Compatibility name for Rust consumers of the former crate root.
pub use crate::ScriptMod as YogVlsi;
