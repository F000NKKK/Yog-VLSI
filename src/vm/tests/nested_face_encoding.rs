use super::super::cell::pack_faces;
use super::*;

fn expected(levels: &[u8; 6]) -> u32 {
    levels.iter().enumerate().fold(0, |packed, (face, &level)| {
        packed | u32::from(level.min(MAX_POWER)) << (4 * face)
    })
}

fn verify(levels: [u8; 6]) {
    let packed = pack_faces(&levels);
    assert_eq!(packed, expected(&levels));
    let cell = Cell {
        watched: packed,
        ..Cell::new(BlockType::Alu)
    };
    for (index, facing) in Facing::ALL.into_iter().enumerate() {
        let expected = levels[index].min(MAX_POWER);
        assert_eq!(cell.emits(facing), (expected, expected));
    }
}

#[test]
fn nested_face_encoding_preserves_all_byte_inputs_and_direction_order() {
    for index in 0..6 {
        for level in 0..=u8::MAX {
            let mut levels = [1, 2, 3, 4, 5, 6];
            levels[index] = level;
            verify(levels);
        }
    }
    let mut random = 0x9e37_79b9_u32;
    for _ in 0..65_536 {
        let levels = std::array::from_fn(|_| {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            (random >> 24) as u8
        });
        verify(levels);
        // Existing persisted words may contain high bits unrelated to face
        // signals; reading any six valid faces must ignore those bits.
        let cell = Cell {
            watched: random,
            ..Cell::new(BlockType::Alu)
        };
        for (index, facing) in Facing::ALL.into_iter().enumerate() {
            let expected = ((random >> (4 * index)) & 15) as u8;
            assert_eq!(cell.emits(facing), (expected, expected));
        }
    }
}
