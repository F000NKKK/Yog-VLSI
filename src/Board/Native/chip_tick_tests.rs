use super::*;
use crate::{chip::Port, compile::ChipSim, vm::BlockType};
use chip_simulation::BoardChipSimulation;
use std::time::{Duration, Instant};
use yog_script_native::YsBoardChipTick;

#[test]
fn chip_tick_phases_are_ordered_and_empty_safe() {
    for count in -2..=128 {
        let mut observed = Vec::new();
        YsBoardChipTick::new().ys_Run(count, |phase, slot| observed.push((phase, slot)));
        let expected: Vec<_> = (0..count)
            .map(|slot| (0, slot))
            .chain((0..count).map(|slot| (1, slot)))
            .collect();
        assert_eq!(observed, expected);
    }
}

fn installed(slot: u8, tier: Tier) -> Installed {
    let ports = [
        ("A", 0, PortMode::Input),
        ("Q", 2, PortMode::Output),
        ("B", 4, PortMode::Bidirectional),
    ]
    .into_iter()
    .map(|(label, x, dir)| Port {
        label: label.into(),
        x,
        y: 0,
        z: 0,
        dir,
    })
    .collect::<Vec<_>>();
    let circuit = CircuitData {
        size: 8,
        blocks: Vec::new(),
        ports: ports.clone(),
        alus: Vec::new(),
    };
    let mut vm = circuit.vm();
    vm.set_block(1, 0, 0, BlockType::RedstoneWire);
    let meta = ChipMeta {
        id: format!("tick-test-{slot}"),
        tier,
        name: "Tick test".into(),
        ports,
    };
    let sim = BoardChipSimulation::Native(ChipSim::new(
        vm,
        vec![(0, 0, 0), (4, 0, 0)],
        vec![(2, 0, 0), (4, 0, 0)],
        None,
    ));
    Installed { meta, circuit, sim }
}

fn fixture(tier: Tier, occupied: u8) -> Board {
    let mut board = Board::new(tier);
    for slot in 0..CHIP_SLOTS {
        if occupied & (1 << slot) != 0 {
            board.chips[slot as usize] = Some(installed(slot, Tier::Wood));
        }
        let source = if slot == 0 {
            Pin::new(Node::In, "N")
        } else {
            Pin::new(Node::Chip(slot - 1), "Q")
        };
        let target = Pin::new(Node::Chip(slot), "A");
        if slot == 2 {
            board.saved.wires.push(Wire {
                from: Pin::new(Node::In, "missing"),
                to: target.clone(),
            });
        }
        board.saved.wires.push(Wire {
            from: source,
            to: target,
        });
        board.saved.wires.push(Wire {
            from: Pin::new(Node::In, "S"),
            to: Pin::new(Node::Chip(slot), "B"),
        });
    }
    board
}

fn snapshot(board: &Board, tick: u8) -> HashMap<Pin, u8> {
    let mut sources = HashMap::from([
        (Pin::new(Node::In, "N"), tick % 16),
        (Pin::new(Node::In, "S"), 15 - tick % 16),
    ]);
    for (slot, chip) in board
        .chips
        .iter()
        .enumerate()
        .take(board.saved.tier.max_chips())
    {
        if let Some(chip) = chip {
            for port in chip.circuit.ports.iter().filter(|p| p.dir.outputs()) {
                sources.insert(
                    Pin::new(Node::Chip(slot as u8), &port.label),
                    chip.sim.output(port.x, port.y, port.z),
                );
            }
        }
    }
    sources
}

// Historical gather/apply/settle algorithm, used only as an independent oracle.
fn reference(board: &mut Board, before: &HashMap<Pin, u8>, deadline: Instant) {
    let max = board.saved.tier.max_chips();
    let mut inputs = Vec::new();
    for (slot, chip) in board.chips.iter().enumerate().take(max) {
        let Some(chip) = chip else { continue };
        for port in chip.circuit.ports.iter().filter(|p| p.dir.inputs()) {
            let pin = Pin::new(Node::Chip(slot as u8), &port.label);
            let level = board
                .saved
                .wires
                .iter()
                .find(|wire| wire.to == pin)
                .and_then(|wire| before.get(&wire.from))
                .copied()
                .unwrap_or(0);
            inputs.push((slot, port.x, port.y, port.z, level));
        }
    }
    for (slot, x, y, z, level) in inputs {
        board.chips[slot]
            .as_mut()
            .unwrap()
            .sim
            .set_input(x, y, z, level);
    }
    for chip in board.chips.iter_mut().take(max).flatten() {
        chip.sim.new_tick();
        chip.sim
            .settle_until(chip.meta.tier.steps_per_tick(), deadline);
    }
}

fn physical_cells(chip: &Installed) -> Vec<(BlockType, u8, u8, u8, u8, u8)> {
    let BoardChipSimulation::Native(sim) = &chip.sim else {
        panic!("native fixture")
    };
    let vm = sim.resident_vm().unwrap();
    (0..5)
        .map(|x| {
            let c = vm.cell(x, 0, 0);
            (c.block, c.power, c.strong, c.weak, c.timer, c.port_in)
        })
        .collect()
}

#[test]
fn actual_board_chip_tick_matches_previous_physical_updates() {
    let mut nonzero = 0;
    let mut compared = 0;
    for tier in Tier::ALL {
        for mask in [0u8, 1, 3, 0x55, 0xaa, 0xff] {
            let mut actual = fixture(tier, mask);
            let mut expected = fixture(tier, mask);
            for tick in 0..32 {
                let before = snapshot(&actual, tick);
                assert_eq!(before, snapshot(&expected, tick));
                let deadline = Instant::now() + Duration::from_secs(30);
                actual.advance_chips(&before, deadline);
                reference(&mut expected, &before, deadline);
                for (a, e) in actual.chips.iter().zip(&expected.chips) {
                    if let (Some(a), Some(e)) = (a, e) {
                        assert_eq!(
                            physical_cells(a),
                            physical_cells(e),
                            "{tier:?} {mask} {tick}"
                        );
                        nonzero += usize::from(a.sim.output(2, 0, 0) > 0);
                        compared += 5;
                    } else {
                        assert!(a.is_none() && e.is_none());
                    }
                }
            }
        }
    }
    assert!(nonzero > 0, "the circuits must actually propagate");
    println!("{compared} physical cells, {nonzero} nonzero output observations");
}
