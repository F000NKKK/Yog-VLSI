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
}

impl DisplayFrames {
    pub(super) fn receive(&mut self, frame: Frame, now: Instant) {
        let key = (
            frame.dimension.clone(),
            frame.pos.0,
            frame.pos.1,
            frame.pos.2,
        );
        if frame.size == 0 {
            self.remove(key);
            return;
        }
        if let Some(shown) = self.visible.get_mut(&key)
            && shown.frame.version == frame.version
            && shown.frame.size == frame.size
            && shown.frame.facing == frame.facing
        {
            shown.heard = now;
            return;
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

    fn remove(&mut self, key: Key) {
        if let Some(texture) = self.visible.remove(&key).and_then(|shown| shown.texture) {
            self.retired.push(texture);
        }
    }

    /// World rendering must never use another dimension's coordinates. The
    /// next periodic refresh will restore pictures when the player returns.
    pub(super) fn retain_dimension(&mut self, dimension: Option<&str>) {
        self.visible.retain(|key, shown| {
            let keep = dimension == Some(key.0.as_str());
            if !keep && let Some(texture) = shown.texture.take() {
                self.retired.push(texture);
            }
            keep
        });
    }

    pub(super) fn expire(&mut self, now: Instant) {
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
