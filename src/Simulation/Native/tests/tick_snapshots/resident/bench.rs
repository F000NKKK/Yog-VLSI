//! Same request sequences as the resident JVM fixture, with native topology
//! construction and restoration outside the measured request processing.
use super::*;
use std::time::{Duration, Instant};

struct Frame {
    budget: u32,
    updates: Vec<(u32, u8)>,
}

fn frames(vm: &RedstoneVM, scenario: usize) -> Vec<Frame> {
    let mut vm = vm.clone();
    let inputs = input_ports(&vm);
    (0..36)
        .map(|iteration| {
            let updates = update_ports(&mut vm, &inputs, iteration, scenario);
            let budget = BUDGETS[iteration % BUDGETS.len()];
            vm.settle(budget);
            Frame { budget, updates }
        })
        .collect()
}

fn replay(vm: &mut RedstoneVM, frames: &[Frame], outputs: &[u32]) {
    for frame in frames {
        for &(index, power) in &frame.updates {
            let (x, y, z) = vm.pos(index);
            vm.set_port_input(x, y, z, power);
        }
        let steps = vm.settle(frame.budget);
        let mut projection = Vec::with_capacity(2 + outputs.len() * 2);
        projection.extend([steps, u32::from(vm.quiet)]);
        for &index in outputs {
            projection.extend([index, u32::from(vm.get(index).power)]);
        }
        std::hint::black_box(projection);
    }
}

fn measure(vm: &RedstoneVM, frames: &[Frame], outputs: &[u32]) -> f64 {
    let wall = Instant::now();
    let mut elapsed = Duration::ZERO;
    let mut count = 0u64;
    while wall.elapsed() < Duration::from_millis(400) {
        let mut resident = vm.clone();
        let start = Instant::now();
        replay(&mut resident, frames, outputs);
        elapsed += start.elapsed();
        std::hint::black_box(resident);
        count += frames.len() as u64;
    }
    elapsed.as_nanos() as f64 / count as f64
}

#[test]
#[ignore = "local resident benchmark, never a CI timing assertion"]
fn benchmark_native_resident_requests() {
    for (scenario, vm) in [directed(), benchmark_board(16), benchmark_board(64)]
        .into_iter()
        .enumerate()
    {
        let frames = frames(&vm, scenario);
        let outputs = output_ports(&vm);
        measure(&vm, &frames, &outputs);
        for round in 0..3 {
            println!(
                "native-resident,{},{},{},{round},{:.3}",
                vm.size,
                vm.active.len(),
                frames.len(),
                measure(&vm, &frames, &outputs)
            );
        }
    }
}
