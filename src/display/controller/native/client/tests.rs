use super::super::Facing;
use super::*;
use std::cell::RefCell;
use yog_api::gfx_core::textured_quad_bytes;
use yog_api::gfx_gl::WorldSurface;
use yog_api::graphics::Vec3;

/// Before migration: independently compute all six interleaved vertices.
fn reference(pos: BlockPos, facing: Facing, size: f32, height: f32, cam: Vec3) -> Vec<u8> {
    let (x, y, z) = (pos.x as f32, pos.y as f32, pos.z as f32);
    let up = [0.0, height, 0.0];
    let (o, r, u) = match facing {
        Facing::S => ([x, y, z + 1.0 + 0.01], [size, 0.0, 0.0], up),
        Facing::N => ([x + 1.0, y, z - 0.01], [-size, 0.0, 0.0], up),
        Facing::E => ([x + 1.0 + 0.01, y, z + 1.0], [0.0, 0.0, -size], up),
        Facing::W => ([x - 0.01, y, z], [0.0, 0.0, size], up),
    };
    let cam = cam.to_array();
    let mut result = Vec::new();
    for (a, b) in [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
    ] {
        let p = [0, 1, 2].map(|i| o[i] + r[i] * a + u[i] * b - cam[i]);
        for v in [p[0], p[1], p[2], a, 1.0 - b] {
            result.extend_from_slice(&v.to_ne_bytes());
        }
    }
    result
}

struct Capture {
    camera: Vec3,
    vertices: RefCell<Vec<u8>>,
}

impl WorldSurface for Capture {
    fn draw(&self, origin: Vec3, right: Vec3, up: Vec3) {
        self.vertices
            .borrow_mut()
            .extend(textured_quad_bytes(origin, right, up, self.camera));
    }
}

#[test]
fn display_world_surface_matches_original_packed_vertices() {
    for facing in [Facing::N, Facing::S, Facing::E, Facing::W] {
        for (x, y, z) in [
            (0, 0, 0),
            (-1, -64, 1),
            (12, 319, -10),
            (-30_000_000, 20, 30_000_000),
            (i32::MIN, 0, i32::MAX),
        ] {
            let at = BlockPos { x, y, z };
            for size in [1.0, 8.0, 63.0, 1024.0] {
                for aspect in [1.0, 16.0 / 9.0, 9.0 / 16.0, 3.0, 0.125] {
                    let height = size / aspect;
                    for cam in [
                        Vec3::ZERO,
                        Vec3::new(0.125, -0.5, 1.25),
                        Vec3::new(-2e7, 32.0, 2e7),
                    ] {
                        let surface = YsDisplaySurface::ys_OnFace(at, facing.word(), size, height);
                        let target = Capture {
                            camera: cam,
                            vertices: RefCell::new(Vec::new()),
                        };
                        surface.ys_Draw(&target);
                        assert_eq!(
                            target.vertices.into_inner(),
                            reference(at, facing, size, height, cam),
                            "{at:?} {facing:?} {size} {aspect} {cam:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn playback_preserves_redraw_lifetime_age_and_aspect() {
    use yog_script_native::YsDisplayPlayback;
    const MS: u64 = 1_000_000;
    // The old client used Duration comparisons and binary32 age arithmetic.
    // Test the generated state machine, including duplicate packet refreshes,
    // a frozen picture, and an animated picture at the exact redraw boundary.
    let mut cases = 0;
    for created in [0, 1, 1 << 63, u64::MAX - 4_000 * MS] {
        for age in [0, 1, 20, 1 << 24, 1 << 63, u64::MAX] {
            for spins in [false, true] {
                for aspect in [1.0, 16.0 / 9.0, 9.0 / 16.0] {
                    let mut playback = YsDisplayPlayback::new(created, age, spins);
                    let mut heard = created;
                    let mut drawn: Option<u64> = None;
                    let start = BlockPos { x: 1, y: 2, z: 3 };
                    for delta in [
                        0,
                        1,
                        32 * MS,
                        33 * MS - 1,
                        33 * MS,
                        33 * MS + 1,
                        66 * MS,
                        999 * MS,
                        1_000 * MS,
                        1_033 * MS,
                        2_999 * MS,
                        3_000 * MS,
                        3_999 * MS,
                        4_000 * MS,
                    ] {
                        let now = created.saturating_add(delta);
                        if matches!(delta, 1_000_000_000) {
                            playback.ys_Heard(now);
                            heard = now;
                        }
                        let expected = drawn.is_none_or(|last| {
                            spins
                                && Duration::from_nanos(now.saturating_sub(last))
                                    >= Duration::from_millis(33)
                        });
                        assert_eq!(playback.ys_NeedsRedraw(now), expected);
                        assert_eq!(playback.ys_Elapsed(now), now.saturating_sub(created));
                        assert_eq!(
                            playback.ys_IsExpired(now),
                            Duration::from_nanos(now.saturating_sub(heard))
                                >= Duration::from_secs(3)
                        );
                        let mut calls = 0;
                        let mut clocks = 0;
                        playback.ys_Refresh(
                            now,
                            TICKS_PER_SECOND as f32,
                            |ns| {
                                clocks += 1;
                                assert_eq!(ns, now - created);
                                Duration::from_nanos(ns).as_secs_f32()
                            },
                            |ticks| {
                                calls += 1;
                                let reference = age as f32
                                    + Duration::from_nanos(now - created).as_secs_f32()
                                        * TICKS_PER_SECOND as f32;
                                assert_eq!(ticks.to_bits(), reference.to_bits());
                                aspect
                            },
                        );
                        assert_eq!(clocks, usize::from(expected));
                        assert_eq!(calls, usize::from(expected));
                        if expected {
                            drawn = Some(now);
                        }
                        let surface = playback.ys_Surface(start, Facing::E.word(), 8.0);
                        let capture = Capture {
                            camera: Vec3::ZERO,
                            vertices: RefCell::new(Vec::new()),
                        };
                        surface.ys_Draw(&capture);
                        assert_eq!(
                            capture.vertices.into_inner(),
                            reference(start, Facing::E, 8.0, 8.0 / aspect, Vec3::ZERO)
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 2016);
}
