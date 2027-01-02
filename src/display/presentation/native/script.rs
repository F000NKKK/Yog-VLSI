//! Native client retains the target; generated VM submits only edited settings.
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{Registry, Schema};
use yog_kit::EditSession;

use super::{DisplayEdit, CHANNEL};
use crate::{
    cables::BUS_CHANNELS,
    display::{CHANNELS, MAX_SIZE},
    res::Strings,
};

yog_api::ui_include!("display/presentation/views/script/Display");

static EDIT: LazyLock<Mutex<EditSession<DisplayEdit>>> = LazyLock::new(Default::default);

#[derive(Schema)]
pub struct DisplaySnapshot {
    present: bool,
    size: i32,
    channel: i32,
    max_size: i32,
    channels: i32,
    bus_channels: i32,
    summary_format: String,
}

pub(super) fn setup(registry: &mut Registry) {
    register(registry);
}

pub(super) fn open_edit(edit: DisplayEdit) {
    let open_requested = EDIT.lock().request(edit);
    if open_requested {
        open();
    }
}

#[yog_api::yog_export]
pub fn script_display_begin() -> DisplaySnapshot {
    let summary_format = Strings::screen_display_channels("{first}", "{last}");
    let mut session = EDIT.lock();
    let edit = session.begin();
    DisplaySnapshot {
        present: edit.is_some(),
        size: edit.map_or(0, |edit| i32::from(edit.size)),
        channel: edit.map_or(0, |edit| i32::from(edit.channel)),
        max_size: i32::from(MAX_SIZE),
        channels: i32::from(CHANNELS),
        bus_channels: i32::from(BUS_CHANNELS),
        summary_format,
    }
}

#[yog_api::yog_export]
pub fn script_display_end() -> bool {
    EDIT.lock().end();
    true
}

#[yog_api::yog_export]
pub fn script_display_commit(size: i32, channel: i32) -> bool {
    let (Ok(size), Ok(channel)) = (u16::try_from(size), u16::try_from(channel)) else {
        return false;
    };
    let Some(submission) = EDIT.lock().prepare(|original| {
        let out = DisplayEdit {
            size,
            channel,
            ..original.clone()
        };
        out.valid_fields().then_some(out)
    }) else {
        return false;
    };
    let bytes = yog_api::yog_data::to_bytes(submission.command());
    let sent = yog_api::event::net::send_to_server(CHANNEL, &bytes);
    let accepted = EDIT.lock().complete(submission, sent);
    if accepted {
        close();
    }
    accepted
}

#[cfg(test)]
mod tests;
