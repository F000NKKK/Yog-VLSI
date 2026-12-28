use super::{BUFFER, Gpu};
use std::hint::black_box;

fn original(gpu: &Gpu, indices: &[u16]) -> (Vec<[i16; 3]>, Vec<u16>) {
    let mut used = indices.to_vec();
    used.sort_unstable();
    used.dedup();
    let vertices = used.iter().map(|&v| gpu.vertices[v as usize]).collect();
    let compact = indices
        .iter()
        .filter_map(|i| used.binary_search(i).ok().map(|k| k as u16))
        .collect();
    (vertices, compact)
}

fn populated_gpu() -> Gpu {
    let mut gpu = Gpu::default();
    for (index, vertex) in gpu.vertices.iter_mut().enumerate() {
        let index = index as i16;
        *vertex = [index, -index, index / 3];
    }
    gpu
}

fn addresses(count: usize, pattern: usize, random: &mut u32) -> Vec<u16> {
    (0..count)
        .map(|index| {
            *random ^= *random << 13;
            *random ^= *random >> 17;
            *random ^= *random << 5;
            match pattern {
                0 => (*random as usize % BUFFER) as u16,
                1 => (*random % 16 + 1000) as u16,
                2 => ((count - index - 1) % BUFFER) as u16,
                _ => ((index * 997 + 37) % BUFFER) as u16,
            }
        })
        .collect()
}

#[test]
fn compact_mesh_preserves_vertices_and_ranks_for_all_draw_distributions() {
    let gpu = populated_gpu();
    let mut random = 0x9E3779B9;
    for count in [
        0, 1, 2, 3, 4, 8, 16, 32, 64, 128, 255, 256, 257, 512, 1024, 4095, 4096,
    ] {
        for pattern in 0..4 {
            for _ in 0..32 {
                let indices = addresses(count, pattern, &mut random);
                let expected = original(&gpu, &indices);
                assert_eq!(gpu.snapshot_mesh(indices), expected, "{count}/{pattern}");
            }
        }
    }
}

#[test]
fn invalid_addresses_cannot_change_existing_vertex_map() {
    use yog_script_native::YsMeshVertexMap;
    let mut map = YsMeshVertexMap::new();
    assert!(map.ys_Rebuild(&[0, 4095, 0, 33]));
    for invalid in [[-1, 0], [0, 4096], [i32::MIN, i32::MAX]] {
        assert!(!map.ys_Rebuild(&invalid));
        assert_eq!(map.ys_Count(), 3);
        assert_eq!(map.ys_get_Item(1), 33);
        assert_eq!(map.ys_Rank(4095), 2);
    }
    assert!(map.ys_Rebuild(&[]));
    assert_eq!(map.ys_Count(), 0);
}

#[test]
#[ignore = "local release benchmark, not a CI assertion"]
fn compact_mesh_snapshot_benchmark() {
    let gpu = populated_gpu();
    let mut random = 0x9E3779B9;
    for count in [4, 16, 32, 64, 128, 256, 512, 1024, 4096] {
        for pattern in 0..4 {
            let inputs: Vec<_> = (0..16)
                .map(|_| addresses(count, pattern, &mut random))
                .collect();
            let iterations = (65536 / count).max(64);
            let measure = |reference| {
                let started = std::time::Instant::now();
                for index in 0..iterations {
                    let source = black_box(&inputs[index % inputs.len()]);
                    if reference {
                        // Both paths start with the actual owned draw index buffer.
                        let owned = source.clone();
                        black_box(original(black_box(&gpu), &owned));
                    } else {
                        black_box(black_box(&gpu).snapshot_mesh(source.clone()));
                    }
                }
                started.elapsed().as_nanos() as f64 / iterations as f64
            };
            let mut reference = Vec::new();
            let mut generated = Vec::new();
            for round in 0..7 {
                for before in [round % 2 == 0, round % 2 != 0] {
                    if before {
                        reference.push(measure(true));
                    } else {
                        generated.push(measure(false));
                    }
                }
            }
            reference.sort_by(f64::total_cmp);
            generated.sort_by(f64::total_cmp);
            eprintln!(
                "{count}/{pattern}: {:.1} -> {:.1} ns/snapshot",
                reference[3], generated[3]
            );
        }
    }
}
