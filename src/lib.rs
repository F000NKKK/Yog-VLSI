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

use yog_api::{Mod, Registry, info};

pub struct YogVlsi;

impl Mod for YogVlsi {
    fn register(registry: &mut Registry) {
        info!("[yog-vlsi] initializing VLSI microchip system...");
        yog_script_native::register(registry);
        workbench::setup(registry);
        alu::setup(registry);
        board::setup(registry);
        port::setup(registry);
        ui::display::setup(registry);
        display::register(registry);
        editor::register(registry);
        commands::register(registry);
        cables::register(registry);

        lifecycle(registry);
        info!("[yog-vlsi] ready.");
    }
}

/// Native host event registration. The sequence itself is authored in
/// Infrastructure/Lifecycle/Infrastructure/Lifecycle/Lifecycle.ys, with direct Rust callbacks until the components migrate.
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
