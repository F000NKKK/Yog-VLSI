//! Opt-in script view bridge; the native client retains the original target.
use std::ffi::OsStr;
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{Registry, Schema};

use super::{CHANNEL, PortEdit, mode_from_wire, valid_fields};
use crate::{cables, res::Strings, vm::PortMode};

yog_api::ui_include!("Cables/Port/Views/Script/Port");

static EDIT: LazyLock<Mutex<Option<PortEdit>>> = LazyLock::new(|| Mutex::new(None));

fn enabled() -> bool {
    std::env::var_os("YOG_VLSI_SCRIPT_PORT").as_deref() == Some(OsStr::new("1"))
}

#[derive(Schema)]
struct Load {
    label: String,
    mode: i32,
    channel: i32,
    redstone: bool,
    chip_title: String,
    redstone_title: String,
    channel_limit: i32,
}

pub(super) fn setup(registry: &mut Registry) {
    if enabled() {
        register(registry);
    }
}

pub(super) fn open_edit(edit: &PortEdit) -> bool {
    // A previous edit must never survive a failed/new load.
    *EDIT.lock() = None;
    if !enabled() {
        return false;
    }
    let request = Load {
        label: edit.label.clone(),
        mode: match edit.mode {
            PortMode::Input => 0,
            PortMode::Output => 1,
            PortMode::Bidirectional => 2,
        },
        channel: i32::from(edit.channel),
        redstone: edit.redstone,
        chip_title: Strings::screen_port_title(),
        redstone_title: Strings::screen_port_redstone_title(),
        channel_limit: i32::from(cables::BUS_CHANNELS),
    };
    if yog_api::call_export("yog-vlsi", "script_port_load", &request) != Some(true) {
        return false;
    }
    *EDIT.lock() = Some(edit.clone());
    open();
    true
}

#[yog_api::yog_export]
pub fn script_port_commit(label: String, mode: i32, channel: String) -> bool {
    let Some(mode) = mode_from_wire(mode) else {
        return false;
    };
    if !enabled() {
        return false;
    }
    let Some(original) = EDIT.lock().clone() else {
        return false;
    };
    let out = original.with_fields(&label, mode, &channel);
    if !valid_fields(&out) {
        return false;
    }
    let bytes = yog_api::yog_data::to_bytes(&out);
    if !yog_api::event::net::send_to_server(CHANNEL, &bytes) {
        return false;
    }
    *EDIT.lock() = None;
    close();
    true
}

#[cfg(test)]
mod tests;
