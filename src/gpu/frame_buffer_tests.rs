use super::*;

fn eager_raster(ops: &[Op], ticks: f32) -> Raster {
    let (w, h) = ops
        .iter()
        .find_map(|op| match op {
            Op::Clear { width, height, .. } => Some((*width, *height)),
            _ => None,
        })
        .unwrap_or((DEFAULT_SIZE, DEFAULT_SIZE));
    let (w, h) = (w.clamp(1, MAX_SIZE), h.clamp(1, MAX_SIZE));
    // Historical allocation and clear order, before any operation.
    let count = usize::from(w) * usize::from(h);
    let mut raster = Raster {
        w: i32::from(w),
        h: i32::from(h),
        px: vec![rgba(0, 1.0); count],
        depth: vec![f32::MIN; count],
    };
    for op in ops {
        match op {
            Op::Clear { color, .. } => {
                raster.px.fill(rgba(*color, 1.0));
                raster.depth.fill(f32::MIN);
            }
            Op::Pixel { x, y, color } => raster.put(*x as i32, *y as i32, rgba(*color, 1.0)),
            Op::Line { from, to, color } => raster.line(
                (from.0 as i32, from.1 as i32),
                (to.0 as i32, to.1 as i32),
                rgba(*color, 1.0),
            ),
            Op::Draw(draw) => raster.mesh(draw, ticks),
        }
    }
    raster
}

fn assert_frame(ops: &[Op], ticks: f32, materialized: bool) {
    let before = eager_raster(ops, ticks);
    let after = rasterize(ops, ticks);
    assert_eq!((after.w, after.h), (before.w, before.h));
    assert_eq!(after.px, before.px);
    assert_eq!(!after.depth.is_empty(), materialized);
    if materialized {
        assert_eq!(after.depth.len(), before.depth.len());
        assert!(
            after
                .depth
                .iter()
                .zip(&before.depth)
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
    } else {
        assert_eq!(after.depth.capacity(), 0);
        assert!(before.depth.iter().all(|&depth| depth == f32::MIN));
    }
}

fn clear(width: u16, height: u16, color: u8) -> Op {
    Op::Clear {
        color,
        width,
        height,
    }
}

fn sample_draw(mode: u16) -> Draw {
    // At turn zero projection inverts y. These three vertices face the eye.
    Draw {
        mode,
        color: 0xD5,
        turn: [0; 3],
        spin: [0; 3],
        scale: 16,
        vertices: vec![[-5, -5, 1], [5, -5, 1], [0, 5, 1]],
        indices: vec![0, 1, 2],
    }
}

#[test]
fn depth_belongs_only_to_accepted_faces_and_clears_preserve_order() {
    assert_frame(&[], 0.0, false);
    for (w, h) in [(0, 0), (1, 1), (64, 32), (1024, 1024), (u16::MAX, 16)] {
        let pixel = Op::Pixel {
            x: 8,
            y: 7,
            color: 0xCA,
        };
        let line = Op::Line {
            from: (0, 0),
            to: (15, 23),
            color: 0x30,
        };
        let first = clear(w, h, 0xDE);
        let later = clear(1, 1, 0xA7);
        let wire = Op::Draw(sample_draw(mode::WIRE));
        let lines = Op::Draw(sample_draw(mode::LINES));
        let mut back = sample_draw(mode::FACES);
        back.indices = vec![0, 2, 1, 65535, 0, 1, 2];
        assert_frame(
            &[
                first.clone(),
                pixel.clone(),
                line.clone(),
                wire,
                lines,
                Op::Draw(back),
            ],
            0.0,
            false,
        );
        assert_frame(
            &[
                pixel.clone(),
                first.clone(),
                line.clone(),
                later.clone(),
                pixel.clone(),
            ],
            0.0,
            false,
        );
        let front = Op::Draw(sample_draw(mode::FACES));
        let mut far = sample_draw(mode::FACES);
        far.color = 0x24;
        far.vertices.iter_mut().for_each(|p| p[2] = -20);
        for ticks in [0.0, 1.5, 30.0] {
            assert_frame(
                &[
                    first.clone(),
                    front.clone(),
                    pixel.clone(),
                    line.clone(),
                    later.clone(),
                    Op::Draw(far.clone()),
                    front.clone(),
                ],
                ticks,
                true,
            );
            assert_frame(&[first.clone(), front.clone(), later.clone()], ticks, true);
        }
    }
    let mut raster = Raster::new(32, 16, 0x12);
    assert_eq!(raster.depth.capacity(), 0);
    raster.mesh(&sample_draw(mode::FACES), 0.0);
    let address = raster.depth.as_ptr();
    assert_eq!(raster.depth.len(), raster.px.len());
    raster.clear(0x24);
    assert_eq!(raster.depth.as_ptr(), address);
    assert!(raster.depth.iter().all(|&depth| depth == f32::MIN));
    raster.mesh(&sample_draw(mode::FACES), 0.0);
    assert_eq!(raster.depth.as_ptr(), address);
}

#[test]
fn generated_facing_matches_the_original_binary32_comparison() {
    let mut state = 0x49E779B1u32;
    for trial in 0..65_536 {
        let points: [[f32; 3]; 3] = std::array::from_fn(|_| {
            std::array::from_fn(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                if trial % 2 == 0 {
                    f32::from_bits(state)
                } else {
                    (state as i32 % 8192) as f32 * 0.25
                }
            })
        });
        let [a, b, c] = points;
        let old = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        // Keep the old comparison, including the unordered NaN result.
        assert_eq!(
            triangle_model(points).ys_FacesViewer(),
            old.is_nan() || old < 0.0
        );
    }
}

#[test]
#[ignore = "local complete frame allocation and render timing"]
fn compare_frame_buffer_cost() {
    use std::{hint::black_box, time::Instant};

    for size in [16u16, 128, 256, 1024] {
        let base = [
            clear(size, size, 0xDE),
            Op::Pixel {
                x: 2,
                y: 4,
                color: 0xAD,
            },
            Op::Line {
                from: (0, 0),
                to: (15, 8),
                color: 0xAB,
            },
        ];
        for mode in [mode::LINES, mode::FACES] {
            let mut ops = base.to_vec();
            ops.push(Op::Draw(sample_draw(mode)));
            assert_frame(&ops, 0.0, mode == super::mode::FACES);
            let repeats = (1_048_576 / usize::from(size).pow(2)).max(32);
            let mut timing = [Vec::new(), Vec::new()];
            for trial in 0..9 {
                for candidate in [trial % 2, 1 - trial % 2] {
                    let start = Instant::now();
                    for _ in 0..repeats {
                        let ops = black_box(&ops);
                        let pixels = if candidate == 0 {
                            eager_raster(ops, 0.0).into_pixels()
                        } else {
                            render(ops, 0.0).2
                        };
                        black_box(&pixels);
                    }
                    timing[candidate].push(start.elapsed().as_nanos() as f64 / repeats as f64);
                }
            }
            for values in &mut timing {
                values.sort_by(f64::total_cmp);
            }
            eprintln!(
                "{size} {mode}: {:.3} -> {:.3} ns/frame",
                timing[0][4], timing[1][4]
            );
        }
    }
}
