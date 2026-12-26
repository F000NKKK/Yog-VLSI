use super::*;
use std::hint::black_box;

fn reference_projection(
    d: &Draw,
    turn: [f32; 3],
    width: i32,
    height: i32,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let a = |t: f32| t * std::f32::consts::TAU / 256.0;
    let (sy, cy) = a(turn[0]).sin_cos();
    let (sp, cp) = a(turn[1]).sin_cos();
    let (sr, cr) = a(turn[2]).sin_cos();
    let s = d.scale as f32 / 16.0;
    let view: Vec<[f32; 3]> = d
        .vertices
        .iter()
        .map(|v| {
            let (x, y, z) = (v[0] as f32 * s, v[1] as f32 * s, v[2] as f32 * s);
            let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
            let (y, z) = (y * cp - z * sp, y * sp + z * cp);
            let (x, y) = (x * cr - y * sr, x * sr + y * cr);
            [x, y, z]
        })
        .collect();
    let eye = 600.0 * width.max(height) as f32 / f32::from(DEFAULT_SIZE);
    let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
    let screen = view
        .iter()
        .map(|v| {
            let f = eye / (eye - v[2]).max(1.0);
            [cx + v[0] * f, cy - v[1] * f, v[2]]
        })
        .collect();
    (view, screen)
}

fn random_draw(size: usize) -> Draw {
    let mut state = 0x73456821u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    Draw {
        mode: mode::FACES,
        color: 0xA7,
        turn: [20, 35, 18],
        spin: [3, -9, 7],
        scale: 16,
        vertices: (0..size)
            .map(|_| std::array::from_fn(|_| (next() % 61) as i16 - 30))
            .collect(),
        indices: (0..size as u16).collect(),
    }
}

fn actual_view(p: YsProjectedVertex) -> [f32; 3] {
    let v = p.ys_View();
    [v.ys_X(), v.ys_Y(), v.ys_Z()]
}

fn assert_component(actual: f32, expected: f32) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

#[test]
fn view_and_perspective_match_original_binary32() {
    assert_eq!(std::mem::size_of::<YsProjectedVertex>(), 24);
    let mut draw = random_draw(256);
    let mut state = 0x81726354u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for trial in 0..256 {
        draw.scale = next() as u16;
        draw.vertices = (0..256)
            .map(|_| std::array::from_fn(|_| next() as i16))
            .collect();
        let turns = std::array::from_fn(|_| match trial % 8 {
            0 => 0.0,
            1 => -0.0,
            2 => f32::INFINITY,
            3 => f32::from_bits(next()),
            _ => next() as i32 as f32 / 16384.0,
        });
        let (width, height) = (1 + (next() % 1024) as i32, 1 + (next() % 1024) as i32);
        let (view, screen) = reference_projection(&draw, turns, width, height);
        let actual = project_mesh(&draw, turns, width, height);
        assert_eq!(actual.len(), view.len());
        for (i, p) in actual.into_iter().enumerate() {
            for (a, b) in actual_view(p).into_iter().zip(view[i]) {
                assert_component(a, b);
            }
            for (a, b) in screen_point(p.ys_Screen()).into_iter().zip(screen[i]) {
                assert_component(a, b);
            }
        }
    }
}

fn reference_mesh(raster: &mut Raster, d: &Draw, ticks: f32) {
    let turn = [0, 1, 2].map(|i| d.turn[i] as f32 + d.spin[i] as f32 * ticks);
    let (view, screen) = reference_projection(d, turn, raster.w, raster.h);
    let at = |i: u16| screen.get(i as usize).copied();
    let xy = |p: [f32; 3]| (p[0].round() as i32, p[1].round() as i32);
    let color = rgba(d.color, 1.0);
    match d.mode {
        mode::LINES => {
            for &[i, j] in d.indices.as_chunks::<2>().0 {
                if let (Some(a), Some(b)) = (at(i), at(j)) {
                    raster.line(xy(a), xy(b), color);
                }
            }
        }
        mode::WIRE => {
            for &[i, j, k] in d.indices.as_chunks::<3>().0 {
                if let (Some(a), Some(b), Some(c)) = (at(i), at(j), at(k)) {
                    raster.line(xy(a), xy(b), color);
                    raster.line(xy(b), xy(c), color);
                    raster.line(xy(c), xy(a), color);
                }
            }
        }
        mode::FACES => {
            let lighting = yog_script_native::YsFaceLighting::new();
            for &[i, j, k] in d.indices.as_chunks::<3>().0 {
                let (Some(a), Some(b), Some(c)) = (at(i), at(j), at(k)) else {
                    continue;
                };
                let facing = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if facing >= 0.0 {
                    continue;
                }
                let vertex = |i: u16| {
                    let p = view[i as usize];
                    yog_script_native::YsViewVertex::new(p[0], p[1], p[2])
                };
                let shade = lighting.ys_Shade(vertex(i), vertex(j), vertex(k));
                raster.triangle([a, b, c], rgba(d.color, shade));
            }
        }
        _ => {}
    }
}

#[test]
fn migrated_mesh_matches_frame_and_depth_for_all_modes() {
    let mut draw = random_draw(1024);
    draw.indices.extend([65535, 0, 1, 2, 65535]);
    for mode in [mode::LINES, mode::WIRE, mode::FACES] {
        draw.mode = mode;
        for (w, h) in [(31, 65), (128, 128), (256, 96)] {
            for ticks in [0.0, 1.5, 23.0, 256.0] {
                let mut old = Raster::new(w, h, 0x12);
                old.ensure_depth();
                reference_mesh(&mut old, &draw, ticks);
                let mut new = Raster::new(w, h, 0x12);
                new.mesh(&draw, ticks);
                assert_eq!(new.px, old.px);
                if new.depth.is_empty() {
                    assert!(old.depth.iter().all(|&depth| depth == f32::MIN));
                } else {
                    assert_eq!(new.depth.len(), old.depth.len());
                    for (a, b) in new.depth.into_iter().zip(old.depth) {
                        assert_component(a, b);
                    }
                }
                let ops = [
                    Op::Clear {
                        color: 0x12,
                        width: w,
                        height: h,
                    },
                    Op::Draw(draw.clone()),
                ];
                assert_eq!(
                    render(&ops, ticks).2,
                    old.px.into_iter().flatten().collect::<Vec<_>>()
                );
            }
        }
    }
}

#[test]
#[ignore = "local release mesh projection comparison"]
fn compare_mesh_projection() {
    use std::time::Instant;
    for size in [8, 64, 1024, 4096] {
        let d = random_draw(size);
        let mut old = Vec::new();
        let mut new = Vec::new();
        let measure = |native: bool| {
            let now = Instant::now();
            for i in 0..(65536 / size) {
                let turns = black_box([i as f32, 23.0, 11.0]);
                if native {
                    black_box(project_mesh(black_box(&d), turns, 256, 256));
                } else {
                    black_box(reference_projection(black_box(&d), turns, 256, 256));
                }
            }
            now.elapsed().as_secs_f64() * 1e9 / 65536.
        };
        for round in 0..9 {
            if round % 2 == 0 {
                old.push(measure(false));
                new.push(measure(true));
            } else {
                new.push(measure(true));
                old.push(measure(false));
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        println!(
            "{size} vertices: Rust {:.3} ns/vertex, YS {:.3} ns/vertex, {:.3}x",
            old[4],
            new[4],
            old[4] / new[4]
        );
    }
}

#[test]
#[ignore = "local complete mesh render comparison"]
fn compare_mesh_frames() {
    use std::time::Instant;
    let mut draw = random_draw(1024);
    for mode in [mode::LINES, mode::WIRE, mode::FACES] {
        draw.mode = mode;
        for size in [64u16, 256] {
            let measure = |native: bool| {
                let start = Instant::now();
                for i in 0..32 {
                    let mut raster = Raster::new(size, size, 0x12);
                    let ticks = black_box(i as f32 * 0.125);
                    if native {
                        raster.mesh(black_box(&draw), ticks);
                    } else {
                        reference_mesh(&mut raster, black_box(&draw), ticks);
                    }
                    black_box(raster);
                }
                start.elapsed().as_secs_f64() * 1e6 / 32.0
            };
            let mut old = Vec::new();
            let mut new = Vec::new();
            for round in 0..9 {
                if round % 2 == 0 {
                    old.push(measure(false));
                    new.push(measure(true));
                } else {
                    new.push(measure(true));
                    old.push(measure(false));
                }
            }
            old.sort_by(f64::total_cmp);
            new.sort_by(f64::total_cmp);
            println!(
                "mode {mode}, {size}²: Rust {:.3} us, YS {:.3} us; {:.3}x",
                old[4],
                new[4],
                old[4] / new[4]
            );
        }
    }
}
