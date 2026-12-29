//! Nested ALUs: a board of chips inside a cell, run as part of the
//! circuit around it.

use super::settled_sample::SettledSample;
use super::{CellMap, FACES, FastMap, FastSet, PortMode, RedstoneVM};
use std::cell::RefCell;
use std::collections::HashMap;
use yog_api::Schema;
use yog_script_native::{
    YsNestedAluRun, YsNestedBusDrive, YsNestedBusDriveRoute, YsNestedChildBatch,
    YsNestedChildOutcome, YsNestedChildPorts, YsNestedChildStepPolicy, YsNestedSlotPropagation,
};

/// A pin of a nested ALU's board: a side as a source (`In`) or a sink
/// (`Out`), by its index in N S E W U D, a chip's port by its slot and
/// label, or a channel (0-based) of the bus on a side — read as a source,
/// driven as a sink.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Schema)]
pub enum NestedPin {
    In(u8),
    Out(u8),
    Chip { slot: u8, label: String },
    Bus { side: u8, channel: u16 },
}

/// A port of a chip in a nested ALU.
#[derive(Debug, Clone)]
pub struct NestedPort {
    pub label: String,
    pub x: u32,
    pub y: u32,
    pub z: u32,
    pub mode: PortMode,
}

/// A chip in a nested ALU: its ports, its circuit, and the steps its tier
/// gives it each server tick. However many steps the circuit around it
/// takes in a tick, it takes no more than its own — a slow chip stays slow
/// inside a fast one, a fast one isn't sped up by it.
#[derive(Clone)]
pub struct NestedChip {
    pub slot: u8,
    pub ports: Vec<NestedPort>,
    pub budget: u32,
    /// Its circuit — run step by step, or from its table once it has one.
    pub sim: crate::compile::ChipSim,
    /// Steps it has left this tick.
    pub(super) left: u32,
    /// Settled with these inputs: nothing to do until they change.
    pub(super) settled_on: SettledSample,
}

impl NestedChip {
    /// `key`: what its circuit is known by (its chip id): a circuit is
    /// analysed once, however many chips run it.
    pub fn new(slot: u8, ports: Vec<NestedPort>, budget: u32, vm: RedstoneVM, key: &str) -> Self {
        let ins = ports
            .iter()
            .filter(|p| p.mode.inputs())
            .map(|p| (p.x, p.y, p.z))
            .collect();
        let outs = ports
            .iter()
            .filter(|p| p.mode.outputs())
            .map(|p| (p.x, p.y, p.z))
            .collect();
        let sim = crate::compile::ChipSim::new(vm, ins, outs, Some(key));
        NestedChip {
            slot,
            ports,
            budget,
            sim,
            left: budget,
            settled_on: SettledSample::default(),
        }
    }

    /// Physical sample/input/advance adapter for the shared child policy.
    fn attempt(
        &mut self,
        srcs: &[Option<usize>],
        levels: &[u8],
        ins: &mut Vec<u8>,
        pending: &mut bool,
    ) -> YsNestedChildOutcome {
        let was_pending = *pending;
        let left = self.left;
        let state = RefCell::new((self, ins, pending));
        YsNestedChildStepPolicy::new().ys_Run(
            was_pending,
            i64::from(left),
            || {
                let (c, ins, pending) = &mut *state.borrow_mut();
                let sample = RefCell::new(&mut **ins);
                YsNestedChildPorts::new().ys_Prepare(
                    srcs.len() as i64,
                    || **pending = false,
                    |count| {
                        let mut sample = sample.borrow_mut();
                        sample.clear();
                        sample.reserve(count as usize);
                    },
                    |index| srcs[index as usize].is_some(),
                    |index| levels[srcs[index as usize].expect("wired child input")],
                    |level| sample.borrow_mut().push(level),
                    || c.settled_on.sample() == Some(&sample.borrow()[..]),
                )
            },
            || {
                let (c, ins, _) = &mut *state.borrow_mut();
                YsNestedChildPorts::new().ys_Apply(
                    ins.len() as i64,
                    |index| ins[index as usize],
                    |index, level| c.sim.set_input_at(index as usize, level),
                )
            },
            |budget| i64::from(state.borrow_mut().0.sim.settle(budget as u32)),
        )
    }
}

/// A circuit's buses (digital cable runs).
#[derive(Default, Clone)]
pub(super) struct Buses {
    /// Each bus cell's run.
    pub(super) run: CellMap<usize>,
    /// Each ALU's faces' runs.
    pub(super) alu_runs: CellMap<[Option<usize>; FACES]>,
    /// Each run's channels' levels.
    pub(super) levels: Vec<Vec<u8>>,
    /// Each run's channels' drivers (ALU, its face) and readers.
    pub(super) drivers: Vec<FastMap<u16, Vec<(u32, u8)>>>,
    pub(super) readers: Vec<FastMap<u16, Vec<u32>>>,
    /// ALUs reading their faces with redstone beside them: run every step.
    /// (Those with only ports and ALUs beside them run when those change.)
    pub(super) always: Vec<u32>,
    /// Lamps and output ports with only ALUs, ports and air beside them:
    /// looked at when those change, not every step.
    pub(super) fed: FastSet<u32>,
    /// The other readers, looked at every step.
    pub(super) every_step: Vec<u32>,
}

/// An ALU inside a circuit: its chips and the wires of its board, run each
/// step of the circuit around it — as the ALU it was in the world.
#[derive(Clone)]
pub struct NestedAlu {
    pub chips: Vec<NestedChip>,
    pub wires: Vec<(NestedPin, NestedPin)>,
    /// What it drives onto the buses on its faces: (face, channel) → level.
    pub(crate) drives: FastMap<(u8, u16), u8>,
    /// The bus channels its board reads, (face, channel).
    pub(super) reads: Vec<(u8, u16)>,
    /// Every pin its board drives.
    pub(super) sinks: Vec<NestedPin>,
    /// Its board reads its faces (`In`): they're looked at every step.
    pub(super) reads_faces: bool,
    /// Its board, numbered: every source a slot of `levels` (the six faces,
    /// the bus channels it reads, its chips' outputs), every sink the slot
    /// it reads from.
    pub(super) board: Board,
    pub(super) levels: Vec<u8>,
    pub(super) scratch: Vec<u8>,
    /// Storage for child indices whose outputs are published together.
    pub(super) stepped_scratch: Vec<usize>,
    /// The chips to look at next run: what they read changed, or they
    /// haven't settled. (`levels` holds every chip's outputs from its first run.)
    pub(super) pending: Vec<bool>,
    pub(super) primed: bool,
    /// The bus channels it reads now (filled by the VM before a run).
    pub(super) read_now: Vec<u8>,
    /// The bus channels whose level it drives changed in its last run.
    pub(super) changed: Vec<(u8, u16)>,
    /// What it last ran on, and what came out: run again on the same, its
    /// chips settled, nothing would change.
    pub(super) last: Option<([u8; FACES], [bool; FACES])>,
    pub(super) last_reads: Vec<u8>,
    pub(super) out: [u8; FACES],
    /// Its chips settled on what they get now.
    pub(super) stable: bool,
}

/// A nested ALU's board as indices into its `levels`.
#[derive(Clone, Default)]
pub(super) struct Board {
    /// Where each chip's outputs go, in its ports' order.
    pub(super) chip_outs: Vec<Vec<usize>>,
    /// Where each chip's inputs come from (`None`: nothing wired).
    pub(super) chip_ins: Vec<Vec<Option<usize>>>,
    pub(super) faces_out: [Option<usize>; FACES],
    /// Each bus channel it drives and where from.
    pub(super) drives: Vec<((u8, u16), Option<usize>)>,
    pub(super) size: usize,
    /// The chips reading each slot.
    pub(super) readers: Vec<Vec<usize>>,
}

impl NestedAlu {
    pub fn new(chips: Vec<NestedChip>, wires: Vec<(NestedPin, NestedPin)>) -> Self {
        let mut reads: Vec<(u8, u16)> = wires
            .iter()
            .filter_map(|(f, _)| match *f {
                NestedPin::Bus {
                    side: face,
                    channel: ch,
                } => Some((face, ch)),
                _ => None,
            })
            .collect();
        reads.sort_unstable();
        reads.dedup();
        let sinks = wires.iter().map(|(_, t)| t.clone()).collect();
        let reads_faces = wires.iter().any(|(f, _)| matches!(f, NestedPin::In(_)));
        let board = Board::new(&chips, &wires, &reads);
        let levels = vec![0; board.size];
        let n_chips = chips.len();
        NestedAlu {
            chips,
            wires,
            drives: FastMap::default(),
            reads,
            sinks,
            reads_faces,
            board,
            pending: vec![true; n_chips],
            primed: false,
            levels,
            scratch: Vec::new(),
            stepped_scratch: Vec::new(),
            read_now: Vec::new(),
            changed: Vec::new(),
            last: None,
            last_reads: Vec::new(),
            out: [0; FACES],
            stable: false,
        }
    }

    /// One run: the faces' power and buses in, the chips settle, the
    /// faces' levels out (and what it drives onto the buses, in `drives`).
    pub(super) fn run(&mut self, inputs: [u8; FACES], buses: [bool; FACES]) -> [u8; FACES] {
        let stable = self.stable;
        let primed = self.primed;
        let host = RefCell::new(self);
        YsNestedAluRun::new().ys_Run(
            stable,
            primed,
            || host.borrow().last == Some((inputs, buses)),
            || {
                let board = host.borrow();
                board.last_reads == board.read_now
            },
            || host.borrow_mut().prime_outputs(),
            || host.borrow_mut().primed = true,
            || host.borrow_mut().sample_inputs(inputs),
            || host.borrow_mut().step_and_publish(),
            || host.borrow_mut().drive_buses(buses),
            || host.borrow().pending.iter().any(|&p| p),
            |settled| host.borrow_mut().commit_run(inputs, buses, settled),
        );
        host.into_inner().out
    }

    /// Initialize output slots without flagging their readers; all child
    /// inputs are already pending before the initial run.
    pub(super) fn prime_outputs(&mut self) {
        let chips = &self.chips;
        let outputs = &self.board.chip_outs;
        let levels = &mut self.levels;
        YsNestedSlotPropagation::new().ys_Prime(
            chips.len() as i64,
            outputs.len() as i64,
            |child| outputs[child as usize].len() as i64,
            |child, output| outputs[child as usize][output as usize] as i64,
            |child, output| chips[child as usize].sim.output_at(output as usize),
            |slot, level| levels[slot as usize] = level,
        );
    }

    pub(super) fn sample_inputs(&mut self, inputs: [u8; FACES]) {
        let channels = self.read_now.len();
        let host = RefCell::new(self);
        YsNestedSlotPropagation::new().ys_Sample(
            FACES as i64,
            channels as i64,
            |face| inputs[face as usize],
            |channel| host.borrow().read_now[channel as usize],
            |slot, level| host.borrow_mut().set_level(slot as usize, level),
        );
    }

    fn step_and_publish(&mut self) {
        let stepped = self.step_chips();
        let host = RefCell::new(self);
        YsNestedSlotPropagation::new().ys_Publish(
            stepped.len() as i64,
            |index| stepped[index as usize] as i64,
            |child| host.borrow().board.chip_outs[child as usize].len() as i64,
            |child, output| {
                host.borrow().chips[child as usize]
                    .sim
                    .output_at(output as usize)
            },
            |child, output| host.borrow().board.chip_outs[child as usize][output as usize] as i64,
            |slot, level| host.borrow_mut().set_level(slot as usize, level),
        );
        host.into_inner().recycle_steps(stepped);
    }

    fn commit_run(&mut self, inputs: [u8; FACES], buses: [bool; FACES], settled: bool) {
        self.stable = settled;
        self.out = std::array::from_fn(|f| level_of(&self.levels, self.board.faces_out[f]));
        self.last = Some((inputs, buses));
        self.last_reads.clone_from(&self.read_now);
    }

    /// A slot's new level: the chips reading it look again.
    pub(super) fn set_level(&mut self, slot: usize, level: u8) {
        let levels = RefCell::new(&mut self.levels);
        let readers = &self.board.readers;
        let pending = &mut self.pending;
        YsNestedSlotPropagation::new().ys_SetLevel(
            slot as i64,
            level,
            |slot| levels.borrow()[slot as usize],
            |slot, level| levels.borrow_mut()[slot as usize] = level,
            |slot| readers[slot as usize].len() as i64,
            |slot, index| readers[slot as usize][index as usize] as i64,
            |child| pending[child as usize] = true,
        );
    }

    /// Step only the chips whose inputs changed or that haven't settled —
    /// reading what the others put out as it was. The chips that stepped.
    pub(super) fn step_chips(&mut self) -> Vec<usize> {
        let Self {
            chips,
            board,
            levels,
            pending,
            scratch: ins,
            stepped_scratch,
            ..
        } = self;
        let mut stepped = std::mem::take(stepped_scratch);
        debug_assert!(stepped.is_empty());
        let children = chips.len();
        // These callbacks borrow physical state only for their own operation;
        // the generated batch controls all traversal and result commits.
        let state = RefCell::new((chips, ins, pending));
        let success = YsNestedChildBatch::new().ys_Run(
            children as i64,
            board.chip_ins.len() as i64,
            |child| {
                let child = child as usize;
                let (chips, ins, pending) = &mut *state.borrow_mut();
                chips[child].attempt(&board.chip_ins[child], levels, ins, &mut pending[child])
            },
            |child, pending| state.borrow_mut().2[child as usize] = pending,
            |child, left| state.borrow_mut().0[child as usize].left = left as u32,
            |child| {
                let (chips, ins, _) = &mut *state.borrow_mut();
                chips[child as usize].settled_on.remember(ins);
            },
            |child| state.borrow_mut().0[child as usize].settled_on.invalidate(),
            |child| stepped.push(child as usize),
        );
        // Native ChipSim::settle is bounded by the budget.
        assert!(success, "native child exceeded its step budget");
        stepped
    }

    /// Reclaim the publication buffer only after the detached run completes.
    pub(super) fn recycle_steps(&mut self, mut stepped: Vec<usize>) {
        stepped.clear();
        self.stepped_scratch = stepped;
    }

    /// Onto a bus only where there is one; what changed, noted.
    pub(super) fn drive_buses(&mut self, buses: [bool; FACES]) {
        let routes = &self.board.drives;
        let levels = &self.levels;
        let drives = RefCell::new(&mut self.drives);
        YsNestedBusDrive::new().ys_Run(
            routes.len() as i64,
            FACES as i32,
            |i| {
                let ((face, channel), _) = routes[i as usize];
                YsNestedBusDriveRoute::new(i32::from(face), i32::from(channel))
            },
            |face| buses[face as usize],
            |i| i32::from(level_of(levels, routes[i as usize].1)),
            |face, channel| {
                drives
                    .borrow()
                    .get(&(face as u8, channel as u16))
                    .map_or(-1, |&level| i32::from(level))
            },
            |face, channel, level| {
                let key = (face as u8, channel as u16);
                let mut drives = drives.borrow_mut();
                if level < 0 {
                    drives.remove(&key);
                } else {
                    drives.insert(key, level as u8);
                }
            },
            |face, channel| self.changed.push((face as u8, channel as u16)),
        );
    }
}

/// A slot's level; 0 for an unwired one.
fn level_of(levels: &[u8], src: Option<usize>) -> u8 {
    src.map_or(0, |i| levels[i])
}

impl Board {
    /// The board of `chips` wired by `wires`, `reads` its bus channels in.
    fn new(chips: &[NestedChip], wires: &[(NestedPin, NestedPin)], reads: &[(u8, u16)]) -> Self {
        // Number the sources: faces, read channels, chip outputs.
        let mut at: HashMap<NestedPin, usize> = HashMap::new();
        for f in 0..FACES as u8 {
            at.insert(NestedPin::In(f), f as usize);
        }
        for (k, &(f, ch)) in reads.iter().enumerate() {
            at.insert(
                NestedPin::Bus {
                    side: f,
                    channel: ch,
                },
                FACES + k,
            );
        }
        let mut board = Board {
            size: FACES + reads.len(),
            ..Default::default()
        };
        for c in chips {
            let outs = c
                .ports
                .iter()
                .filter(|p| p.mode.outputs())
                .map(|p| {
                    at.insert(
                        NestedPin::Chip {
                            slot: c.slot,
                            label: p.label.clone(),
                        },
                        board.size,
                    );
                    board.size += 1;
                    board.size - 1
                })
                .collect();
            board.chip_outs.push(outs);
        }
        let from: HashMap<&NestedPin, usize> = wires
            .iter()
            .filter_map(|(f, t)| Some((t, *at.get(f)?)))
            .collect();
        board.wire(chips, wires, &from);
        board
    }

    /// Where each chip input, face out and bus channel driven reads from.
    fn wire(
        &mut self,
        chips: &[NestedChip],
        wires: &[(NestedPin, NestedPin)],
        from: &HashMap<&NestedPin, usize>,
    ) {
        for c in chips {
            self.chip_ins.push(
                c.ports
                    .iter()
                    .filter(|p| p.mode.inputs())
                    .map(|p| {
                        from.get(&NestedPin::Chip {
                            slot: c.slot,
                            label: p.label.clone(),
                        })
                        .copied()
                    })
                    .collect(),
            );
        }
        self.faces_out = std::array::from_fn(|f| from.get(&NestedPin::Out(f as u8)).copied());
        self.readers = vec![Vec::new(); self.size];
        for (ci, srcs) in self.chip_ins.iter().enumerate() {
            for &src in srcs.iter().flatten() {
                if !self.readers[src].contains(&ci) {
                    self.readers[src].push(ci);
                }
            }
        }
        self.drives = wires
            .iter()
            .filter_map(|(_, t)| match *t {
                NestedPin::Bus {
                    side: f,
                    channel: ch,
                } => Some(((f, ch), from.get(t).copied())),
                _ => None,
            })
            .collect();
    }
}
