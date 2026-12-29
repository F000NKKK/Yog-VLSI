//! Yog VLSI — Very Large Scale Integration.

#[path = "Board/Native/mod.rs"]
mod board;
#[path = "Cables/Native/mod.rs"]
mod cables;
#[path = "Chip/Native/mod.rs"]
mod chip;
#[path = "Infrastructure/Commands/mod.rs"]
mod commands;
#[path = "Compilation/Native/mod.rs"]
mod compile;
#[path = "Chip/Designs/mod.rs"]
mod designs;
#[path = "Display/Controller/Native/mod.rs"]
mod display;
#[path = "Editor/Native/mod.rs"]
mod editor;
#[path = "Graphics/Native/mod.rs"]
mod gpu;
#[cfg(test)]
#[path = "Infrastructure/Lifecycle/Tests/lifecycle_tests.rs"]
mod lifecycle_tests;
#[path = "Infrastructure/Nbt/Native/mod.rs"]
mod nbt;
#[path = "Infrastructure/Resources/Native/mod.rs"]
mod resources;
#[path = "Infrastructure/Persistence/mod.rs"]
mod saved;
#[path = "Infrastructure/Ui/mod.rs"]
mod ui;
#[path = "Simulation/Native/mod.rs"]
pub mod vm;

use ui::{alu, port, workbench};

// `crate::res` — typed accessors for resources/*.yres (Strings::...).
yog_api::resources!();
// `crate::content` — ids and definitions of content/ blocks and items.
yog_api::content!();

use std::cell::RefCell;
use yog_api::{Mod, Registry, info};

pub struct YogVlsi;

impl Mod for YogVlsi {
    fn register(registry: &mut Registry) {
        let registry = RefCell::new(registry);
        yog_script_native::ys_Initialize(
            || info!("[yog-vlsi] initializing VLSI microchip system..."),
            || yog_script_native::register(&mut registry.borrow_mut()),
            || workbench::setup(&mut registry.borrow_mut()),
            || alu::setup(&mut registry.borrow_mut()),
            || board::setup(&mut registry.borrow_mut()),
            || port::setup(&mut registry.borrow_mut()),
            || ui::display::setup(&mut registry.borrow_mut()),
            || display::register(&mut registry.borrow_mut()),
            || editor::register(&mut registry.borrow_mut()),
            || commands::register(&mut registry.borrow_mut()),
            || cables::register(&mut registry.borrow_mut()),
            || lifecycle(&mut registry.borrow_mut()),
            || info!("[yog-vlsi] ready."),
        );
    }
}

/// Native host event registration. The sequence itself is authored in
/// Infrastructure/Lifecycle/Lifecycle.ys, with direct Rust callbacks until the components migrate.
fn lifecycle(registry: &mut Registry) {
    registry.on::<yog_api::event::server::game::Tick, _>(|_, _| {
        yog_script_native::ys_ServerTick(
            cables::tick_inputs,
            board::tick,
            display::tick,
            cables::tick_outputs,
            workbench::tick,
        );
    });
    registry.on::<yog_api::event::server::life::Started, _>(|_, _| {
        yog_script_native::ys_ServerStarted(
            workbench::load_resources,
            board::load,
            cables::load,
            editor::load,
            port::load,
            display::load,
            ui::display::clear_pending,
        );
    });
    registry.on::<yog_api::event::server::life::Saving, _>(|_, _| {
        yog_script_native::ys_ServerSaving(
            editor::save_sessions,
            workbench::save_resources,
            board::save,
            cables::save,
            port::save,
            display::save,
        );
    });
}

yog_api::export_mod!(YogVlsi);
