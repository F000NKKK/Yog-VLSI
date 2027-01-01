//! Native packet target and lifecycle adapter for the generated Port view.
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{Registry, Schema};
use yog_kit::EditSession;

use super::{CHANNEL, PortEdit, mode_from_wire, valid_fields};
use crate::{cables, res::Strings, vm::PortMode};

yog_api::ui_include!("cables/port/views/script/Port");

static EDIT: LazyLock<Mutex<EditSession<PortEdit>>> = LazyLock::new(Default::default);

#[derive(Schema)]
pub struct PortSnapshot {
    present: bool,
    label: String,
    mode: i32,
    channel: i32,
    redstone: bool,
    title: String,
    channel_limit: i32,
}

impl PortSnapshot {
    fn from_edit(edit: Option<&PortEdit>) -> Self {
        Self {
            present: edit.is_some(),
            label: edit.map_or_else(String::new, |edit| edit.label.clone()),
            mode: edit.map_or(0, |edit| match edit.mode {
                PortMode::Input => 0,
                PortMode::Output => 1,
                PortMode::Bidirectional => 2,
            }),
            channel: edit.map_or(0, |edit| i32::from(edit.channel)),
            redstone: edit.is_some_and(|edit| edit.redstone),
            title: String::new(),
            channel_limit: i32::from(cables::BUS_CHANNELS),
        }
    }
}

pub(super) fn setup(registry: &mut Registry) {
    register(registry);
}

pub(super) fn open_edit(edit: PortEdit) {
    let open_requested = EDIT.lock().request(edit);
    if open_requested {
        open();
    }
}

#[yog_api::yog_export]
pub fn script_port_begin() -> PortSnapshot {
    let mut snapshot = PortSnapshot::from_edit(EDIT.lock().begin());
    if snapshot.present {
        snapshot.title = if snapshot.redstone {
            Strings::screen_port_redstone_title()
        } else {
            Strings::screen_port_title()
        };
    }
    snapshot
}

#[yog_api::yog_export]
pub fn script_port_end() -> bool {
    EDIT.lock().end();
    true
}

#[yog_api::yog_export]
pub fn script_port_commit(label: String, mode: i32, channel: String) -> bool {
    let Some(mode) = mode_from_wire(mode) else {
        return false;
    };
    let Some(submission) = EDIT.lock().prepare(|original| {
        let out = original.with_fields(&label, mode, &channel);
        valid_fields(&out).then_some(out)
    }) else {
        return false;
    };
    let bytes = yog_api::yog_data::to_bytes(submission.command());
    let sent = yog_api::event::net::send_to_server(CHANNEL, &bytes);
    let accepted = EDIT.lock().complete(submission, sent);
    if accepted {
        close();
    }
    // A replaced screen must never be closed by a stale submission.
    accepted
}

#[cfg(test)]
mod tests;
