//! Bind the remaining native SDK operations to the authored Mod.ys entry point.
use crate::{
    board, cables, commands, display, editor, lifecycle,
    ui::{self, alu, port, workbench},
};
use std::cell::RefCell;
use yog_api::{Registry, info};

pub(super) fn register(registry: &mut Registry, mut register_script: impl FnMut(&mut Registry)) {
    let registry = RefCell::new(registry);
    yog_script_native::ys_Register(
        || info!("[yog-vlsi] initializing VLSI microchip system..."),
        || register_script(&mut registry.borrow_mut()),
        || workbench::setup(&mut registry.borrow_mut()),
        || alu::setup(&mut registry.borrow_mut()),
        || board::setup(&mut registry.borrow_mut()),
        || port::setup(&mut registry.borrow_mut()),
        || ui::display::setup(&mut registry.borrow_mut()),
        || display::register(&mut registry.borrow_mut()),
        || editor::register(&mut registry.borrow_mut()),
        || commands::register(&mut registry.borrow_mut()),
        || cables::register(&mut registry.borrow_mut()),
        || lifecycle::register(&mut registry.borrow_mut()),
        || info!("[yog-vlsi] ready."),
    );
}
