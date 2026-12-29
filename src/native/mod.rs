//! Native SDK module graph; the crate root and registrations are generated.

#[path = "../Board/Native/mod.rs"]
pub(crate) mod board;
#[path = "../Cables/Native/mod.rs"]
pub(crate) mod cables;
#[path = "../Chip/Native/mod.rs"]
pub(crate) mod chip;
#[path = "../Infrastructure/Commands/mod.rs"]
pub(crate) mod commands;
#[path = "../Compilation/Native/mod.rs"]
pub(crate) mod compile;
#[path = "../Chip/Designs/mod.rs"]
pub(crate) mod designs;
#[path = "../Display/Controller/Native/mod.rs"]
pub(crate) mod display;
#[path = "../Editor/Native/mod.rs"]
pub(crate) mod editor;
#[path = "../Graphics/Native/mod.rs"]
pub(crate) mod gpu;
#[path = "../Infrastructure/Lifecycle/Native/mod.rs"]
pub(crate) mod lifecycle;
#[path = "../Infrastructure/Nbt/Native/mod.rs"]
pub(crate) mod nbt;
#[path = "../Infrastructure/Resources/Native/mod.rs"]
pub(crate) mod resources;
#[path = "../Infrastructure/Persistence/mod.rs"]
pub(crate) mod saved;
#[path = "../Infrastructure/Ui/mod.rs"]
pub(crate) mod ui;
pub(crate) use ui::port;
#[path = "../Simulation/Native/mod.rs"]
pub mod vm;

// Compatibility name for Rust consumers of the former crate root.
pub use crate::ScriptMod as YogVlsi;
