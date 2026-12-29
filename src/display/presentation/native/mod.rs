//! The Display's screen (`display.yui`, this file is its code-behind):
//! right-click a Display (any block of its picture) to set its size and
//! first bus channel.

yog_api::ui_include!("display/presentation/views/native/display");

mod script;

use std::collections::HashMap;
use yog_api::Schema;
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{BlockPos, EventPhase, Registry};
use yog_kit::prelude::*;

use crate::cables::BUS_CHANNELS;
use crate::content::Blocks;
use crate::display::{self, CHANNELS, MAX_SIZE};
use crate::res::Strings;

/// Server → client: the Display to edit. Client → server: what it became.
const CHANNEL: &str = "yog-vlsi:display";

#[derive(Debug, Clone, PartialEq, Eq, Schema)]
struct DisplayEdit {
    dimension: String,
    pos: (i32, i32, i32),
    size: u16,
    channel: u16,
}

const MAX_FIRST: u16 = BUS_CHANNELS - CHANNELS + 1;

static PENDING: LazyLock<Mutex<HashMap<String, DisplayEdit>>> = LazyLock::new(Default::default);

impl DisplayEdit {
    fn same_target(&self, expected: &Self) -> bool {
        self.dimension == expected.dimension && self.pos == expected.pos
    }

    fn with_fields(&self, size: &str, channel: &str) -> Self {
        Self {
            size: size
                .trim()
                .parse::<u16>()
                .unwrap_or(self.size)
                .clamp(1, MAX_SIZE),
            channel: first_channel(channel),
            ..self.clone()
        }
    }

    fn valid_fields(&self) -> bool {
        (1..=MAX_SIZE).contains(&self.size) && (1..=MAX_FIRST).contains(&self.channel)
    }
}

fn first_channel(channel: &str) -> u16 {
    channel
        .trim()
        .parse::<u16>()
        .unwrap_or(1)
        .clamp(1, MAX_FIRST)
}

fn valid_submission(
    edit: &DisplayEdit,
    expected: &DisplayEdit,
    current_id: &str,
    current: Option<&display::Display>,
) -> bool {
    edit.same_target(expected)
        && edit.valid_fields()
        && current_id == Blocks::DISPLAY
        && current.is_some_and(|d| d.size == expected.size && d.channel == expected.channel)
}

pub fn clear_pending() {
    PENDING.lock().clear();
}

/// Invalidate edits when their original Display is removed, even if replaced.
pub fn invalidate_pending(dimension: &str, pos: BlockPos) {
    PENDING
        .lock()
        .retain(|_, edit| edit.dimension != dimension || edit.pos != (pos.x, pos.y, pos.z));
}

#[derive(Default)]
pub struct DisplayVm {
    edit: Option<DisplayEdit>,
    size: String,
    channel: String,
}

impl ViewModel for DisplayVm {}

impl DisplayVm {
    fn load(&mut self, edit: DisplayEdit) {
        self.size = edit.size.to_string();
        self.channel = edit.channel.to_string();
        self.edit = Some(edit);
    }
    fn first(&self) -> u16 {
        first_channel(&self.channel)
    }
    /// What the channels from the first carry.
    pub fn channels(&self) -> String {
        let first = self.first();
        Strings::screen_display_channels(first, first + CHANNELS - 1)
    }
    pub fn done(&mut self) {
        if let Some(edit) = &self.edit {
            let out = edit.with_fields(&self.size, &self.channel);
            let bytes = yog_api::yog_data::to_bytes(&out);
            yog_api::event::net::send_to_server(CHANNEL, &bytes);
        }
        close();
    }
}

#[yog_api::script_export(DisplayViewHost)]
pub fn setup(registry: &mut Registry) {
    let screen = register(registry);
    script::setup(registry);

    registry.on_client_packet(CHANNEL, move |ev| {
        if let Ok(edit) = yog_api::yog_data::read_bytes::<DisplayEdit>(&ev.payload)
            && !script::open_edit(&edit)
        {
            screen.update(move |vm| vm.load(edit));
            open();
        }
    });

    registry.on_packet(CHANNEL, |ev| {
        let Ok(edit) = yog_api::yog_data::read_bytes::<DisplayEdit>(&ev.payload) else {
            return;
        };
        let Some(expected) = PENDING.lock().get(&ev.player).cloned() else {
            return;
        };
        if !edit.same_target(&expected) || !edit.valid_fields() {
            return;
        }
        let (x, y, z) = edit.pos;
        let pos = BlockPos { x, y, z };
        let Some(state) = yog_api::event::block::state(&edit.dimension, pos) else {
            return;
        };
        let id = state.split('[').next().unwrap_or(&state);
        let current = display::get(&edit.dimension, pos);
        if !valid_submission(&edit, &expected, id, current.as_ref()) {
            return;
        }
        {
            let mut pending = PENDING.lock();
            if pending.get(&ev.player) != Some(&expected) {
                return;
            }
            pending.remove(&ev.player);
        }
        if display::configure(&edit.dimension, pos, edit.size, edit.channel).is_err() {
            yog_api::event::chat::actionbar(&ev.player, Strings::display_no_room(edit.size));
        }
    });

    registry.on::<yog_api::event::player::session::Leave, _>(|ev, _| {
        PENDING.lock().remove(&ev.player_name);
    });

    registry.on::<yog_api::event::block::Use, _>(|e, cx| -> bool {
        let phase = cx.phase();
        // The Display or any block of its picture.
        if phase != EventPhase::Pre
            || (e.block_id != Blocks::DISPLAY && e.block_id != Blocks::DISPLAY_PART)
        {
            return true;
        }
        let Some(at) = display::owner(&e.dimension, e.pos) else {
            return true;
        };
        let Some(d) = display::get(&e.dimension, at) else {
            return true;
        };
        let edit = DisplayEdit {
            dimension: e.dimension.clone(),
            pos: (at.x, at.y, at.z),
            size: d.size,
            channel: d.channel,
        };
        let bytes = yog_api::yog_data::to_bytes(&edit);
        PENDING.lock().insert(e.player_name.clone(), edit);
        yog_api::event::net::send_to_player(&e.player_name, CHANNEL, &bytes);
        false
    });
}

#[cfg(test)]
mod tests;
