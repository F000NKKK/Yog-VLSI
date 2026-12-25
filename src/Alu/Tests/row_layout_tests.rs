use super::{row_y, YsGraphRowLayout};

fn assert_coordinate(actual: f32, expected: f32) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

#[test]
fn generated_contact_rows_preserve_label_and_pin_geometry() {
    let mut random = 0x7d2c_1039_u32;
    for row in 0..=u16::MAX {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        let y = f32::from_bits(random);
        let top = y + 12.0 + f32::from(row) * 10.0;
        let geometry = YsGraphRowLayout::new(y, f32::from(row)).ys_Resolve();
        assert_coordinate(geometry.ys_LabelY(), top + 1.0);
        assert_coordinate(geometry.ys_PinY(), top + 5.0);
        assert_coordinate(row_y(y, usize::from(row)), top + 5.0);
    }
    for y in [-1000.0, -0.0, 0.0, 2.0, 123.25, 8192.0] {
        for row in [0, 1, 15, 127, 255, 65535] {
            let geometry = YsGraphRowLayout::new(y, row as f32).ys_Resolve();
            assert_coordinate(geometry.ys_LabelY(), y + 12.0 + row as f32 * 10.0 + 1.0);
            assert_coordinate(geometry.ys_PinY(), y + 12.0 + row as f32 * 10.0 + 5.0);
        }
    }
}
