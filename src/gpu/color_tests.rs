use super::{YsRgb332Color, rgba, rgba_bytes};
use std::hint::black_box;

fn original(color: u8, light: f32) -> [u8; 4] {
    let full = |v: u8, max: u8| (f32::from(v) * f32::from(u8::MAX) / f32::from(max) * light) as u8;
    [
        full(color >> 5, 7),
        full((color >> 2) & 7, 7),
        full(color & 3, 3),
        u8::MAX,
    ]
}

#[test]
fn decoded_colors_preserve_every_channel_and_nonfinite_shades() {
    let mut random = 0x9E3779B9u32;
    for color in 0..=u8::MAX {
        let decoded = YsRgb332Color::new(i32::from(color)).ys_Decode();
        for light in [
            0.0,
            -0.0,
            1.0,
            -1.0,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            f32::MAX,
            f32::MIN,
        ]
        .into_iter()
        .chain((0..4096).map(|i| (i as f32 - 1024.0) / 1024.0))
        .chain((0..4096).map(|_| {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            f32::from_bits(random)
        })) {
            assert_eq!(rgba_bytes(decoded.ys_Shade(light)), original(color, light));
        }
        assert_eq!(rgba(color, 1.0), original(color, 1.0));
    }
}

#[test]
#[ignore = "local release benchmark, not a CI assertion"]
fn compare_draw_colors() {
    use std::time::Instant;
    let mut random = 0x9E3779B9u32;
    let shades: Vec<f32> = (0..4096)
        .map(|_| {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            (random % 1024) as f32 / 1024.0
        })
        .collect();
    for count in [1, 16, 256, 4096] {
        let repeat = (1048576 / count).max(64);
        let measure = |before: bool| {
            let start = Instant::now();
            let mut checksum = 0u64;
            for draw in 0..repeat {
                let color = black_box(draw as u8);
                let decoded = YsRgb332Color::new(i32::from(color)).ys_Decode();
                for &light in black_box(&shades[..count]) {
                    let bytes = if before {
                        original(color, light)
                    } else {
                        rgba_bytes(decoded.ys_Shade(light))
                    };
                    checksum = checksum.wrapping_add(u64::from(u32::from_le_bytes(bytes)));
                }
            }
            black_box(checksum);
            start.elapsed().as_nanos() as f64 / (repeat * count) as f64
        };
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..7 {
            for before in [round % 2 == 0, round % 2 != 0] {
                if before {
                    old.push(measure(true));
                } else {
                    new.push(measure(false));
                }
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("{count}: {:.3} -> {:.3} ns/color", old[3], new[3]);
    }
}

#[test]
fn raster_transfers_the_original_pixel_allocation_without_copying() {
    use super::Raster;
    for size in [1, 16, 256, 1024] {
        let mut raster = Raster::new(size, size, 0xD5);
        for (index, pixel) in raster.px.iter_mut().enumerate() {
            *pixel = original(index as u8, 1.0);
        }
        let address = raster.px.as_ptr().cast::<u8>();
        let expected: Vec<_> = raster.px.iter().flatten().copied().collect();
        let pixels = raster.into_pixels();
        assert_eq!(pixels.as_ptr(), address);
        assert_eq!(pixels, expected);
    }
}

#[test]
#[ignore = "local release benchmark, timing only the final pixel export"]
fn compare_raster_export() {
    use super::Raster;
    use std::time::Instant;
    for size in [16u16, 256, 1024] {
        let repeats = (1048576 / (usize::from(size).pow(2))).max(8);
        let measure = |before: bool| {
            let mut duration = std::time::Duration::ZERO;
            for _ in 0..repeats {
                let raster = black_box(Raster::new(size, size, 0xD5));
                let start = Instant::now();
                let pixels: Vec<u8> = if before {
                    let pixels = raster.px.into_iter().flatten().collect();
                    drop(raster.depth);
                    pixels
                } else {
                    raster.into_pixels()
                };
                black_box(&pixels);
                duration += start.elapsed();
                drop(pixels);
            }
            duration.as_nanos() as f64 / repeats as f64
        };
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..7 {
            for before in [round % 2 == 0, round % 2 != 0] {
                if before {
                    old.push(measure(true));
                } else {
                    new.push(measure(false));
                }
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("{size}x{size}: {:.1} -> {:.1} ns/export", old[3], new[3]);
    }
}
