use super::{Raster, rgba};

fn reference_triangle(raster: &mut Raster, p: [[f32; 3]; 3], c: [u8; 4]) {
    let edge = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| {
        (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
    };
    let area = edge(p[0], p[1], p[2][0], p[2][1]);
    if area.abs() < 1e-6 {
        return;
    }
    let lo = |i: usize| {
        p.iter()
            .map(|q| q[i])
            .fold(f32::MAX, f32::min)
            .floor()
            .max(0.0) as i32
    };
    let hi = |i: usize, max: i32| {
        p.iter()
            .map(|q| q[i])
            .fold(f32::MIN, f32::max)
            .ceil()
            .min(max as f32 - 1.0) as i32
    };
    for y in lo(1)..=hi(1, raster.h) {
        for x in lo(0)..=hi(0, raster.w) {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let w = [
                edge(p[1], p[2], fx, fy) / area,
                edge(p[2], p[0], fx, fy) / area,
                edge(p[0], p[1], fx, fy) / area,
            ];
            if w.iter().all(|&w| w >= 0.0) {
                let z = w[0] * p[0][2] + w[1] * p[1][2] + w[2] * p[2][2];
                let i = (y * raster.w + x) as usize;
                if z >= raster.depth[i] {
                    raster.depth[i] = z;
                    raster.px[i] = c;
                }
            }
        }
    }
}

fn assert_same(actual: &Raster, expected: &Raster) {
    assert_eq!(actual.px, expected.px);
    assert_eq!(actual.depth.len(), expected.depth.len());
    assert!(
        actual
            .depth
            .iter()
            .zip(&expected.depth)
            .all(|(a, b)| a.to_bits() == b.to_bits())
    );
}

#[test]
fn triangle_matches_clipping_winding_and_depth() {
    let mut actual = Raster::new(13, 9, 0);
    let mut expected = Raster::new(13, 9, 0);
    actual.ensure_depth();
    expected.ensure_depth();
    let pixels = actual.px.as_ptr();
    let depth = actual.depth.as_ptr();
    let mut state = 0xDEADBEEFu32;
    let mut sample = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state % 128) as f32 * 0.25 - 8.0
    };
    for trial in 0..16_384 {
        let points = std::array::from_fn(|_| std::array::from_fn(|_| sample()));
        let color = rgba(trial as u8, 1.0);
        if trial % 16 == 0 {
            actual.px.fill(rgba(0, 1.0));
            expected.px.fill(rgba(0, 1.0));
            actual.depth.fill(f32::MIN);
            expected.depth.fill(f32::MIN);
        }
        actual.triangle(points, color);
        reference_triangle(&mut expected, points, color);
        assert_same(&actual, &expected);
        assert_eq!(actual.px.as_ptr(), pixels);
        assert_eq!(actual.depth.as_ptr(), depth);
    }
}

#[test]
fn triangle_matches_nonfinite_and_degenerate_coordinates() {
    let mut actual = Raster::new(8, 9, 0);
    let mut expected = Raster::new(8, 9, 0);
    actual.ensure_depth();
    expected.ensure_depth();
    let values = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        -0.0,
        0.0,
        f32::from_bits(1),
        -0.000_001,
        0.000_001,
        -1.5,
        1.5,
        9.0,
    ];
    for coordinate in 0..9 {
        for value in values {
            for winding in [false, true] {
                let mut points = [[0.0, 0.0, 1.0], [7.0, 0.0, 2.0], [2.0, 8.0, 3.0]];
                points.as_flattened_mut()[coordinate] = value;
                if winding {
                    points.swap(1, 2);
                }
                actual.px.fill(rgba(0, 1.0));
                expected.px.fill(rgba(0, 1.0));
                actual.depth.fill(f32::MIN);
                expected.depth.fill(f32::MIN);
                actual.triangle(points, [0x12, 0x34, 0x56, 0xff]);
                reference_triangle(&mut expected, points, [0x12, 0x34, 0x56, 0xff]);
                assert_same(&actual, &expected);
            }
        }
    }
}

#[test]
#[ignore = "local raster timing, not a CI assertion"]
fn compare_triangle_kernel_to_original_rust() {
    use std::{hint::black_box, time::Instant};
    let mut state = 0xA5F1FC99u32;
    for size in [16u16, 64, 256, 1024] {
        let mut sample = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % 4096) as f32 * (f32::from(size) / 4096.0)
        };
        let triangles: Vec<[[f32; 3]; 3]> = (0..64)
            .map(|_| std::array::from_fn(|_| std::array::from_fn(|_| sample())))
            .collect();
        let mut current = Raster::new(size, size, 0);
        let mut original = Raster::new(size, size, 0);
        current.ensure_depth();
        original.ensure_depth();
        let repeats = if size >= 256 { 4 } else { 64 };
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..9 {
            let mut measure = |native: bool| {
                let raster = if native { &mut current } else { &mut original };
                let start = Instant::now();
                for _ in 0..repeats {
                    raster.depth.fill(f32::MIN);
                    for &points in black_box(&triangles) {
                        if native {
                            raster.triangle(points, black_box([0x12, 0x34, 0x56, 0xff]));
                        } else {
                            reference_triangle(raster, points, black_box([0x12, 0x34, 0x56, 0xff]));
                        }
                    }
                }
                black_box(&raster.px);
                start.elapsed().as_secs_f64() * 1e6 / f64::from(repeats)
            };
            if round % 2 == 0 {
                old.push(measure(false));
                new.push(measure(true));
            } else {
                new.push(measure(true));
                old.push(measure(false));
            }
        }
        assert_same(&current, &original);
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        println!(
            "{size}x{size}: Rust {:.3} us/64 triangles, YS {:.3} us; ratio {:.3}x",
            old[4],
            new[4],
            old[4] / new[4]
        );
    }
}

#[test]
#[ignore = "local complete mesh frame timing, not a CI assertion"]
fn compare_complete_face_frames() {
    use super::{Draw, Op, mode, render};
    use std::{
        hash::{DefaultHasher, Hash, Hasher},
        hint::black_box,
        time::Instant,
    };
    let mut state = 0xD57BC8E3u32;
    let mut coordinate = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state % 81) as i16 - 40
    };
    let vertices: Vec<[i16; 3]> = (0..144)
        .map(|_| std::array::from_fn(|_| coordinate()))
        .collect();
    let indices: Vec<u16> = (0..144).collect();
    for size in [64u16, 256, 1024] {
        let ops = vec![
            Op::Clear {
                color: 3,
                width: size,
                height: size,
            },
            Op::Draw(Draw {
                mode: mode::FACES,
                color: 0xD8,
                turn: [7, 19, 3],
                spin: [1, 0, 1],
                scale: 16,
                vertices: vertices.clone(),
                indices: indices.clone(),
            }),
            Op::Draw(Draw {
                mode: mode::FACES,
                color: 0x3B,
                turn: [40, 30, 18],
                spin: [0, 1, 1],
                scale: 24,
                vertices: vertices.clone(),
                indices: indices.clone(),
            }),
        ];
        let mut hash = DefaultHasher::new();
        for tick in [0.0, 0.75, 4.0, 10.0, 120.0] {
            render(&ops, tick).hash(&mut hash);
        }
        let mut samples = Vec::new();
        let repeats = if size == 1024 { 12 } else { 64 };
        for _ in 0..9 {
            let start = Instant::now();
            for frame in 0..repeats {
                black_box(render(black_box(&ops), black_box(frame as f32 * 0.25)));
            }
            samples.push(start.elapsed().as_secs_f64() * 1e6 / f64::from(repeats));
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{size}x{size}: {:.3} us/frame, digest {:016x}",
            samples[4],
            hash.finish()
        );
    }
}
