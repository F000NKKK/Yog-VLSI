//! Owns the client display picture cache and retired GPU handles.
use std::{collections::HashMap, time::Instant};
use yog_api::gfx_gl::Texture;
use yog_script_native::YsDisplayPlayback;

use super::{Frame, Key};
use crate::gpu;

#[cfg(test)]
use std::time::Duration;
#[cfg(test)]
const FORGET_AFTER: Duration = Duration::from_secs(3);

pub(super) struct Shown {
    pub(super) frame: Frame,
    pub(super) playback: YsDisplayPlayback,
    pub(super) texture: Option<Texture>,
}

pub(super) struct DisplayFrames {
    pub(super) visible: HashMap<Key, Shown>,
    pub(super) retired: Vec<Texture>,
    epoch: Option<(u64, u64)>,
    clock: Instant,
    tombstones: HashMap<Key, (u64, u64)>,
}

impl Default for DisplayFrames {
    fn default() -> Self {
        Self {
            visible: HashMap::new(),
            retired: Vec::new(),
            epoch: None,
            clock: Instant::now(),
            tombstones: HashMap::new(),
        }
    }
}

impl DisplayFrames {
    pub(super) fn timestamp(&self, now: Instant) -> u64 {
        u64::try_from(now.saturating_duration_since(self.clock).as_nanos()).unwrap_or(u64::MAX)
    }

    pub(super) fn receive(&mut self, frame: Frame, now: Instant) {
        let now = self.timestamp(now);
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
        let stamp = frame.delivery_stamp();
        let previous = self
            .visible
            .get(&key)
            .map(|shown| shown.frame.delivery_stamp());
        let removed = self.tombstones.get(&key).map(|(instance, _)| *instance);
        if !stamp.ys_Accepts(previous, removed) {
            return;
        }
        if stamp.ys_IsRemoval() {
            self.remove(&key);
            self.tombstones.insert(key, (frame.instance, now));
            return;
        }
        self.tombstones.remove(&key);
        if let Some(shown) = self.visible.get_mut(&key) {
            let previous = shown.frame.delivery_stamp();
            if stamp.ys_IsStale(previous) {
                return;
            }
            if stamp.ys_Matches(previous) {
                shown.playback.ys_Heard(now);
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
                playback: YsDisplayPlayback::new(now, frame.age, spins),
                frame,
                texture,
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
        let now = self.timestamp(now);
        self.tombstones
            .retain(|_, (_, heard)| !YsDisplayPlayback::ys_Expired(now, *heard));
        self.visible.retain(|_, shown| {
            let keep = !shown.playback.ys_IsExpired(now);
            if !keep && let Some(texture) = shown.texture.take() {
                self.retired.push(texture);
            }
            keep
        });
    }
}

#[cfg(test)]
mod tests;
