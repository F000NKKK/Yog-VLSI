//! Native event registration. Ordering is authored in ServerLifecycle.ys.
use crate::{
    board, cables, display, editor,
    ui::{self, port, workbench},
};
use yog_api::{di::Scope, Registry};

#[yog_api::script_export(ServerLifecycleHost)]
pub(crate) fn register(registry: &mut Registry, services: &Scope) {
    let display_bus = services
        .resolve::<yog_script_native::YsDisplayBusService>()
        .expect("DisplayBusService registered by Mod.ys");
    registry.on::<yog_api::event::server::game::Tick, _>(move |_, _| {
        yog_script_native::ys_ServerTick(
            cables::tick_inputs,
            board::tick,
            || display::tick(&display_bus),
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

#[cfg(test)]
#[path = "../tests/lifecycle_tests.rs"]
mod lifecycle_tests;
