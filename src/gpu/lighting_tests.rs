use super::rgba;
use yog_script_native::{YsFaceLighting, YsViewVertex};

fn reference_shade(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    let light = [-0.4f32, 0.6, 0.7];
    let len = light.iter().map(|v| v * v).sum::<f32>().sqrt();
    let light = light.map(|v| v / len);
    let (u, v) = (
        [0, 1, 2].map(|i| b[i] - a[i]),
        [0, 1, 2].map(|i| c[i] - a[i]),
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = n.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    let lit = n.iter().zip(light).map(|(n, l)| n * l).sum::<f32>() / len;
    0.3 + (1.0 - 0.3) * lit.max(0.0)
}

fn vertex(p: [f32; 3]) -> YsViewVertex {
    YsViewVertex::new(p[0], p[1], p[2])
}

#[test]
fn full_lighting_matches_original_binary32_and_rgb332() {
    let lighting = YsFaceLighting::new();
    let mut random = 0x9E3779B9u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random
    };
    for trial in 0..32768 {
        // Half are ordinary transformed vertices; half use arbitrary float bits.
        let points: [[f32; 3]; 3] = std::array::from_fn(|_| {
            std::array::from_fn(|_| {
                let value = next();
                if trial % 2 == 0 {
                    (value % 4096) as f32 * 0.25 - 512.0
                } else {
                    f32::from_bits(value)
                }
            })
        });
        let [a, b, c] = points;
        let old = reference_shade(a, b, c);
        let shade = lighting.ys_Shade(vertex(a), vertex(b), vertex(c));
        assert_eq!(shade.to_bits(), old.to_bits(), "{points:?}");
        assert_eq!(rgba(trial as u8, shade), rgba(trial as u8, old));
    }
}

#[test]
fn degenerate_and_nonfinite_faces_preserve_ambient() {
    let lighting = YsFaceLighting::new();
    let values = [
        0.0,
        -0.0,
        f32::from_bits(1),
        -f32::from_bits(1),
        1e-7,
        -1e-7,
        1e-6,
        -1e-6,
        f32::MAX,
        f32::MIN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ];
    for coordinate in 0..9 {
        for value in values {
            for opposite in [false, true] {
                let mut points = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
                points.as_flattened_mut()[coordinate] = value;
                if opposite {
                    points.swap(1, 2);
                }
                let [a, b, c] = points;
                let old = reference_shade(a, b, c);
                let shade = lighting.ys_Shade(vertex(a), vertex(b), vertex(c));
                assert_eq!(shade.to_bits(), old.to_bits(), "{points:?}");
                for color in 0..=u8::MAX {
                    assert_eq!(rgba(color, shade), rgba(color, old));
                }
            }
        }
    }
}

#[test]
#[ignore = "local lighting benchmark, not a CI assertion"]
fn compare_face_lighting() {
    use std::{hint::black_box, time::Instant};
    let lighting = YsFaceLighting::new();
    let mut random = 0x742FA59Fu32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        (random % 4096) as f32 * 0.25 - 512.0
    };
    let triangles: Vec<[[f32; 3]; 3]> = (0..65536)
        .map(|_| std::array::from_fn(|_| std::array::from_fn(|_| next())))
        .collect();
    let mut old = Vec::new();
    let mut new = Vec::new();
    for round in 0..9 {
        let measure = |native: bool| {
            let start = Instant::now();
            let mut checksum = 0.0f32;
            for _ in 0..16 {
                for &[a, b, c] in black_box(&triangles) {
                    checksum += if native {
                        lighting.ys_Shade(vertex(a), vertex(b), vertex(c))
                    } else {
                        reference_shade(a, b, c)
                    };
                }
            }
            black_box(checksum);
            start.elapsed().as_secs_f64() * 1e9 / (16 * triangles.len()) as f64
        };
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
        "face shade Rust {:.3} ns, YS {:.3} ns; ratio {:.3}x",
        old[4],
        new[4],
        old[4] / new[4]
    );
}

#[test]
#[ignore = "local complete small-face frame timing, not a CI assertion"]
fn compare_many_tiny_face_frames() {
    use super::{Draw, Op, mode, render};
    use std::{
        hash::{DefaultHasher, Hash, Hasher},
        hint::black_box,
        time::Instant,
    };

    // 3072 vertices and indices are inside the GPU's existing 4096-slot buffers.
    // Small, front-facing triangles make lighting significant relative to fill.
    let mut random = 0x8B47EA21u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        (random % 61) as i16 - 30
    };
    let mut vertices = Vec::new();
    for _ in 0..1024 {
        let (x, y, z) = (next(), next(), next() / 4);
        vertices.extend([[x, y, z], [x + 2, y, z], [x, y + 2, z]]);
    }
    let indices: Vec<u16> = (0..3072).collect();
    for size in [64u16, 256] {
        let ops = vec![
            Op::Clear {
                color: 0,
                width: size,
                height: size,
            },
            Op::Draw(Draw {
                mode: mode::FACES,
                color: 0xC7,
                turn: [0, 0, 0],
                spin: [0, 0, 0],
                scale: 16,
                vertices: vertices.clone(),
                indices: indices.clone(),
            }),
        ];
        let frame = render(&ops, 0.0);
        assert!(
            frame
                .2
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| *pixel != [0, 0, 0, 255])
        );
        let mut digest = DefaultHasher::new();
        frame.hash(&mut digest);
        let mut samples = Vec::new();
        for _ in 0..9 {
            let start = Instant::now();
            for _ in 0..128 {
                black_box(render(black_box(&ops), 0.0));
            }
            samples.push(start.elapsed().as_secs_f64() * 1e6 / 128.0);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{size}x{size}, 1024 faces: {:.3} us/frame, digest {:016x}",
            samples[4],
            digest.finish()
        );
    }
}
