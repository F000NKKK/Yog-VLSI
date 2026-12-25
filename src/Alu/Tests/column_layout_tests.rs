use super::columns;

fn reference(count: i32, width: f32, panels: f32) -> (f32, f32) {
    let count = count as f32;
    let around = panels + 2.0 * 2.0 + 2.0 * 24.0;
    let pitch = if count > 1.0 {
        ((width - around - 100.0) / (count - 1.0)).clamp(110.0, 140.0)
    } else {
        100.0
    };
    (pitch, width.max(around + 100.0 + (count - 1.0) * pitch))
}

fn same(actual: f32, expected: f32) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

#[test]
fn generated_columns_preserve_world_geometry() {
    let mut random = 0x82e0_1d5b_u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random
    };
    for _ in 0..65_536 {
        let count = (next() % 1024 + 1) as i32;
        let width = f32::from_bits(next());
        let panels = f32::from_bits(next());
        let a = columns(count, width, panels);
        let b = reference(count, width, panels);
        same(a.0, b.0);
        // Equal signed zeros are a valid f32::max result; a real viewport
        // does not use a negative width.
        if a.1 != 0.0 || b.1 != 0.0 {
            same(a.1, b.1);
        }
    }
    for count in [1, 2, 4, 16, 512] {
        for width in [0.0, 100.0, 300.0, 600.0, 1920.0, 8192.0] {
            for panels in [80.0, 120.0, 324.0, 1024.0] {
                let a = columns(count, width, panels);
                let b = reference(count, width, panels);
                same(a.0, b.0);
                same(a.1, b.1);
            }
        }
    }
}
