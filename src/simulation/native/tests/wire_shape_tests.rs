use super::*;
use yog_script_native::YsWireShape;

/// Historical native dot/one-turn/multi-turn rule, kept as a test oracle.
fn reference(turns: u8) -> u8 {
    let count = turns.count_ones();
    let sides = match count {
        0 => 15,
        1 => {
            if turns & 3 != 0 {
                3
            } else {
                12
            }
        }
        _ => turns,
    };
    sides | 32
}

#[test]
fn generated_wire_shape_matches_every_horizontal_mask() {
    for turns in 0..16u8 {
        assert_eq!(
            YsWireShape::new(i32::from(turns)).ys_Points(),
            i32::from(reference(turns))
        );
    }
    assert_eq!(Facing::ALL.map(Facing::index), [0, 1, 2, 3, 4, 5]);
}

#[test]
fn actual_wire_geometry_preserves_dot_axes_and_slopes() {
    for layout in 0..256u32 {
        for open_above in [false, true] {
            let mut vm = RedstoneVM::new(8);
            let center = vm.idx(3, 2, 3);
            vm.set_block(3, 2, 3, BlockType::RedstoneWire);
            if !open_above {
                vm.set_block(3, 3, 3, BlockType::Solid);
            }
            let mut turns = 0u8;
            for (direction, (x, z)) in
                Facing::HORIZONTAL
                    .into_iter()
                    .zip([(3, 2), (3, 4), (4, 3), (2, 3)])
            {
                let kind = (layout >> (direction.index() * 2)) & 3;
                let connects = match kind {
                    0 => false,
                    1 => {
                        vm.set_block(x, 2, z, BlockType::RedstoneWire);
                        true
                    }
                    2 => {
                        vm.set_block(x, 2, z, BlockType::Solid);
                        vm.set_block(x, 3, z, BlockType::RedstoneWire);
                        open_above
                    }
                    _ => {
                        vm.set_block(x, 1, z, BlockType::RedstoneWire);
                        true
                    }
                };
                if connects {
                    turns |= 1 << direction.index();
                }
            }
            let expected = reference(turns);
            assert_eq!(vm.wire_shape(center), expected, "{layout} {open_above}");
            vm.shape_wire();
            assert_eq!(vm.get(center).points, expected);
        }
    }
}

#[test]
fn actual_wire_connects_only_to_the_correct_component_face() {
    for facing in Facing::HORIZONTAL {
        for direction in Facing::HORIZONTAL {
            let mut vm = RedstoneVM::new(8);
            let center = vm.idx(3, 2, 3);
            vm.set_block(3, 2, 3, BlockType::RedstoneWire);
            let (x, z) = match direction {
                Facing::North => (3, 2),
                Facing::South => (3, 4),
                Facing::East => (4, 3),
                Facing::West => (2, 3),
                _ => unreachable!(),
            };
            vm.set_block(
                x,
                2,
                z,
                BlockType::Repeater {
                    delay_ticks: 2,
                    facing,
                },
            );
            let expected = if facing == direction || facing == direction.opposite() {
                1 << direction.index()
            } else {
                0
            };
            assert_eq!(vm.wire_shape(center), reference(expected));
        }
    }
}
