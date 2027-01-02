//! Compare real generated world writes with the historical coordinate scan.
use super::drain;
use yog_api::{
    BlockPos,
    event::{block, world},
};
use yog_script_native::{YsEditorRegion, YsEditorRoom, YsEditorSkinGrid};

fn bounds(face: YsEditorRegion) -> (BlockPos, BlockPos) {
    (
        BlockPos::new(face.ys_MinX(), face.ys_MinY(), face.ys_MinZ()),
        BlockPos::new(face.ys_MaxX(), face.ys_MaxY(), face.ys_MaxZ()),
    )
}

fn reference(dimension: &str, face: YsEditorRegion, origin: BlockPos) {
    let (from, to) = bounds(face);
    world::fill_region(dimension, from, to, "minecraft:light_gray_wool");
    let get = |p: BlockPos, axis: usize| [p.x, p.y, p.z][axis];
    let set = |mut p: BlockPos, axis: usize, value: i32| {
        match axis {
            0 => p.x = value,
            1 => p.y = value,
            _ => p.z = value,
        }
        p
    };
    let span: Vec<_> = (0..3)
        .filter(|&axis| get(from, axis) != get(to, axis))
        .collect();
    let on_grid = |axis: usize, value: i32| (value - get(origin, axis)).rem_euclid(8) == 0;
    for &axis in &span {
        for value in get(from, axis)..=get(to, axis) {
            if on_grid(axis, value) {
                world::fill_region(
                    dimension,
                    set(from, axis, value),
                    set(to, axis, value),
                    "minecraft:cyan_wool",
                );
            }
        }
    }
    let (a, b) = (span[0], span[1]);
    for u in (get(from, a)..=get(to, a)).filter(|&u| on_grid(a, u)) {
        for v in (get(from, b)..=get(to, b)).filter(|&v| on_grid(b, v)) {
            block::set_state(
                dimension,
                set(set(from, a, u), b, v),
                "minecraft:sea_lantern",
            );
        }
    }
}

fn compare(
    dimension: &str,
    grid: &YsEditorSkinGrid,
    face: YsEditorRegion,
    origin: BlockPos,
) -> usize {
    assert!(drain().is_empty());
    reference(dimension, face, origin);
    let expected = drain();
    yog_script_native::ys_PaintSkin(dimension, grid.ys_ForFace(face));
    assert_eq!(
        drain(),
        expected,
        "skin face: {:?}, {dimension}",
        bounds(face)
    );
    expected.len()
}

pub(super) fn cases() {
    let mut writes = 0;
    let mut faces = 0;
    for size in [1, 8, 16, 64, 256] {
        for (x, z) in [
            (-29_999_680, -17),
            (-13, 7),
            (0, 0),
            (320, -1),
            (29_999_680, 31),
        ] {
            let room = YsEditorRoom::new(x, 10, z, size);
            let interior = room.ys_Bounds(0);
            let grid = YsEditorSkinGrid::new(interior);
            let shell = room.ys_Bounds(2);
            for axis in [1, 0, 2] {
                for upper in [false, true] {
                    writes += compare(
                        "yog-vlsi:editor",
                        &grid,
                        shell.ys_Face(axis, upper),
                        bounds(interior).0,
                    );
                    faces += 1;
                }
            }
        }
    }
    let interior = YsEditorRegion::new(0, 0, 0, 15, 15, 15);
    let grid = YsEditorSkinGrid::new(interior);
    for dimension in [
        "yog-vlsi:editor",
        "effects:missing",
        "effects:malformed",
        "effects:refused",
    ] {
        for face in [
            YsEditorRegion::new(1, 0, 1, 3, 0, 3),
            YsEditorRegion::new(0, 0, 1, 0, 9, 3),
            YsEditorRegion::new(-7, -7, 0, -1, -1, 0),
            YsEditorRegion::new(-1, 0, -1, 17, 0, 17),
        ] {
            writes += compare(dimension, &grid, face, bounds(interior).0);
            faces += 1;
        }
    }
    assert_eq!(faces, 166);
    println!(
        "PASS editor skin: {faces} faces, {writes} exact world SDK writes (including rejected replies)"
    );
}
