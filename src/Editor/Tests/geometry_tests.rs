use super::{EDITOR_Y, faces, interior, positions, room};
use std::collections::BTreeSet;
use yog_api::BlockPos;

fn reference_interior(x: i32, z: i32, size: i32) -> (BlockPos, BlockPos) {
    (
        BlockPos { x, y: EDITOR_Y, z },
        BlockPos {
            x: x + size - 1,
            y: EDITOR_Y + size - 1,
            z: z + size - 1,
        },
    )
}

fn reference_shell(lo: BlockPos, hi: BlockPos, margin: i32) -> [(BlockPos, BlockPos); 6] {
    let (x0, y0, z0, x1, y1, z1) = (
        lo.x - margin,
        lo.y - margin,
        lo.z - margin,
        hi.x + margin,
        hi.y + margin,
        hi.z + margin,
    );
    let at = |x, y, z| BlockPos { x, y, z };
    [
        (at(x0, y0, z0), at(x1, y0, z1)),
        (at(x0, y1, z0), at(x1, y1, z1)),
        (at(x0, y0, z0), at(x0, y1, z1)),
        (at(x1, y0, z0), at(x1, y1, z1)),
        (at(x0, y0, z0), at(x1, y1, z0)),
        (at(x0, y0, z1), at(x1, y1, z1)),
    ]
}

#[test]
fn editor_regions_keep_exact_order_and_inclusive_coordinates() {
    for size in 1..=256 {
        for lane in [-93749, -100, -1, 0, 1, 42, 93749] {
            for z in [-1000, -1, 0, 7, 1000] {
                let x = lane * 320;
                let (lo, hi) = reference_interior(x, z, size);
                let geometry = room(x, z, size);
                assert_eq!(interior(x, z, size), (lo, hi));
                assert_eq!(positions(geometry.ys_Bounds(0)), (lo, hi));
                for margin in [1, 2] {
                    assert_eq!(
                        faces(geometry.ys_Bounds(margin)).map(positions),
                        reference_shell(lo, hi, margin)
                    );
                }
            }
        }
    }
}

#[test]
fn shell_and_skin_cover_only_their_own_boundary_and_never_the_interior() {
    for size in 1..=8 {
        let geometry = room(-13, 17, size);
        let mut shells = Vec::new();
        for margin in [1, 2] {
            let (lo, hi) = positions(geometry.ys_Bounds(margin));
            let mut cells = BTreeSet::new();
            for face in faces(geometry.ys_Bounds(margin)) {
                let (from, to) = positions(face);
                for x in from.x..=to.x {
                    for y in from.y..=to.y {
                        for z in from.z..=to.z {
                            assert!(
                                x == lo.x
                                    || x == hi.x
                                    || y == lo.y
                                    || y == hi.y
                                    || z == lo.z
                                    || z == hi.z
                            );
                            cells.insert((x, y, z));
                        }
                    }
                }
            }
            let width = size + 2 * margin;
            assert_eq!(cells.len(), (width.pow(3) - (width - 2).pow(3)) as usize);
            shells.push(cells);
        }
        assert!(shells[0].is_disjoint(&shells[1]));
    }
}

#[test]
#[ignore = "local release geometry benchmark"]
fn geometry_benchmark() {
    use std::{hint::black_box, time::Instant};
    let samples: Vec<_> = (0..65_536)
        .map(|i| (i * 320 - 10_000_000, (i % 201) - 100, i % 256 + 1))
        .collect();
    let mut baseline = Vec::new();
    let mut generated = Vec::new();
    for round in 0..9 {
        let original = || {
            let start = Instant::now();
            for &(x, z, size) in black_box(&samples) {
                let (lo, hi) = reference_interior(x, z, size);
                black_box((
                    lo,
                    hi,
                    reference_shell(lo, hi, 1),
                    reference_shell(lo, hi, 2),
                ));
            }
            start.elapsed().as_nanos() as f64 / samples.len() as f64
        };
        let authored = || {
            let start = Instant::now();
            for &(x, z, size) in black_box(&samples) {
                let geometry = room(x, z, size);
                black_box((
                    positions(geometry.ys_Bounds(0)),
                    faces(geometry.ys_Bounds(1)).map(positions),
                    faces(geometry.ys_Bounds(2)).map(positions),
                ));
            }
            start.elapsed().as_nanos() as f64 / samples.len() as f64
        };
        if round % 2 == 0 {
            baseline.push(original());
            generated.push(authored());
        } else {
            generated.push(authored());
            baseline.push(original());
        }
    }
    baseline.sort_by(f64::total_cmp);
    generated.sort_by(f64::total_cmp);
    eprintln!(
        "room geometry baseline {:.3} ns, generated {:.3} ns",
        baseline[4], generated[4]
    );
}
