//! Native wire-only nested ALUs, including immediate bus drives and staged faces.
use super::inventory_snapshots::word;
use super::*;

const SIZE: u32 = 16;

fn face(direction: Facing) -> u8 {
    direction.index() as u8
}

fn bus(direction: Facing, channel: u16) -> NestedPin {
    NestedPin::Bus {
        side: face(direction),
        channel,
    }
}

fn install(vm: &mut RedstoneVM, (x, y, z): (u32, u32, u32), wires: Vec<(NestedPin, NestedPin)>) {
    vm.set_block(x, y, z, BlockType::Alu);
    vm.set_nested(x, y, z, NestedAlu::new(Vec::new(), wires));
}

fn circuit(case: u32) -> RedstoneVM {
    let mut vm = RedstoneVM::new(SIZE);
    use Facing::{East, North, South, West};
    let (a, b) = if case.is_multiple_of(2) {
        (0, u16::MAX)
    } else {
        (3, 4096)
    };
    for x in 3..=6 {
        vm.set_block(x, 2, 3, BlockType::Bus);
    }
    for x in 8..=9 {
        vm.set_block(x, 2, 3, BlockType::Bus);
    }
    vm.set_block(1, 2, 3, BlockType::Port(PortMode::Input));
    vm.set_block(4, 2, 1, BlockType::Port(PortMode::Input));
    vm.set_block(3, 2, 1, BlockType::Port(PortMode::Output));
    vm.set_block(11, 2, 3, BlockType::Port(PortMode::Output));
    vm.set_block(7, 2, 4, BlockType::Port(PortMode::Output));
    install(
        &mut vm,
        (2, 2, 3),
        vec![
            (NestedPin::In(face(West)), bus(East, a)),
            (NestedPin::In(face(West)), bus(East, b)),
        ],
    );
    install(
        &mut vm,
        (4, 2, 2),
        vec![
            (NestedPin::In(face(North)), bus(South, a)),
            // Duplicate sink: the last source wins, even if it is zero.
            (NestedPin::In(face(North)), bus(South, b)),
            (NestedPin::In(face(East)), bus(South, b)),
        ],
    );
    install(
        &mut vm,
        (3, 2, 2),
        vec![
            (bus(South, a), NestedPin::Out(face(North))),
            // Unconnected face whose channel must read zero.
            (bus(West, b), NestedPin::Out(face(West))),
        ],
    );
    install(
        &mut vm,
        (7, 2, 3),
        vec![
            (bus(West, a), bus(East, b)),
            (bus(West, b), NestedPin::Out(face(South))),
        ],
    );
    install(
        &mut vm,
        (10, 2, 3),
        vec![
            (bus(West, a), NestedPin::Out(face(East))),
            (bus(West, b), NestedPin::Out(face(East))),
        ],
    );

    // A separate analog path with cable inputs and ALU face drivers.
    vm.set_block(1, 4, 8, BlockType::Port(PortMode::Input));
    vm.set_block(2, 4, 8, BlockType::RedstonePort { output: false });
    vm.set_block(3, 4, 8, BlockType::Cable);
    vm.set_block(5, 4, 8, BlockType::Cable);
    vm.set_block(6, 4, 8, BlockType::RedstonePort { output: true });
    vm.set_block(7, 4, 8, BlockType::Port(PortMode::Output));
    vm.set_block(6, 4, 9, BlockType::Observer { facing: North });
    install(
        &mut vm,
        (4, 4, 8),
        vec![(NestedPin::In(face(West)), NestedPin::Out(face(East)))],
    );
    // Different topology and feedback: a single run may contact two faces
    // of one driver, and a bus-only ALU may drive its own input channel.
    if case % 4 >= 2 {
        vm.set_block(2, 2, 4, BlockType::Bus);
        vm.set_block(3, 2, 4, BlockType::Bus);
        let index = vm.idx(2, 2, 3);
        let mut routes = vm.nested[&index].wires.clone();
        routes.push((NestedPin::In(face(North)), bus(South, a)));
        vm.set_block(2, 2, 2, BlockType::Port(PortMode::Input));
        install(&mut vm, (2, 2, 3), routes);
    }
    if case % 3 == 2 {
        let index = vm.idx(3, 2, 2);
        let mut routes = vm.nested[&index].wires.clone();
        routes.push((bus(South, a), bus(South, b)));
        install(&mut vm, (3, 2, 2), routes);
    }
    vm.set_block(15, 15, 15, BlockType::Bus); // disconnected run
    vm
}

fn words_pin(out: &mut Vec<u8>, pin: &NestedPin) {
    match *pin {
        NestedPin::In(f) | NestedPin::Out(f) => {
            word(out, 0);
            word(out, u32::from(f));
            word(out, 0);
        }
        NestedPin::Bus { side, channel } => {
            word(out, 1);
            word(out, u32::from(side));
            word(out, u32::from(channel));
        }
        NestedPin::Chip { .. } => panic!("wire-only fixture"),
    }
}

pub(super) fn cell_state(out: &mut Vec<u8>, vm: &RedstoneVM) {
    for &index in &vm.active {
        let c = vm.get(index);
        for value in [
            c.block.code() as u32,
            c.power.into(),
            c.strong.into(),
            c.weak.into(),
            c.timer.into(),
            c.port_in.into(),
            c.watched,
            c.points.into(),
        ] {
            word(out, value);
        }
    }
}

pub(super) fn bus_state(out: &mut Vec<u8>, vm: &RedstoneVM, alus: &[u32], channels: &[u16]) {
    let buses = vm.buses.as_ref().unwrap();
    for &index in alus {
        word(out, u32::from(vm.dirty.contains(&index)));
        for f in Facing::ALL {
            for &channel in channels {
                let level = buses
                    .alu_runs
                    .get(&index)
                    .and_then(|runs| runs[f.index()])
                    .and_then(|run| buses.levels[run].get(channel as usize))
                    .copied()
                    .unwrap_or(0);
                word(out, u32::from(level));
            }
        }
    }
}

fn serialize(out: &mut Vec<u8>, mut vm: RedstoneVM, case: u32) {
    word(out, SIZE);
    word(out, vm.active.len() as u32);
    for &index in &vm.active {
        word(out, index);
    }
    cell_state(out, &vm);
    let mut alus: Vec<_> = vm.nested.keys().copied().collect();
    alus.sort_unstable();
    word(out, alus.len() as u32);
    for &index in &alus {
        word(out, index);
    }
    word(
        out,
        vm.nested.values().map(|alu| alu.wires.len() as u32).sum(),
    );
    for &index in &alus {
        for (source, sink) in &vm.nested[&index].wires {
            word(out, index);
            words_pin(out, source);
            words_pin(out, sink);
        }
    }
    let channels = [0, 3, 4, 4096, u16::MAX];
    word(out, channels.len() as u32);
    for ch in channels {
        word(out, u32::from(ch));
    }
    let inputs: Vec<_> = vm
        .active
        .iter()
        .copied()
        .filter(|&i| matches!(vm.get(i).block, BlockType::Port(PortMode::Input)))
        .collect();
    word(out, 48);
    for tick in 0..48 {
        word(out, inputs.len() as u32);
        for (port, &index) in inputs.iter().enumerate() {
            let (x, y, z) = vm.pos(index);
            let power = match (tick / 3 + port as u32 * 3 + case) % 7 {
                0..=1 => 15,
                2 => 6,
                3 => 1,
                _ => 0,
            };
            vm.set_port_input(x, y, z, power);
            word(out, index);
            word(out, u32::from(power));
        }
        vm.step();
        cell_state(out, &vm);
        bus_state(out, &vm, &alus, &channels);
    }
}

#[test]
#[ignore = "local generated JVM wire-only nested ALU fixture"]
fn export_native_nested_wires() {
    let path = std::env::var_os("VLSI_NESTED_WIRES").expect("output path");
    let mut out = Vec::new();
    word(&mut out, 0x42534c56);
    word(&mut out, 1);
    for case in 0..48 {
        serialize(&mut out, circuit(case), case);
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn nested_wire_bus_max_publishes_before_the_next_alu_but_after_readers() {
    let mut vm = circuit(0);
    vm.set_port_input(1, 2, 3, 15);
    vm.set_port_input(4, 2, 1, 6);
    vm.step();
    assert_eq!(vm.cell(10, 2, 3).power, 15, "later ALU reads updated bus");
    assert_eq!(vm.cell(3, 2, 2).power, 0, "earlier ALU read old bus");
    assert_eq!(vm.get_port_output(11, 2, 3), 0, "reader ran first");
    vm.step();
    assert_eq!(vm.get_port_output(11, 2, 3), 15);
    assert_eq!(vm.cell(3, 2, 2).power, 15);
    vm.set_port_input(1, 2, 3, 0);
    vm.step();
    assert_eq!(vm.cell(10, 2, 3).power, 15, "clean ALU was not scheduled");
    for _ in 0..3 {
        vm.step();
    }
    assert_eq!(vm.cell(10, 2, 3).power, 6, "remaining driver wins");
    vm.set_port_input(4, 2, 1, 0);
    for _ in 0..4 {
        vm.step();
    }
    assert_eq!(vm.cell(10, 2, 3).power, 0, "no source remains");
}
