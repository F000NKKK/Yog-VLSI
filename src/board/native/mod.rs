//! An ALU's board: the chips in its slots and the wires between their pins.
//!
//! The graph (DESIGN.md §4.6) has three kinds of node:
//!
//! - **In** — the ALU's six sides as *sources*: the level arriving from the
//!   cable on that side.
//! - **Out** — the same six sides as *sinks*: a wire into one drives that
//!   level out into the side's cable. A side is one or the other: wiring
//!   into `Out:N` makes N an output, and `In:N` goes dark.
//! - **Chip** — one per occupied chip slot: its input pins (sinks) and
//!   output pins (sources) as the ports were named in the editor; a
//!   bidirectional pin is both.
//! - **Bus** — one per side a digital cable reaches: its channels (`1`…,
//!   as many as the ALU's tier sees), each both a source (what's on the
//!   bus) and a sink (what this ALU drives onto it). The node shows as many
//!   rows as the player pulled it open to.
//!
//! A wire runs from a source to a sink. A source may feed any number of
//! sinks; a sink takes one wire. Chip → chip wires stay inside the ALU;
//! In → chip brings a signal in, chip → Out sends one out, In → Out passes
//! it straight through.
//!
//! The server owns all of it. The screen (`alu.rs`) is sent a [`BoardView`]
//! while it's open and asks for changes with [`Request`]s.

use std::collections::HashMap;

use yog_api::BlockPos;
use yog_api::Schema;
use yog_script_native::{YsBoardBusTopology, YsBoardFaceRoles, YsBoardWireRouting};

use crate::cables;
use crate::chip::{ChipMeta, CircuitData};
use crate::content::Tier;
use crate::vm::{PortMode, RedstoneVM};

mod chip_lifecycle;
mod chip_simulation;
mod chip_tick;
#[cfg(test)]
mod chip_tick_tests;
mod face_roles;
mod protocol;
pub(crate) mod server;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_routing_tests;

pub use protocol::{BoardFrame, BoardView, BusView, ChipView, Request, SideView, send};
pub use server::{forget_in, load, nested_wires, restore, save, tick};

/// The six sides, in the order the graph lists them.
pub const SIDES: [&str; 6] = ["N", "S", "E", "W", "U", "D"];
/// Chip slots in an ALU's inventory (a tier uses the first `max_chips`).
pub const CHIP_SLOTS: u8 = 8;

/// Server → client: the board of the ALU being looked at.
pub const VIEW_CHANNEL: &str = "yog-vlsi:board";
/// Client → server: a change to it.
pub const REQUEST_CHANNEL: &str = "yog-vlsi:board_request";

#[derive(Debug, Clone, PartialEq, Eq, Hash, Schema)]
pub struct AluId {
    pub dimension: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl AluId {
    pub fn pos(&self) -> BlockPos {
        BlockPos {
            x: self.x,
            y: self.y,
            z: self.z,
        }
    }
    pub(super) fn xyz(&self) -> (i32, i32, i32) {
        (self.x, self.y, self.z)
    }
}

/// A node of the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Schema)]
pub enum Node {
    In,
    Out,
    Chip(u8),
    /// The bus on side [`SIDES`]`[i]`.
    Bus(u8),
}

/// A pin: a side of `In`/`Out` (`"N"`, …) or a chip's port label.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Schema)]
pub struct Pin {
    pub node: Node,
    pub name: String,
}

impl Pin {
    pub fn new(node: Node, name: impl Into<String>) -> Self {
        Pin {
            node,
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Schema)]
pub struct Wire {
    pub from: Pin,
    pub to: Pin,
}

impl Wire {
    /// Resolve the first persisted driver using borrowed pin identity.
    pub(crate) fn driver<'a>(wires: &'a [Wire], node: Node, name: &str) -> Option<&'a Wire> {
        let index = YsBoardWireRouting::new().ys_FindDriver(wires.len() as i64, |index| {
            let to = &wires[index as usize].to;
            to.node == node && to.name == name
        });
        usize::try_from(index)
            .ok()
            .and_then(|index| wires.get(index))
    }

    fn incoming_level(wires: &[Wire], levels: &HashMap<Pin, u8>, node: Node, name: &str) -> u8 {
        Self::driver(wires, node, name)
            .and_then(|wire| levels.get(&wire.from))
            .copied()
            .unwrap_or(0)
    }

    /// Apply the same authored edit policy on the server and optimistic UI.
    pub(crate) fn install(self, wires: &mut Vec<Wire>, lifted: Option<&Pin>) -> bool {
        let routing = YsBoardWireRouting::new();
        let decision = routing.ys_Plan(
            lifted.is_some(),
            lifted == Some(&self.to),
            wires.len() as i64,
            |index| {
                let wire = &wires[index as usize];
                wire.from == self.from && Some(&wire.to) == lifted
            },
        );
        match decision {
            YsBoardWireRouting::k_Unchanged => return true,
            YsBoardWireRouting::k_Replace => {}
            _ => return false,
        }
        wires.retain(|wire| {
            routing.ys_Preserves(
                Some(&wire.to) == lifted,
                wire.to == self.to,
                self.to.node == Node::Out,
                wire.from.node == Node::In,
                wire.from.name == self.to.name,
            )
        });
        wires.push(self);
        true
    }
}

/// What's saved of a board.
#[derive(Debug, Clone, Schema)]
pub(super) struct Saved {
    tier: Tier,
    wires: Vec<Wire>,
    /// Where the player put each chip slot's node.
    layout: Vec<(u8, (f32, f32))>,
    /// Where the player put the In and Out panels (and the buses).
    #[data(default)]
    panels: Vec<(Node, (f32, f32))>,
    /// How many channel rows each bus node shows, by side.
    #[data(default)]
    bus_rows: Vec<(u8, u16)>,
}

/// Rows a bus node shows until it's pulled open.
pub(super) const BUS_ROWS: u16 = YsBoardBusTopology::k_DefaultRows as u16;

/// A chip sitting in a slot.
pub(super) struct Installed {
    meta: ChipMeta,
    circuit: CircuitData,
    sim: chip_simulation::BoardChipSimulation,
}

impl Installed {
    pub(super) fn new(meta: ChipMeta, circuit: CircuitData, vm: RedstoneVM) -> Self {
        let ins = circuit
            .ports
            .iter()
            .filter(|p| p.dir.inputs())
            .map(|p| (p.x, p.y, p.z))
            .collect();
        let outs = circuit
            .ports
            .iter()
            .filter(|p| p.dir.outputs())
            .map(|p| (p.x, p.y, p.z))
            .collect();
        let sim = chip_simulation::BoardChipSimulation::select(
            vm,
            ins,
            outs,
            &meta.id,
            meta.tier.steps_per_tick(),
            chip_simulation::BackendPreference::configured(),
            crate::vm::resident::GameBus,
        );
        Installed { meta, circuit, sim }
    }
}

pub(super) struct Board {
    saved: Saved,
    chips: Vec<Option<Installed>>,
    /// The level on every source pin, and on every driven `Out` side.
    levels: HashMap<Pin, u8>,
    /// The name of the Redstone Port on each side's cable.
    side_names: HashMap<String, String>,
    /// The cable on each side (`cables::ANALOG`, `DIGITAL`), looked at when
    /// cables change and at the scheduled sync interval — not every tick.
    cables: [Option<&'static str>; 6],
    /// `cables` has been looked at.
    cables_known: bool,
    /// What this ALU last drove onto each bus channel `(side, channel)`.
    bus_driven: yog_script_native::YsBoardBusDrives,
}

impl Board {
    pub(super) fn new(tier: Tier) -> Self {
        Board {
            saved: Saved {
                tier,
                wires: Vec::new(),
                layout: Vec::new(),
                panels: Vec::new(),
                bus_rows: Vec::new(),
            },
            chips: (0..CHIP_SLOTS).map(|_| None).collect(),
            levels: HashMap::new(),
            side_names: HashMap::new(),
            cables: [None; 6],
            cables_known: false,
            bus_driven: yog_script_native::YsBoardBusDrives::new(),
        }
    }

    pub(super) fn side_is_output(&self, side: &str) -> bool {
        Wire::driver(&self.saved.wires, Node::Out, side).is_some()
    }

    pub(super) fn active(&self, slot: u8) -> Option<&Installed> {
        if slot as usize >= self.saved.tier.max_chips() {
            return None;
        }
        self.chips.get(slot as usize)?.as_ref()
    }

    /// The mode of a chip pin (`None`: no such pin on an active chip).
    pub(super) fn chip_pin(&self, slot: u8, name: &str) -> Option<PortMode> {
        self.active(slot)?
            .meta
            .ports
            .iter()
            .find(|p| p.label == name)
            .map(|p| p.dir)
    }

    /// How many channels of a bus this ALU's tier sees.
    pub(super) fn bus_channels(&self) -> u16 {
        YsBoardBusTopology::ys_Channels(
            self.saved.tier.digital_channels() as i32,
            i32::from(cables::BUS_CHANNELS),
        ) as u16
    }

    /// The channel (0-based) a pin of bus `side` names, if the bus is there and the tier sees it.
    pub(super) fn bus_channel(&self, side: u8, name: &str) -> Option<u8> {
        let n: u16 = name.parse().ok()?;
        u8::try_from(YsBoardBusTopology::ys_PhysicalIndex(
            self.is_bus(side as usize),
            i32::from(self.bus_channels()),
            i32::from(n),
        ))
        .ok()
    }

    pub(super) fn bus_rows(&self, side: u8) -> u16 {
        let rows = self
            .saved
            .bus_rows
            .iter()
            .find(|(s, _)| *s == side)
            .map_or(BUS_ROWS, |(_, r)| *r);
        YsBoardBusTopology::ys_VisibleRows(i32::from(rows), i32::from(self.bus_channels())) as u16
    }

    pub(super) fn is_source(&self, pin: &Pin) -> bool {
        match pin.node {
            Node::In => SIDES.contains(&pin.name.as_str()) && !self.side_is_output(&pin.name),
            Node::Out => false,
            Node::Chip(slot) => self
                .chip_pin(slot, &pin.name)
                .is_some_and(PortMode::outputs),
            Node::Bus(side) => self.bus_channel(side, &pin.name).is_some(),
        }
    }

    pub(super) fn is_sink(&self, pin: &Pin) -> bool {
        match pin.node {
            Node::In => false,
            Node::Out => SIDES.contains(&pin.name.as_str()),
            Node::Chip(slot) => self.chip_pin(slot, &pin.name).is_some_and(PortMode::inputs),
            Node::Bus(side) => self.bus_channel(side, &pin.name).is_some(),
        }
    }

    pub(super) fn apply(&mut self, request: Request) -> Result<(), String> {
        match request {
            Request::Connect { from, to, .. } => self.connect(Wire { from, to }, None)?,
            Request::Reconnect {
                from, old_to, to, ..
            } => {
                self.connect(Wire { from, to }, Some(&old_to))?;
            }
            Request::Watch { .. } | Request::Unwatch { .. } => return Ok(()),
            Request::Disconnect { to, .. } => self.saved.wires.retain(|w| w.to != to),
            Request::Clear { .. } => self.saved.wires.clear(),
            Request::Move {
                node: Node::Chip(slot),
                x,
                y,
                ..
            } => {
                self.saved.layout.retain(|(s, _)| *s != slot);
                self.saved.layout.push((slot, (x, y)));
            }
            Request::Move { node, x, y, .. } => {
                self.saved.panels.retain(|(n, _)| *n != node);
                self.saved.panels.push((node, (x, y)));
            }
            Request::BusRows { side, rows, .. } => {
                self.saved.bus_rows.retain(|(s, _)| *s != side);
                self.saved.bus_rows.push((side, rows.max(1)));
            }
        }
        Ok(())
    }

    fn connect(&mut self, wire: Wire, lifted: Option<&Pin>) -> Result<(), String> {
        if !self.is_source(&wire.from) || !self.is_sink(&wire.to) {
            return Err(crate::res::Strings::board_wire_direction());
        }
        if !wire.install(&mut self.saved.wires, lifted) {
            return Err(crate::res::Strings::board_wire_direction());
        }
        Ok(())
    }

    /// Which sides a digital cable reaches now.
    pub(super) fn sync_cables(&mut self, alu: &AluId) {
        // The first look: cables written into the world while the server was
        // down are joined up.
        if !self.cables_known {
            yog_script_native::ys_RefreshAround(
                &alu.dimension,
                alu.x,
                alu.y,
                alu.z,
                crate::content::Blocks::ANALOG_CABLE,
                crate::content::Blocks::DIGITAL_CABLE,
            );
        }
        for (i, side) in SIDES.iter().enumerate() {
            self.cables[i] = cables::cable_at(&alu.dimension, cables::beside(alu.xyz(), side));
        }
        self.cables_known = true;
    }

    /// A digital cable reaches side `i`: it's a bus.
    pub(super) fn is_bus(&self, i: usize) -> bool {
        self.cables.get(i) == Some(&Some(cables::DIGITAL))
    }

    /// What every source drives now: the inputs coming into the ALU's sides,
    /// the chips' output ports and the bus channels shown or wired.
    fn sources(&self, alu: &AluId, roles: &YsBoardFaceRoles) -> HashMap<Pin, u8> {
        let max = self.saved.tier.max_chips();
        let mut levels = HashMap::new();
        for (i, &side) in SIDES.iter().enumerate() {
            if !roles.ys_IsOutput(i as i32) {
                let level = yog_script_native::ys_ReadAnalogSide(
                    cables::ANALOG,
                    &alu.dimension,
                    alu.x,
                    alu.y,
                    alu.z,
                    side,
                    self.cables[i] == Some(cables::ANALOG),
                    cables::SIDE_CHANNEL,
                );
                levels.insert(Pin::new(Node::In, side), level);
            }
        }
        for (slot, chip) in self.chips.iter().enumerate().take(max) {
            let Some(chip) = chip else { continue };
            for port in chip.circuit.ports.iter().filter(|p| p.dir.outputs()) {
                levels.insert(
                    Pin::new(Node::Chip(slot as u8), &port.label),
                    chip.sim.output(port.x, port.y, port.z),
                );
            }
        }
        for (i, side) in SIDES.iter().enumerate().filter(|(i, _)| self.is_bus(*i)) {
            let at = cables::beside(alu.xyz(), side);
            self.sample_bus_sources(i as u8, |pin, channel| {
                levels.insert(
                    pin,
                    yog_script_native::ys_ReadBusLevel(
                        cables::DIGITAL,
                        &alu.dimension,
                        at.x,
                        at.y,
                        at.z,
                        channel,
                    ),
                );
            });
        }
        levels
    }

    /// Keep persisted labels byte-for-byte, parsing only wired labels. The
    /// authored topology owns the sequence and the physical channel range.
    fn sample_bus_sources(&self, side: u8, mut emit: impl FnMut(Pin, u8)) {
        let wires = &self.saved.wires;
        YsBoardBusTopology::new().ys_Sample(
            i32::from(self.bus_rows(side)),
            i32::from(self.bus_channels()),
            wires.len() as i64,
            |index| {
                let from = &wires[index as usize].from;
                if from.node != Node::Bus(side) {
                    return 0;
                }
                i32::from(from.name.parse::<u16>().unwrap_or(0))
            },
            |channel, index| {
                let name = if index < 0 {
                    (channel + 1).to_string()
                } else {
                    wires[index as usize].from.name.clone()
                };
                emit(Pin::new(Node::Bus(side), name), channel as u8);
            },
        );
    }

    /// One server tick: every wire carries its source's level into the
    /// chips, the chips step with it, and what they put out leaves by the
    /// output sides the same tick — a signal crosses an ALU in the chips'
    /// own steps, no tick lost waiting on either side of them.
    pub(super) fn tick(&mut self, alu: &AluId, deadline: std::time::Instant) {
        let roles = face_roles::project(&self.saved.wires);
        let before = self.sources(alu, &roles);
        self.advance_chips(&before, deadline);

        // Out: what they put out now, through the output sides.
        let mut levels = self.sources(alu, &roles);
        let mut driven = Vec::new();
        for (i, &side) in SIDES.iter().enumerate() {
            if roles.ys_IsOutput(i as i32) {
                let level = Wire::incoming_level(&self.saved.wires, &levels, Node::Out, side);
                if let Some(error) = yog_script_native::ys_WriteAnalogSide(
                    cables::ANALOG,
                    &alu.dimension,
                    alu.x,
                    alu.y,
                    alu.z,
                    side,
                    self.cables[i] == Some(cables::ANALOG),
                    cables::SIDE_CHANNEL,
                    level,
                ) {
                    yog_api::warn!("[yog-vlsi] driving an analog cable: {error}");
                }
                driven.push((Pin::new(Node::Out, side), level));
            }
        }
        self.stage_bus_drives(&levels);
        self.bus_driven.ys_Commit(|side, channel, level| {
            let at = cables::beside(alu.xyz(), SIDES[usize::from(side)]);
            if let Some(error) = yog_script_native::ys_WriteBusLevel(
                cables::DIGITAL,
                &alu.dimension,
                at.x,
                at.y,
                at.z,
                channel,
                level,
            ) {
                yog_api::warn!("[yog-vlsi] driving the bus: {error}");
            }
        });
        levels.extend(driven);
        self.levels = levels;
    }

    /// The last valid wire wins when persisted aliases name the same channel.
    /// Missing sources drive zero; disappeared bus outputs are cleared at commit.
    fn stage_bus_drives(&mut self, levels: &HashMap<Pin, u8>) {
        for w in &self.saved.wires {
            if let Node::Bus(side) = w.to.node
                && let Some(ch) = self.bus_channel(side, &w.to.name)
            {
                self.bus_driven
                    .ys_Stage(side, ch, levels.get(&w.from).copied().unwrap_or(0));
            }
        }
    }

    pub(super) fn view(&self, alu: &AluId) -> BoardView {
        let roles = face_roles::project(&self.saved.wires);
        BoardView {
            alu: alu.clone(),
            tier: self.saved.tier,
            chips: self
                .chips
                .iter()
                .enumerate()
                .filter_map(|(slot, c)| {
                    let c = c.as_ref()?;
                    Some(ChipView {
                        slot: slot as u8,
                        name: c.meta.name.clone(),
                        tier: c.meta.tier,
                        pins: c
                            .meta
                            .ports
                            .iter()
                            .map(|p| (p.label.clone(), p.dir))
                            .collect(),
                        active: slot < self.saved.tier.max_chips(),
                    })
                })
                .collect(),
            // A side shows where an analog cable reaches it — or a wire
            // still does (to take it off).
            sides: SIDES
                .iter()
                .enumerate()
                .filter(|&(i, _)| {
                    self.cables[i] == Some(cables::ANALOG) || roles.ys_IsWired(i as i32)
                })
                .map(|(i, &side)| SideView {
                    side: side.to_string(),
                    name: self.side_names.get(side).cloned(),
                    output: roles.ys_IsOutput(i as i32),
                })
                .collect(),
            buses: (0..SIDES.len() as u8)
                .filter(|&i| self.is_bus(i as usize))
                .map(|i| BusView {
                    index: i,
                    side: SIDES[i as usize].to_string(),
                    channels: self.bus_channels(),
                    rows: self.bus_rows(i),
                })
                .collect(),
            wires: self.saved.wires.clone(),
            layout: self
                .saved
                .layout
                .iter()
                .map(|&(s, p)| (Node::Chip(s), p))
                .chain(self.saved.panels.iter().copied())
                .collect(),
            levels: self.levels.iter().map(|(p, l)| (p.clone(), *l)).collect(),
        }
    }
}
