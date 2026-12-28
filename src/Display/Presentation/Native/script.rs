//! Native client retains the target; generated VM submits only edited settings.
use std::ffi::OsStr;
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{Registry, Schema};

use super::{CHANNEL, DisplayEdit};
use crate::{
    cables::BUS_CHANNELS,
    display::{CHANNELS, MAX_SIZE},
    res::Strings,
};

yog_api::ui_include!("Display/Presentation/Views/Script/Display");

static EDIT: LazyLock<Mutex<Option<DisplayEdit>>> = LazyLock::new(Default::default);

fn enabled() -> bool {
    std::env::var_os("YOG_VLSI_SCRIPT_DISPLAY").as_deref() == Some(OsStr::new("1"))
}

#[derive(Schema)]
struct Load {
    size: i32,
    channel: i32,
    max_size: i32,
    channels: i32,
    bus_channels: i32,
    summary_format: String,
}

pub(super) fn setup(registry: &mut Registry) {
    if enabled() {
        register(registry);
    }
}

pub(super) fn open_edit(edit: &DisplayEdit) -> bool {
    *EDIT.lock() = None;
    if !enabled() {
        return false;
    }
    let request = Load {
        size: i32::from(edit.size),
        channel: i32::from(edit.channel),
        max_size: i32::from(MAX_SIZE),
        channels: i32::from(CHANNELS),
        bus_channels: i32::from(BUS_CHANNELS),
        summary_format: Strings::screen_display_channels("{first}", "{last}"),
    };
    if yog_api::call_export("yog-vlsi", "script_display_load", &request) != Some(true) {
        return false;
    }
    *EDIT.lock() = Some(edit.clone());
    open();
    true
}

#[yog_api::yog_export]
pub fn script_display_commit(size: i32, channel: i32) -> bool {
    let (Ok(size), Ok(channel)) = (u16::try_from(size), u16::try_from(channel)) else {
        return false;
    };
    if !enabled() {
        return false;
    }
    let Some(original) = EDIT.lock().clone() else {
        return false;
    };
    let out = DisplayEdit {
        size,
        channel,
        ..original
    };
    if !out.valid_fields() {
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
