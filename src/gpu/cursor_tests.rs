//! Register writes run the old wire protocol and the generated model side by side.
use super::{reg, Gpu, BUFFER};
use std::hint::black_box;

fn original_set(gpu: &mut Gpu, address: u8, value: u16) {
    if usize::from(address) < reg::COUNT_OF {
        gpu.regs[usize::from(address)] = value;
    }
    match address {
        reg::CMD => gpu.command(value),
        reg::VPTR => {
            gpu.vptr = value % BUFFER as u16;
            gpu.component = 0;
        }
        reg::VDATA => {
            gpu.vertices[usize::from(gpu.vptr)][usize::from(gpu.component)] = value as i16;
            gpu.component += 1;
            if gpu.component == 3 {
                gpu.component = 0;
                gpu.vptr = (gpu.vptr + 1) % BUFFER as u16;
            }
        }
        reg::IPTR => gpu.iptr = value % BUFFER as u16,
        reg::IDATA => {
            gpu.indices[usize::from(gpu.iptr)] = value % BUFFER as u16;
            gpu.iptr = (gpu.iptr + 1) % BUFFER as u16;
        }
        _ => {}
    }
}

fn original_write(gpu: &mut Gpu, address: u8, value: u8) {
    if address == reg::HIGH {
        gpu.high = Some(value);
        return;
    }
    let decoded = reg::decode(address, value, gpu.high.take());
    original_set(gpu, address, decoded);
}

fn assert_state(actual: &Gpu, expected: &Gpu) {
    assert_eq!(actual.regs, expected.regs);
    assert_eq!(actual.high, expected.high);
    assert_eq!(actual.vptr, expected.vptr);
    assert_eq!(actual.component, expected.component);
    assert_eq!(actual.iptr, expected.iptr);
}

#[test]
fn sequential_writes_wrap_all_vertex_coordinates_and_indices() {
    let mut actual = Gpu::default();
    let mut expected = actual.clone();
    for (address, value) in [(reg::VPTR, u16::MAX), (reg::IPTR, u16::MAX)] {
        original_set(&mut expected, address, value);
        actual.set(address, value);
    }
    for i in 0..BUFFER * 3 + 3 {
        let value = (i as u16).wrapping_mul(997);
        for address in [reg::VDATA, reg::IDATA] {
            original_set(&mut expected, address, value);
            actual.set(address, value);
            assert_state(&actual, &expected);
        }
    }
    assert_eq!(actual.vertices, expected.vertices);
    assert_eq!(actual.indices, expected.indices);
}

fn trace() -> Vec<(u8, u16)> {
    let addresses = [reg::VPTR, reg::VDATA, reg::IPTR, reg::IDATA, reg::X, 254];
    let mut state = 0x9E3779B9_u32;
    (0..65536)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (
                addresses[(state >> 16) as usize % addresses.len()],
                state as u16,
            )
        })
        .collect()
}

#[test]
fn mixed_bus_writes_preserve_cursor_state_latch_and_mesh_buffers() {
    let mut actual = Gpu::default();
    let mut expected = actual.clone();
    for (index, (address, value)) in trace().into_iter().enumerate() {
        if index % 3 == 0 {
            let high = (value >> 8) as u8;
            original_write(&mut expected, reg::HIGH, high);
            actual.write_register(reg::HIGH, high);
        }
        if index % 7 == 0 {
            original_set(&mut expected, address, value);
            actual.set(address, value);
        } else {
            let low = value as u8;
            original_write(&mut expected, address, low);
            actual.write_register(address, low);
        }
        assert_state(&actual, &expected);
        if index % 256 == 0 {
            assert_eq!(actual.vertices, expected.vertices);
            assert_eq!(actual.indices, expected.indices);
        }
    }
    assert_eq!(actual.vertices, expected.vertices);
    assert_eq!(actual.indices, expected.indices);
}

#[test]
#[ignore = "local release benchmark"]
fn cursor_register_write_benchmark() {
    let writes = trace();
    let mut before = Vec::new();
    let mut after = Vec::new();
    for round in 0..9 {
        for old in [round % 2 == 0, round % 2 != 0] {
            let mut gpu = Gpu::default();
            let start = std::time::Instant::now();
            for &(address, value) in black_box(&writes) {
                if old {
                    original_set(black_box(&mut gpu), address, value);
                } else {
                    black_box(&mut gpu).set(address, value);
                }
            }
            black_box(gpu);
            let sample = start.elapsed().as_nanos() as f64 / writes.len() as f64;
            if old {
                before.push(sample);
            } else {
                after.push(sample);
            }
        }
    }
    before.sort_by(f64::total_cmp);
    after.sort_by(f64::total_cmp);
    eprintln!("{:.3} -> {:.3} ns/register write", before[4], after[4]);
}
