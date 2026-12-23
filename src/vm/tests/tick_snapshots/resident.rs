//! Native oracle for successive resident settle requests. Only changed input
//! ports cross the request boundary; snapshots are assertions, not input.
use super::*;

mod bench;

const BUDGETS: [u32; 6] = [0, 1, 2, 4, 8, 32];

fn select_ports(vm: &RedstoneVM, mode: impl Fn(BlockType) -> bool) -> Vec<u32> {
    vm.active
        .iter()
        .copied()
        .filter(|&i| mode(vm.get(i).block))
        .collect()
}

fn input_ports(vm: &RedstoneVM) -> Vec<u32> {
    select_ports(vm, |block| {
        matches!(
            block,
            BlockType::Port(PortMode::Input | PortMode::Bidirectional)
        )
    })
}

fn output_ports(vm: &RedstoneVM) -> Vec<u32> {
    select_ports(vm, |block| {
        matches!(
            block,
            BlockType::Port(PortMode::Output | PortMode::Bidirectional)
        )
    })
}

fn update_ports(
    vm: &mut RedstoneVM,
    ports: &[u32],
    iteration: usize,
    scenario: usize,
) -> Vec<(u32, u8)> {
    let mut updates = Vec::new();
    for (p, &index) in ports.iter().enumerate() {
        let power = port_power(iteration / 2, p, scenario);
        // Repeated power values are omitted, so quiescent boards send nothing.
        if vm.get(index).port_in != power {
            let (x, y, z) = vm.pos(index);
            vm.set_port_input(x, y, z, power);
            updates.push((index, power));
        }
    }
    updates
}

fn trace_batches(vm: &mut RedstoneVM, scenario: usize, output: &mut impl Write) -> (usize, usize) {
    let indices = vm.active.clone();
    let inputs = input_ports(vm);
    let outputs = output_ports(vm);
    let iterations = 36;
    assert!(
        !vm.quiet,
        "initialization or topology change marks the native VM dirty"
    );
    count(output, indices.len());
    word(output, vm.size);
    word(output, u32::from(vm.tick != 0));
    count(output, iterations);
    for &index in &indices {
        word(output, index);
    }
    state(vm, &indices, output);

    let mut quiet_batches = 0;
    let mut dirty_zero_batches = 0;
    for iteration in 0..iterations {
        let updates = update_ports(vm, &inputs, iteration, scenario);
        let budget = BUDGETS[iteration % BUDGETS.len()];
        word(output, budget);
        count(output, updates.len());
        for (index, power) in updates {
            word(output, index);
            word(output, u32::from(power));
        }
        let was_quiet = vm.quiet;
        let steps = vm.settle(budget);
        quiet_batches += usize::from(was_quiet && steps == 0 && vm.quiet);
        dirty_zero_batches += usize::from(!was_quiet && budget == 0 && steps == 0 && !vm.quiet);
        let result_len = 2 + outputs.len() * 2;
        count(output, result_len);
        word(output, steps);
        word(output, u32::from(vm.quiet));
        for &index in &outputs {
            word(output, index);
            word(output, u32::from(vm.get(index).power));
        }
        state(vm, &indices, output);
    }
    (quiet_batches, dirty_zero_batches)
}

/// Fresh native snapshots are used only at explicit topology transitions.
#[test]
#[ignore = "local JVM resident settle oracle"]
fn export_native_resident_batches() {
    let path = std::env::var_os("VLSI_RESIDENT_FIXTURES").expect("fixture output path");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("new resident fixture");
    let mut output = BufWriter::new(file);
    output.write_all(b"VRES\x01\0\0\0").unwrap();
    let mut quiet = 0;
    let mut dirty_zero = 0;
    let mut boards = [
        directed(),
        benchmark_board(16),
        benchmark_board(64),
        RedstoneVM::new(4),
    ];
    for (scenario, vm) in boards.iter_mut().enumerate() {
        let (q, z) = trace_batches(vm, scenario, &mut output);
        quiet += q;
        dirty_zero += z;
    }
    // A real running board changes geometry; the next initialization carries
    // the previous clock fact and current dynamic state, never the old graph.
    let edited = &mut boards[0];
    edited.set_block(3, 0, 0, BlockType::Solid);
    let (q, z) = trace_batches(edited, 4, &mut output);
    quiet += q;
    dirty_zero += z;
    assert!(quiet > 0, "fixture must exercise zero-step quiet requests");
    assert!(
        dirty_zero > 0,
        "fixture must exercise zero-budget dirty requests"
    );
    output.flush().unwrap();
}
