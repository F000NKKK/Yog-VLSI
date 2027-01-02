use crate::editor::{faces, positions, room};
use yog_api::BlockPos;
use yog_script_native::{YsEditorGridFace, YsEditorRegion, YsEditorSkinGrid};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Material {
    Skin,
    Grid,
}

trait SkinTarget {
    fn fill(&mut self, from: BlockPos, to: BlockPos, material: Material);
    fn lantern(&mut self, at: BlockPos);
}

#[derive(Debug, PartialEq, Eq)]
enum Operation {
    Fill(BlockPos, BlockPos, Material),
    Lantern(BlockPos),
}

#[derive(Default)]
struct Recording(Vec<Operation>);

impl SkinTarget for Recording {
    fn fill(&mut self, from: BlockPos, to: BlockPos, material: Material) {
        self.0.push(Operation::Fill(from, to, material));
    }

    fn lantern(&mut self, at: BlockPos) {
        self.0.push(Operation::Lantern(at));
    }
}

// Replay only the geometry plan for the isolated historical benchmark.
// The production PaintSkin method is independently checked by the SDK probe.
fn replay_plan(target: &mut impl SkinTarget, plan: YsEditorGridFace) {
    let (from, to) = positions(plan.ys_Face());
    target.fill(from, to, Material::Skin);
    let first = plan.ys_First().ys_Count();
    let second = plan.ys_Second().ys_Count();
    for index in 0..first {
        let (from, to) = positions(plan.ys_FirstLine(index));
        target.fill(from, to, Material::Grid);
    }
    for index in 0..second {
        let (from, to) = positions(plan.ys_SecondLine(index));
        target.fill(from, to, Material::Grid);
    }
    for a in 0..first {
        for b in 0..second {
            let (at, _) = positions(plan.ys_Crossing(a, b));
            target.lantern(at);
        }
    }
}

// Independent copy of the historical world-write order, including
// the two full coordinate scans and the modulo tests.
fn reference(target: &mut impl SkinTarget, face: YsEditorRegion, lo: BlockPos) {
    let (from, to) = positions(face);
    target.fill(from, to, Material::Skin);
    let get = |p: BlockPos, axis: usize| [p.x, p.y, p.z][axis];
    let set = |mut p: BlockPos, axis: usize, v: i32| {
        match axis {
            0 => p.x = v,
            1 => p.y = v,
            _ => p.z = v,
        }
        p
    };
    let span: Vec<usize> = (0..3).filter(|&a| get(from, a) != get(to, a)).collect();
    let on_grid = |axis: usize, v: i32| (v - get(lo, axis)).rem_euclid(8) == 0;
    for &a in &span {
        for v in get(from, a)..=get(to, a) {
            if on_grid(a, v) {
                target.fill(set(from, a, v), set(to, a, v), Material::Grid);
            }
        }
    }
    let (a, b) = (span[0], span[1]);
    for u in (get(from, a)..=get(to, a)).filter(|&u| on_grid(a, u)) {
        for v in (get(from, b)..=get(to, b)).filter(|&v| on_grid(b, v)) {
            target.lantern(set(set(from, a, u), b, v));
        }
    }
}

#[test]
fn skin_world_write_order_matches_historical_every_tier_and_axis() {
    let mut writes = 0;
    for size in 1..=256 {
        for (x, z) in [
            (-29_999_680, -17),
            (-13, 7),
            (0, 0),
            (320, -1),
            (29_999_680, 31),
        ] {
            let room = room(x, z, size);
            let interior = room.ys_Bounds(0);
            let grid = YsEditorSkinGrid::new(interior);
            let mut original = Recording::default();
            let mut generated = Recording::default();
            for face in faces(room.ys_Bounds(2)) {
                reference(&mut original, face, positions(interior).0);
                replay_plan(&mut generated, grid.ys_ForFace(face));
            }
            assert_eq!(generated.0, original.0, "room {x},{z}, size {size}");
            writes += generated.0.len();
        }
    }
    assert_eq!(writes, 3_075_840);
}

#[test]
fn partial_face_without_a_grid_coordinate_has_no_lanterns() {
    let interior = YsEditorRegion::new(0, 0, 0, 15, 15, 15);
    let grid = YsEditorSkinGrid::new(interior);
    let mut writes = 0;
    for face in [
        YsEditorRegion::new(1, 0, 1, 3, 0, 3),
        YsEditorRegion::new(0, 0, 1, 0, 9, 3),
        YsEditorRegion::new(-7, -7, 0, -1, -1, 0),
    ] {
        let mut original = Recording::default();
        let mut generated = Recording::default();
        reference(&mut original, face, positions(interior).0);
        replay_plan(&mut generated, grid.ys_ForFace(face));
        assert_eq!(generated.0, original.0);
        assert!(
            generated
                .0
                .iter()
                .all(|op| !matches!(op, Operation::Lantern(_)))
        );
        writes += generated.0.len();
    }
    assert_eq!(writes, 5);
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Counted {
    writes: usize,
    checksum: i64,
}

impl Counted {
    fn record(&mut self, pos: BlockPos) {
        self.checksum = self
            .checksum
            .wrapping_mul(31)
            .wrapping_add(i64::from(pos.x) * 17 + i64::from(pos.y) * 7 + i64::from(pos.z));
    }
}

impl SkinTarget for Counted {
    fn fill(&mut self, from: BlockPos, to: BlockPos, material: Material) {
        self.writes += 1;
        self.record(from);
        self.record(to);
        self.checksum = self
            .checksum
            .wrapping_add(i64::from(material == Material::Grid));
    }

    fn lantern(&mut self, at: BlockPos) {
        self.writes += 1;
        self.record(at);
    }
}

#[test]
#[ignore = "local release skin-planning benchmark"]
fn skin_grid_benchmark() {
    use std::{hint::black_box, time::Instant};

    for size in [16, 64, 256] {
        let samples: Vec<_> = (0..1024)
            .map(|i| room(i * 320 - 16_000, i % 23 - 11, size))
            .collect();
        let measure = |generated: bool| {
            let start = Instant::now();
            let mut target = Counted::default();
            for &room in black_box(&samples) {
                let interior = room.ys_Bounds(0);
                let grid = YsEditorSkinGrid::new(interior);
                for face in faces(room.ys_Bounds(2)) {
                    if generated {
                        replay_plan(&mut target, grid.ys_ForFace(face));
                    } else {
                        reference(&mut target, face, positions(interior).0);
                    }
                }
            }
            let elapsed = start.elapsed().as_nanos() as f64 / samples.len() as f64;
            (elapsed, black_box(target))
        };
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..9 {
            let (a, b) = if round % 2 == 0 {
                (measure(false), measure(true))
            } else {
                let b = measure(true);
                (measure(false), b)
            };
            assert_eq!(a.1, b.1);
            old.push(a.0);
            new.push(b.0);
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("skin {size}: {:.3} -> {:.3} ns/room", old[4], new[4]);
    }
}
