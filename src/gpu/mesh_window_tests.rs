use super::{cmd, reg, Gpu, Op, BUFFER};
use std::hint::black_box;
use yog_script_native::YsMeshBufferWindow;

#[test]
fn circular_buffer_spans_cover_every_register_address() {
    for first in 0..=u16::MAX {
        for count in [0, 1, 2, 31, 4095, 4096, 4097, u16::MAX] {
            let window = YsMeshBufferWindow::new(i32::from(first), i32::from(count));
            let start = usize::from(first) % BUFFER;
            let count = usize::from(count).min(BUFFER);
            let length = count.min(BUFFER - start);
            assert_eq!(window.ys_Start() as usize, start);
            assert_eq!(window.ys_Count() as usize, count);
            assert_eq!(window.ys_FirstLength() as usize, length);
            assert_eq!(window.ys_SecondLength() as usize, count - length);
            if count > 0 {
                assert_eq!(window.ys_get_Item(0) as usize, start);
                assert_eq!(
                    window.ys_get_Item((count - 1) as i32) as usize,
                    (start + count - 1) % BUFFER
                );
            }
        }
    }
}

fn original_indices(gpu: &Gpu) -> Vec<u16> {
    let first = usize::from(gpu.regs[reg::FIRST as usize]);
    let count = usize::from(gpu.regs[reg::COUNT as usize]).min(BUFFER);
    (first..first + count)
        .map(|i| gpu.indices[i % BUFFER])
        .collect()
}

fn populated_gpu() -> Gpu {
    let mut gpu = Gpu::default();
    for (index, vertex) in gpu.vertices.iter_mut().enumerate() {
        *vertex = [index as i16, -(index as i16), index as i16 / 3];
    }
    for (index, value) in gpu.indices.iter_mut().enumerate() {
        *value = ((index * 997 + 37) % BUFFER) as u16;
    }
    gpu
}

#[test]
fn draw_extracts_identical_vertices_and_renumbered_indices_across_wrap() {
    let mut gpu = populated_gpu();
    for first in [0, 1, 31, 2047, 4094, 4095, 4096, 65534, 65535] {
        for count in [0, 1, 2, 3, 4, 8, 9, 32, 127, 4095, 4096, 4097, 65535] {
            gpu.set(reg::FIRST, first);
            gpu.set(reg::COUNT, count);
            let indices = original_indices(&gpu);
            assert_eq!(gpu.draw_indices(), indices);
            let mut used = indices.clone();
            used.sort_unstable();
            used.dedup();
            let vertices: Vec<_> = used.iter().map(|&v| gpu.vertices[v as usize]).collect();
            let compact: Vec<_> = indices
                .iter()
                .map(|i| used.binary_search(i).unwrap() as u16)
                .collect();
            gpu.set(reg::CMD, cmd::CLEAR);
            gpu.set(reg::CMD, cmd::DRAW);
            gpu.set(reg::CMD, cmd::SWAP);
            let Op::Draw(draw) = &gpu.front[1] else {
                panic!("missing draw")
            };
            assert_eq!(draw.vertices, vertices);
            assert_eq!(draw.indices, compact);
        }
    }
}

#[test]
#[ignore = "local release benchmark"]
fn index_window_copy_benchmark() {
    let mut gpu = populated_gpu();
    for first in [0, 4094] {
        for count in [1, 2, 3, 4, 8, 9, 16, 32, 64, 1024, 4096] {
            gpu.set(reg::FIRST, first);
            gpu.set(reg::COUNT, count);
            let mut old = Vec::new();
            let mut new = Vec::new();
            let iterations = 20000;
            for round in 0..9 {
                for before in [round % 2 == 0, round % 2 != 0] {
                    let started = std::time::Instant::now();
                    for _ in 0..iterations {
                        let result = if before {
                            original_indices(black_box(&gpu))
                        } else {
                            black_box(&gpu).draw_indices()
                        };
                        black_box(result);
                    }
                    let ns = started.elapsed().as_nanos() as f64 / f64::from(iterations);
                    if before {
                        old.push(ns);
                    } else {
                        new.push(ns);
                    }
                }
            }
            old.sort_by(f64::total_cmp);
            new.sort_by(f64::total_cmp);
            eprintln!("{first}/{count}: {:.3} -> {:.3} ns/window", old[4], new[4]);
        }
    }
}

#[test]
#[ignore = "local release benchmark"]
fn draw_snapshot_benchmark() {
    let mut gpu = populated_gpu();
    for (count, iterations) in [(4, 20000), (64, 5000), (1024, 500), (4096, 128)] {
        gpu.set(reg::FIRST, 4094);
        gpu.set(reg::COUNT, count);
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..9 {
            for before in [round % 2 == 0, round % 2 != 0] {
                let started = std::time::Instant::now();
                for _ in 0..iterations {
                    let source = black_box(&gpu);
                    let indices = if before {
                        original_indices(source)
                    } else {
                        source.draw_indices()
                    };
                    black_box(source.snapshot_draw(indices));
                }
                let ns = started.elapsed().as_nanos() as f64 / f64::from(iterations);
                if before {
                    old.push(ns);
                } else {
                    new.push(ns);
                }
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("{count}: {:.3} -> {:.3} ns/draw snapshot", old[4], new[4]);
    }
}
