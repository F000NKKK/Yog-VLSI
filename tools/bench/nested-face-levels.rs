use std::hint::black_box;
use std::time::Instant;

mod new;
mod old;

// The adapter's protocol enum and exact index order; actual VM tests cover
// the real Facing enum and Cell::emits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Facing {
    North,
    South,
    East,
    West,
    Up,
    Down,
}
impl Facing {
    const ALL: [Self; 6] = [
        Self::North,
        Self::South,
        Self::East,
        Self::West,
        Self::Up,
        Self::Down,
    ];
    fn index(self) -> usize {
        Self::ALL.iter().position(|&f| f == self).unwrap_or(0)
    }
}

fn main() {
    let mut random = 0x9e37_79b9_u32;
    let frames: Vec<[u8; 6]> = (0..65_536)
        .map(|_| {
            std::array::from_fn(|_| {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                (random >> 24) as u8
            })
        })
        .collect();
    for frame in &frames {
        let before = old::pack_faces(frame);
        assert_eq!(before, new::pack_faces(frame));
        for face in Facing::ALL {
            assert_eq!(old::face_level(before, face), new::face_level(before, face));
        }
    }
    let old = |frame: &[u8; 6]| {
        let packed = old::pack_faces(frame);
        Facing::ALL.into_iter().fold(packed, |sum, face| {
            sum.wrapping_add(u32::from(old::face_level(black_box(packed), face)))
        })
    };
    let new = |frame: &[u8; 6]| {
        let packed = new::pack_faces(frame);
        Facing::ALL.into_iter().fold(packed, |sum, face| {
            sum.wrapping_add(u32::from(new::face_level(black_box(packed), face)))
        })
    };
    let paths = [("old", old as fn(&[u8; 6]) -> u32), ("new", new)];
    let repetitions = 32;
    let mut samples = [Vec::new(), Vec::new()];
    let mut checksum = None;
    for sweep in 0..15 {
        for turn in 0..2 {
            let mode = (sweep + turn) % paths.len();
            let (name, f) = paths[mode];
            let start = Instant::now();
            let mut sum = 0u32;
            for _ in 0..repetitions {
                for frame in &frames {
                    sum = sum.wrapping_add(black_box(f(black_box(frame))));
                }
            }
            let ns = start.elapsed().as_nanos() as f64 / (frames.len() * repetitions) as f64;
            if let Some(expected) = checksum {
                assert_eq!(sum, expected);
            } else {
                checksum = Some(sum);
            }
            if sweep >= 2 {
                samples[mode].push(ns);
            }
            println!("{name} {ns:.3} {sum}");
        }
    }
    for (mode, values) in samples.iter_mut().enumerate() {
        values.sort_by(f64::total_cmp);
        println!("{} median {:.3}", paths[mode].0, values[values.len() / 2]);
    }
}
