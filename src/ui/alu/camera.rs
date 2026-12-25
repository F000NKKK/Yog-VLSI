//! Native surface adapter for the authored Yog Script camera model.

use yog_script_native::{YsGraphCamera, YsGraphCameraState, YsGraphPoint};

/// The view of the chips: their place `(x, y)` is drawn at
/// `pan + (x, y) · zoom` (local to the graph).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Camera {
    pub(super) zoom: f32,
    pub(super) pan: (f32, f32),
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            zoom: 1.0,
            pan: (0.0, 0.0),
        }
    }
}

impl Camera {
    pub(super) const MIN: f32 = YsGraphCamera::k_MinimumZoom;
    #[cfg(test)]
    pub(super) const MAX: f32 = YsGraphCamera::k_MaximumZoom;

    fn model(self) -> YsGraphCamera {
        YsGraphCamera::new(self.zoom, self.pan.0, self.pan.1)
    }

    fn from_state(state: YsGraphCameraState) -> Self {
        Self {
            zoom: state.ys_Zoom(),
            pan: (state.ys_PanX(), state.ys_PanY()),
        }
    }

    pub(super) fn to_local(self, at: (f32, f32)) -> (f32, f32) {
        coordinates(self.model().ys_ToLocal(point(at)))
    }

    pub(super) fn to_world(self, at: (f32, f32)) -> (f32, f32) {
        coordinates(self.model().ys_ToWorld(point(at)))
    }

    /// Zoomed by `factor` keeping the point under `at` (local) where it is.
    pub(super) fn zoomed(self, factor: f32, at: (f32, f32)) -> Camera {
        Self::from_state(self.model().ys_Zoomed(factor, point(at)))
    }

    pub(super) fn panned(self, from: (f32, f32), at: (f32, f32)) -> Camera {
        Self::from_state(self.model().ys_Panned(point(from), point(at)))
    }
}

fn point((x, y): (f32, f32)) -> YsGraphPoint {
    YsGraphPoint::new(x, y)
}

fn coordinates(point: YsGraphPoint) -> (f32, f32) {
    (point.ys_X(), point.ys_Y())
}
