use super::{render, rgba, Op, Raster};

/// The pre-migration Rust algorithm is retained only as a regression oracle.
fn reference_line(
    pixels: &mut [[u8; 4]],
    (width, height): (i32, i32),
    (mut x0, mut y0): (i32, i32),
    (x1, y1): (i32, i32),
    color: [u8; 4],
) {
    // The historical release build used wrapping i32 arithmetic. Spell it
    // out in the oracle so extreme projected coordinates also run in debug.
    let dx = x1.wrapping_sub(x0).wrapping_abs();
    let dy = y1.wrapping_sub(y0).wrapping_abs().wrapping_neg();
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let mut err = dx.wrapping_add(dy);
    let limit = (2 * (width + height)).wrapping_add(dx).wrapping_sub(dy);
    for _ in 0..limit.min(1 << 17) {
        if (0..width).contains(&x0) && (0..height).contains(&y0) {
            pixels[(y0 * width + x0) as usize] = color;
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = err.wrapping_mul(2);
        if e2 >= dy {
            err = err.wrapping_add(dy);
            x0 = x0.wrapping_add(sx);
        }
        if e2 <= dx {
            err = err.wrapping_add(dx);
            y0 = y0.wrapping_add(sy);
        }
    }
}

#[test]
fn segment_matches_every_direction_and_clipping_with_no_pixel_copy() {
    let mut raster = Raster::new(9, 7, 0);
    let initial = rgba(0, 1.0);
    let ink = [0x12, 0x34, 0x56, 0xFF];
    let allocation = raster.px.as_ptr();
    let capacity = raster.px.capacity();
    let mut expected = vec![initial; raster.px.len()];
    for x0 in -3..=11 {
        for y0 in -3..=9 {
            for x1 in -3..=11 {
                for y1 in -3..=9 {
                    raster.px.fill(initial);
                    expected.fill(initial);
                    raster.line((x0, y0), (x1, y1), ink);
                    reference_line(&mut expected, (9, 7), (x0, y0), (x1, y1), ink);
                    assert!(
                        raster.px.iter().copied().eq(expected.iter().copied()),
                        "segment {x0},{y0} -> {x1},{y1}"
                    );
                    assert_eq!(raster.px.as_ptr(), allocation);
                    assert_eq!(raster.px.capacity(), capacity);
                }
            }
        }
    }
}

#[test]
fn far_off_screen_segments_keep_the_existing_walk_budget() {
    let mut raster = Raster::new(8, 8, 0);
    let black = rgba(0, 1.0);
    let color = [255, 0, 128, 255];
    let mut expected = vec![black; raster.px.len()];
    for (from, to) in [
        ((-200_000, 3), (200_000, 3)),
        ((1, -130_000), (1, 200_000)),
        ((300_000, 300_000), (-300_000, -300_000)),
        ((4, 4), (4, 4)),
        ((-1, -1), (-1, -1)),
        ((i32::MIN, 3), (i32::MAX, 3)),
        ((4, i32::MAX), (4, i32::MIN)),
    ] {
        raster.line(from, to, color);
        reference_line(&mut expected, (8, 8), from, to, color);
        assert!(raster.px.iter().copied().eq(expected.iter().copied()));
    }
}

#[test]
fn frame_keeps_all_rgb332_colors_in_rgba_byte_order() {
    let mut ops = vec![Op::Clear {
        color: 0,
        width: 16,
        height: 16,
    }];
    for color in 0..=u8::MAX {
        ops.push(Op::Pixel {
            x: u16::from(color % 16),
            y: u16::from(color / 16),
            color,
        });
    }
    let (width, height, image) = render(&ops, 0.0);
    assert_eq!((width, height), (16, 16));
    let expected: Vec<u8> = (0..=u8::MAX).flat_map(|color| rgba(color, 1.0)).collect();
    assert_eq!(image, expected);
}

#[test]
#[ignore = "local raster timing, not a CI assertion"]
fn compare_line_kernel_to_original_rust() {
    use std::{hint::black_box, time::Instant};

    let mut random = 0x1234ABCDu32;
    let mut next = |size: i32| {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        (random % (size as u32 * 2)) as i32 - size / 2
    };
    let color = rgba(0xB7, 1.0);
    for size in [16i32, 64, 256, 1024] {
        let segments: Vec<_> = (0..256)
            .map(|_| ((next(size), next(size)), (next(size), next(size))))
            .collect();
        let mut raster = Raster::new(size as u16, size as u16, 0);
        let mut reference = vec![rgba(0, 1.0); raster.px.len()];
        let repetitions = 128;
        let mut old_times = Vec::new();
        let mut new_times = Vec::new();
        for sample in 0..5 {
            let mut measure = |new: bool| {
                let start = Instant::now();
                if new {
                    for _ in 0..repetitions {
                        for &(from, to) in black_box(&segments) {
                            black_box(&mut raster).line(from, to, black_box(color));
                        }
                    }
                } else {
                    for _ in 0..repetitions {
                        for &(from, to) in black_box(&segments) {
                            reference_line(
                                black_box(&mut reference),
                                (size, size),
                                from,
                                to,
                                black_box(color),
                            );
                        }
                    }
                }
                start.elapsed().as_secs_f64() * 1e9 / f64::from(repetitions * segments.len() as i32)
            };
            // Alternate ordering to reduce temperature/frequency bias.
            if sample % 2 == 0 {
                old_times.push(measure(false));
                new_times.push(measure(true));
            } else {
                new_times.push(measure(true));
                old_times.push(measure(false));
            }
        }
        assert!(raster.px.iter().copied().eq(reference.iter().copied()));
        old_times.sort_by(f64::total_cmp);
        new_times.sort_by(f64::total_cmp);
        println!(
            "{size}x{size}: Rust {:.3} ns/line, YS {:.3} ns/line; speedup {:.3}x",
            old_times[2],
            new_times[2],
            old_times[2] / new_times[2]
        );
    }
}

#[test]
#[ignore = "local complete line-frame timing, not a CI assertion"]
fn compare_line_frames_including_rgba_serialization() {
    use std::{hint::black_box, time::Instant};

    let mut random = 0x37A5D912u32;
    for size in [64u16, 256, 1024] {
        let mut next = || {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            (random % (u32::from(size) * 2)) as u16
        };
        let mut ops = vec![Op::Clear {
            color: 3,
            width: size,
            height: size,
        }];
        for i in 0..256 {
            ops.push(Op::Line {
                from: (next(), next()),
                to: (next(), next()),
                color: i as u8,
            });
        }
        let old_frame = |ops: &[Op]| {
            let count = usize::from(size) * usize::from(size);
            let mut px = vec![rgba(0, 1.0); count];
            let mut depth = vec![f32::MIN; count];
            for operation in ops {
                match operation {
                    Op::Clear { color, .. } => {
                        px.fill(rgba(*color, 1.0));
                        depth.fill(f32::MIN);
                    }
                    Op::Line { from, to, color } => reference_line(
                        &mut px,
                        (i32::from(size), i32::from(size)),
                        (i32::from(from.0), i32::from(from.1)),
                        (i32::from(to.0), i32::from(to.1)),
                        rgba(*color, 1.0),
                    ),
                    _ => unreachable!("line-only benchmark"),
                }
            }
            black_box(depth);
            px.into_iter().flatten().collect::<Vec<u8>>()
        };
        assert_eq!(render(&ops, 0.0).2, old_frame(&ops));
        let repeats = 32;
        let mut old = Vec::new();
        let mut new = Vec::new();
        for sample in 0..5 {
            let measure = |native: bool| {
                let start = Instant::now();
                for _ in 0..repeats {
                    if native {
                        black_box(render(black_box(&ops), 0.0));
                    } else {
                        black_box(old_frame(black_box(&ops)));
                    }
                }
                start.elapsed().as_secs_f64() * 1e6 / f64::from(repeats)
            };
            if sample % 2 == 0 {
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
            "{size}x{size}, 256 lines: Rust {:.3} us/frame, YS {:.3} us/frame, speedup {:.3}x",
            old[2],
            new[2],
            old[2] / new[2]
        );
    }
}
