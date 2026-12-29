use super::*;
use crate::board::chip_simulation::BoardChipSimulation;
use crate::{board::CHIP_SLOTS, chip::Port, compile::ChipSim, vm::PortMode};

fn meta(id: &str, name: &str) -> ChipMeta {
    ChipMeta {
        id: id.into(),
        tier: Tier::Wood,
        name: name.into(),
        ports: vec![Port {
            label: "A".into(),
            x: 0,
            y: 0,
            z: 0,
            dir: PortMode::Input,
        }],
    }
}

fn install(meta: ChipMeta) -> Installed {
    let circuit = CircuitData {
        size: 8,
        blocks: Vec::new(),
        ports: meta.ports.clone(),
        alus: Vec::new(),
    };
    let sim =
        BoardChipSimulation::Native(ChipSim::new(circuit.vm(), vec![(0, 0, 0)], vec![], None));
    Installed { meta, circuit, sim }
}

fn level(chip: &Installed) -> u8 {
    let BoardChipSimulation::Native(sim) = &chip.sim else {
        panic!("native fixture")
    };
    sim.resident_vm().unwrap().cell(0, 0, 0).port_in
}

#[test]
fn chip_identity_policy_matches_the_old_match() {
    let policy = YsBoardChipLifecycle::new();
    let ids = [
        "", "alpha", "Alpha", "α", "😀", "a\0b", "é", "e\u{301}", " ",
    ];
    for current in ids {
        for incoming in ids {
            for occupied in [false, true] {
                for present in [false, true] {
                    let expected = match (occupied, present) {
                        (_, true) if occupied && current == incoming => 0,
                        (_, true) => 1,
                        (true, false) => 2,
                        (false, false) => 0,
                    };
                    assert_eq!(
                        policy.ys_Plan(occupied, current, present, incoming),
                        expected
                    );
                }
            }
        }
    }
}

#[test]
fn actual_board_refresh_keeps_identity_and_inactive_slot_state() {
    let mut board = Board::new(Tier::Wood);
    let mut current: Vec<Option<ChipMeta>> = (0..CHIP_SLOTS)
        .map(|slot| Some(meta(&format!("chip-{slot}"), "original")))
        .collect();
    current[0] = Some(meta("", "empty id"));
    let mut reads = Vec::new();
    let mut installs = Vec::new();
    let mut sync = |board: &mut Board, current: &[Option<ChipMeta>]| {
        reads.clear();
        installs.clear();
        board.refresh_chips(
            |slot| {
                reads.push(slot);
                current[usize::from(slot)].clone()
            },
            |m| {
                installs.push(m.id.clone());
                install(m)
            },
        );
        (reads.clone(), installs.clone())
    };
    let (observed, created) = sync(&mut board, &current);
    assert_eq!(observed, (0..CHIP_SLOTS).collect::<Vec<_>>());
    assert_eq!(created.len(), usize::from(CHIP_SLOTS));
    for (slot, entry) in board.chips.iter_mut().enumerate() {
        entry
            .as_mut()
            .unwrap()
            .sim
            .set_input(0, 0, 0, slot as u8 + 1);
    }
    // Same ID retains both the VM and old metadata, even in disabled slots.
    current[0].as_mut().unwrap().name = "renamed".into();
    current[7].as_mut().unwrap().tier = Tier::Netherite;
    let (observed, created) = sync(&mut board, &current);
    assert_eq!(observed.len(), usize::from(CHIP_SLOTS));
    assert!(created.is_empty());
    assert_eq!(board.chips[0].as_ref().unwrap().meta.name, "empty id");
    assert_eq!(board.chips[7].as_ref().unwrap().meta.tier, Tier::Wood);
    for (slot, entry) in board.chips.iter().enumerate() {
        assert_eq!(level(entry.as_ref().unwrap()), slot as u8 + 1);
    }
    current[0] = None;
    current[1] = Some(meta("new-circuit", "replacement"));
    current[7] = Some(meta("", "empty but present"));
    let (_, created) = sync(&mut board, &current);
    assert_eq!(created, ["new-circuit", ""]);
    assert!(board.chips[0].is_none());
    assert_eq!(level(board.chips[1].as_ref().unwrap()), 0);
    assert_eq!(level(board.chips[7].as_ref().unwrap()), 0);
    assert_eq!(level(board.chips[2].as_ref().unwrap()), 3);
    assert!(sync(&mut board, &current).1.is_empty());
}
