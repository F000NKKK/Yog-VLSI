//! Native packet target and lifecycle adapter for the generated Port view.
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{Registry, Schema};

use super::{CHANNEL, PortEdit, mode_from_wire, valid_fields};
use crate::{cables, res::Strings, vm::PortMode};

yog_api::ui_include!("cables/port/views/script/Port");

#[derive(Default)]
struct EditSession {
    pending: Option<PortEdit>,
    active: Option<PortEdit>,
    revision: u64,
}

impl EditSession {
    fn request(&mut self, edit: PortEdit) -> bool {
        self.end();
        // Open is deferred onto the render thread. A queued open consumes
        // the latest pending target; do not enqueue a second empty screen.
        self.pending.replace(edit).is_none()
    }

    fn begin(&mut self) -> Option<PortEdit> {
        self.end();
        self.active = self.pending.take();
        self.active.clone()
    }

    fn end(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.active = None;
    }

    fn take_valid(
        &mut self,
        label: &str,
        mode: PortMode,
        channel: &str,
    ) -> Option<(u64, PortEdit, PortEdit)> {
        let original = self.active.as_ref()?;
        let out = original.with_fields(label, mode, channel);
        if !valid_fields(&out) {
            return None;
        }
        let original = self.active.take()?;
        Some((self.revision, original, out))
    }

    fn finish(&mut self, revision: u64, original: PortEdit, sent: bool) -> bool {
        if self.revision != revision {
            return false;
        }
        if sent {
            self.end();
        } else {
            self.active = Some(original);
        }
        sent
    }
}

static EDIT: LazyLock<Mutex<EditSession>> = LazyLock::new(|| Mutex::new(EditSession::default()));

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
            title: edit.map_or_else(String::new, |edit| {
                if edit.redstone {
                    Strings::screen_port_redstone_title()
                } else {
                    Strings::screen_port_title()
                }
            }),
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
    let edit = EDIT.lock().begin();
    PortSnapshot::from_edit(edit.as_ref())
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
    let Some((revision, original, out)) = EDIT.lock().take_valid(&label, mode, &channel) else {
        return false;
    };
    let bytes = yog_api::yog_data::to_bytes(&out);
    let sent = yog_api::event::net::send_to_server(CHANNEL, &bytes);
    let accepted = EDIT.lock().finish(revision, original, sent);
    if accepted {
        close();
    }
    // A replaced screen must never be closed by a stale submission.
    accepted
}

#[cfg(test)]
mod tests;
