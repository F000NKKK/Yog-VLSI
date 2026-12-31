//! Owns the client display picture cache and retired GPU handles.
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use yog_api::gfx_gl::Texture;

use super::{Frame, Key};
use crate::gpu;

const FORGET_AFTER: Duration = Duration::from_secs(3);

pub(super) struct Shown {
    pub(super) frame: Frame,
    heard: Instant,
    pub(super) heard_at_creation: Instant,
    pub(super) spins: bool,
    pub(super) texture: Option<Texture>,
    pub(super) aspect: f32,
    pub(super) drawn: Option<Instant>,
}

#[derive(Default)]
pub(super) struct DisplayFrames {
    pub(super) visible: HashMap<Key, Shown>,
    pub(super) retired: Vec<Texture>,
    epoch: Option<(u64, u64)>,
    tombstones: HashMap<Key, (u64, Instant)>,
}

impl DisplayFrames {
    pub(super) fn receive(&mut self, frame: Frame, now: Instant) {
        // A new server process can reuse incarnation counters. Transport
        // packets are ordered within a connection; never compare epochs.
        if self.epoch != Some(frame.epoch) {
            self.retain_dimension(None);
            self.epoch = Some(frame.epoch);
        }
        let key = (
            frame.dimension.clone(),
            frame.pos.0,
            frame.pos.1,
            frame.pos.2,
        );
        // The same coordinates can now denote a completely different GPU.
        if self
            .visible
            .get(&key)
            .is_some_and(|shown| shown.frame.instance > frame.instance)
            || self
                .tombstones
                .get(&key)
                .is_some_and(|(instance, _)| *instance >= frame.instance)
        {
            return;
        }
        if frame.size == 0 {
            self.remove(&key);
            self.tombstones.insert(key, (frame.instance, now));
            return;
        }
        self.tombstones.remove(&key);
        if let Some(shown) = self.visible.get_mut(&key)
            && shown.frame.instance == frame.instance
        {
            if shown.frame.version > frame.version {
                return;
            }
            if shown.frame.version == frame.version
                && shown.frame.size == frame.size
                && shown.frame.facing == frame.facing
            {
                shown.heard = now;
                return;
            }
        }
        let spins = frame
            .ops
            .iter()
            .any(|op| matches!(op, gpu::Op::Draw(d) if d.spin != [0; 3]));
        let texture = self.visible.remove(&key).and_then(|shown| shown.texture);
        self.visible.insert(
            key,
            Shown {
                frame,
                heard: now,
                heard_at_creation: now,
                spins,
                texture,
                aspect: 1.0,
                drawn: None,
            },
        );
    }

    fn remove(&mut self, key: &Key) {
        if let Some(texture) = self.visible.remove(key).and_then(|shown| shown.texture) {
            self.retired.push(texture);
        }
    }

    /// World rendering must never use another dimension's coordinates. The
    /// next periodic refresh will restore pictures when the player returns.
    pub(super) fn retain_dimension(&mut self, dimension: Option<&str>) {
        if dimension.is_none() {
            self.epoch = None;
        }
        self.tombstones
            .retain(|key, _| dimension == Some(key.0.as_str()));
        self.visible.retain(|key, shown| {
            let keep = dimension == Some(key.0.as_str());
            if !keep && let Some(texture) = shown.texture.take() {
                self.retired.push(texture);
            }
            keep
        });
    }

    pub(super) fn has_cached_frames(&self) -> bool {
        !self.visible.is_empty() || !self.tombstones.is_empty()
    }

    pub(super) fn expire(&mut self, now: Instant) {
        self.tombstones
            .retain(|_, (_, heard)| now.saturating_duration_since(*heard) < FORGET_AFTER);
        self.visible.retain(|_, shown| {
            let keep = now.saturating_duration_since(shown.heard) < FORGET_AFTER;
            if !keep && let Some(texture) = shown.texture.take() {
                self.retired.push(texture);
            }
            keep
        });
    }
}

#[cfg(test)]
mod tests;
