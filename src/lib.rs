//! Yog VLSI — Very Large Scale Integration.

mod board;
mod cables;
mod chip;
mod commands;
mod compile;
mod designs;
mod display;
mod editor;
mod gpu;
#[cfg(test)]
mod lifecycle_tests;
mod nbt;
mod resources;
mod saved;
mod ui;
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
/// Lifecycle.ys, with direct Rust callbacks until the components migrate.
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
