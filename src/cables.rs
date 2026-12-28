//! Cables: two signal networks of Yog Pipes (DESIGN.md §4.4).
//!
//! - **Analog** (`analog_cable`): one level 0–15. A Redstone Port joins it
//!   to vanilla redstone. Right-click opens its screen (`port.yui`): its
//!   name, and Input (redstone → cable) or Output (cable → redstone). The
//!   ALU screen shows that name on the side whose cable reaches the port.
//! - **Digital** (`digital_cable`): ALU to ALU — a bus of [`BUS_CHANNELS`]
//!   channels, each a level 0–15 (the highest any ALU on it drives). An
//!   ALU side a digital cable reaches is a bus node in its graph.
//!
//! A Redstone Port with a channel joins that channel of a digital cable's
//! bus to vanilla redstone instead (an 8×8 screen: 64 ports, one bus).
//!
//! An ALU reads and drives each of its six sides through the cable block
//! next to it, so each side is its own connection.

use std::collections::HashMap;
use yog_api::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use yog_api::sync::{LazyLock, Mutex};

use yog_api::Schema;
use yog_api::{BlockPos, EventPhase, Registry, warn};
use yog_pipes::{
    AttachDef, CapabilityDef, Distribution, EndpointDef, EndpointTarget, Mechanic, PipePos,
};

/// What a Yog Pipes call answered; an error when Pipes isn't loaded.
fn pipes<T>(answer: Option<Result<T, String>>) -> Result<T, String> {
    answer.unwrap_or_else(|| Err(NO_PIPES.to_string()))
}

/// What a call says when Yog Pipes isn't there to answer.
const NO_PIPES: &str = "Yog Pipes isn't loaded";

use crate::content::Blocks;

pub const ANALOG: &str = "yog-vlsi:analog";
pub const DIGITAL: &str = "yog-vlsi:digital";
/// The channel an ALU side's level travels on.
pub const SIDE_CHANNEL: u8 = 0;
/// A digital bus's channels (an ALU's tier sees the first of them).
pub const BUS_CHANNELS: u16 = 256;

/// A Redstone Port.
#[derive(Debug, Clone, PartialEq, Eq, Schema)]
pub struct RedstonePort {
    /// `true`: the cable's level comes out as redstone; `false`: the
    /// redstone it receives goes into the cable.
    pub output: bool,
    pub name: String,
    /// A bus channel (from 1): it joins that channel of a digital cable;
    /// 0, an analog cable.
    #[data(default)]
    pub channel: u16,
}

impl RedstonePort {
    pub fn new() -> Self {
        RedstonePort {
            output: false,
            name: String::new(),
            channel: 0,
        }
    }

    /// The capability and channel it's on.
    fn link(&self) -> (&'static str, u8) {
        let link = yog_script_native::YsRedstonePortLink::new(i32::from(self.channel));
        let capability = if link.ys_Digital() { DIGITAL } else { ANALOG };
        (
            capability,
            link.ys_Index(i32::from(BUS_CHANNELS), i32::from(SIDE_CHANNEL)) as u8,
        )
    }
}

/// (dimension, x, y, z) of a block.
pub type Key = (String, i32, i32, i32);

/// Every Redstone Port, by (dimension, position).
static PORTS: LazyLock<Mutex<HashMap<Key, RedstonePort>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// A cable was placed or broken: the ALUs look at their sides again.
static CABLES_CHANGED: AtomicBool = AtomicBool::new(false);
/// Ports Yog Pipes was told about since the server started: one written
/// into the world while it was down is joined to its cables by the first look.
static PORTS_SEEN: LazyLock<Mutex<std::collections::HashSet<Key>>> =
    LazyLock::new(Default::default);
/// Ticks since the ports were last looked for in the world.
static PORT_TICKS: AtomicU64 = AtomicU64::new(0);
/// How often: a port broken by hand goes at once (`register`); one blown
/// up or pushed away, by the next look.
const PORT_CHECK_EVERY: u64 = 20;

/// Whether a cable was placed or broken since the last call.
pub fn cables_changed() -> bool {
    CABLES_CHANGED.swap(false, Ordering::Relaxed)
}

pub fn redstone_port(dimension: &str, pos: BlockPos) -> RedstonePort {
    PORTS
        .lock()
        .get(&(dimension.to_string(), pos.x, pos.y, pos.z))
        .cloned()
        .unwrap_or_else(RedstonePort::new)
}

/// Forgets the Redstone Port that stood at `pos`.
pub fn forget_port(dim: &str, pos: BlockPos) {
    PORTS.lock().remove(&(dim.to_string(), pos.x, pos.y, pos.z));
}

/// Sets a Redstone Port's mode and name.
pub fn set_redstone_port(dimension: &str, pos: BlockPos, port: RedstonePort) {
    yog_script_native::ys_ClearInput(dimension, pos.x, pos.y, pos.z, port.output);
    // Off the channel it was on.
    let before = PORTS
        .lock()
        .insert((dimension.to_string(), pos.x, pos.y, pos.z), port);
    if let Some(old) = before {
        let (cap, ch) = old.link();
        yog_script_native::ys_ClearChannel(dimension, pos.x, pos.y, pos.z, cap, ch);
    }
}

/// The analog network a cable block is part of.
fn network_at(dim: &str, pos: BlockPos) -> Option<u64> {
    pipes(yog_pipes::network_info(
        ANALOG.to_string(),
        pipe_pos(dim, pos),
    ))
    .ok()
    .flatten()
    .map(|n| n.network)
}

/// The names of the named Redstone Ports, by the analog network they're on.
pub fn port_names() -> HashMap<(String, u64), String> {
    let ports: Vec<(Key, String)> = PORTS
        .lock()
        .iter()
        .filter(|(_, p)| !p.name.is_empty())
        .map(|(k, p)| (k.clone(), p.name.clone()))
        .collect();
    let mut names = HashMap::new();
    for ((dim, x, y, z), name) in ports {
        for side in ["N", "S", "E", "W", "U", "D"] {
            let at = beside((x, y, z), side);
            if cable_at(&dim, at) == Some(ANALOG)
                && let Some(net) = network_at(&dim, at)
            {
                names.insert((dim.clone(), net), name.clone());
            }
        }
    }
    names
}

/// The name of the Redstone Port the cable on an ALU side reaches.
pub fn side_port_name(
    alu: &crate::board::AluId,
    side: &str,
    names: &HashMap<(String, u64), String>,
) -> Option<String> {
    let at = beside((alu.x, alu.y, alu.z), side);
    (cable_at(&alu.dimension, at)? == ANALOG).then_some(())?;
    names
        .get(&(alu.dimension.clone(), network_at(&alu.dimension, at)?))
        .cloned()
}

fn pipe_pos(dim: &str, p: BlockPos) -> PipePos {
    PipePos {
        dim: dim.to_string(),
        x: p.x,
        y: p.y,
        z: p.z,
    }
}

/// The block next to `pos` on ALU side `side` (`N` `S` `E` `W` `U` `D`).
pub fn beside(pos: (i32, i32, i32), side: &str) -> BlockPos {
    let (x, y, z) = pos;
    let offset = yog_script_native::YsCableFaceOffset::new(yog_script_native::ys_SideIndex(side));
    BlockPos {
        x: x + offset.ys_X(),
        y: y + offset.ys_Y(),
        z: z + offset.ys_Z(),
    }
}

/// The cable network next to an ALU side: (capability, cable position).
pub fn cable_at(dim: &str, pos: BlockPos) -> Option<&'static str> {
    let index = yog_script_native::ys_CableIndex(
        dim,
        pos.x,
        pos.y,
        pos.z,
        Blocks::ANALOG_CABLE,
        Blocks::DIGITAL_CABLE,
    );
    [ANALOG, DIGITAL].get(usize::try_from(index).ok()?).copied()
}

fn is_cable(block: &str) -> bool {
    block == Blocks::ANALOG_CABLE || block == Blocks::DIGITAL_CABLE
}

/// Tells Yog Pipes about the cables and the Redstone Port — once every mod
/// has loaded.
fn register_networks() {
    let steps: [Result<(), String>; 7] = [
        pipes(yog_pipes::register_capability(signal(
            ANALOG,
            ANALOG_WORD,
            1,
        ))),
        pipes(yog_pipes::register_capability(signal(
            DIGITAL,
            DIGITAL_WORD,
            BUS_CHANNELS,
        ))),
        pipes(yog_pipes::attach(cable(
            Blocks::ANALOG_CABLE,
            ANALOG,
            ANALOG_WORD,
        ))),
        pipes(yog_pipes::attach(cable(
            Blocks::DIGITAL_CABLE,
            DIGITAL,
            DIGITAL_WORD,
        ))),
        pipes(yog_pipes::register_endpoint(listener(
            DIGITAL,
            Blocks::REDSTONE_PORT,
        ))),
        // A Display reads its registers' writes off the bus (`display.rs`).
        pipes(yog_pipes::register_endpoint(listener(
            DIGITAL,
            Blocks::DISPLAY,
        ))),
        pipes(yog_pipes::register_endpoint(listener(
            ANALOG,
            Blocks::REDSTONE_PORT,
        ))),
    ];
    for r in steps {
        if let Err(e) = r {
            warn!("[yog-vlsi] Yog Pipes: {e}");
        }
    }
}

/// A cable's word: its capability's state prefix and its link group.
const ANALOG_WORD: &str = "analog";
const DIGITAL_WORD: &str = "digital";

/// A signal network named `name` of `channels` channels, its block states
/// prefixed `prefix`: one capability to a block, nearest first, no loss.
fn signal(name: &str, prefix: &str, channels: u16) -> CapabilityDef {
    CapabilityDef {
        name: name.to_string(),
        kinds: Vec::new(),
        exclusive: true,
        state_prefix: prefix.to_string(),
        indicators: Vec::new(),
        distribution: Distribution::Nearest,
        events: None,
        mechanic: Mechanic::Signal {
            channels,
            attenuation: 0,
        },
    }
}

/// `block` as a cable of `capability`, linking only to its own `group`.
fn cable(block: &str, capability: &str, group: &str) -> AttachDef {
    AttachDef {
        block: block.to_string(),
        capability: capability.to_string(),
        groups: vec![group.into()],
        params: HashMap::new(),
    }
}

/// `block` as an endpoint of `capability` that hears its signals.
fn listener(capability: &str, block: &str) -> EndpointDef {
    EndpointDef {
        capability: capability.to_string(),
        target: EndpointTarget::Block(block.to_string()),
        kinds: Vec::new(),
        can_insert: false,
        can_extract: false,
        listens_signals: true,
        listens_messages: false,
        groups: Vec::new(),
        priority: 0,
        max_packet: 0,
        pressure: 0,
        handler: None,
    }
}

/// The Redstone Ports — every [`PORT_CHECK_EVERY`] ticks, those that still
/// stand (`check`).
fn ports(check: bool) -> Vec<(Key, RedstonePort)> {
    let all: Vec<(Key, RedstonePort)> = PORTS
        .lock()
        .iter()
        .map(|(k, p)| (k.clone(), p.clone()))
        .collect();
    if !check {
        return all;
    }
    all.into_iter()
        .filter(|((dim, x, y, z), _)| {
            let there = yog_script_native::ys_IsPort(dim, *x, *y, *z, Blocks::REDSTONE_PORT);
            if !there {
                PORTS.lock().remove(&(dim.clone(), *x, *y, *z));
            }
            there
        })
        .collect()
}

/// Redstone into the cables, before the ALUs step: what reaches a port this
/// tick is in its network for them this tick.
pub fn tick_inputs() {
    let check = PORT_TICKS
        .fetch_add(1, Ordering::Relaxed)
        .is_multiple_of(PORT_CHECK_EVERY);
    for ((dim, x, y, z), port) in ports(check) {
        if PORTS_SEEN.lock().insert((dim.clone(), x, y, z)) {
            yog_script_native::ys_RefreshAround(
                &dim,
                x,
                y,
                z,
                Blocks::ANALOG_CABLE,
                Blocks::DIGITAL_CABLE,
            );
        }
        let (cap, ch) = port.link();
        yog_script_native::ys_UpdateInput(&dim, x, y, z, port.output, cap, ch);
    }
}

/// Cable levels out as redstone, after the ALUs stepped: what they put out
/// this tick leaves this tick.
pub fn tick_outputs() {
    for ((dim, x, y, z), port) in ports(false) {
        let (cap, ch) = port.link();
        yog_script_native::ys_WriteOutput(&dim, x, y, z, port.output, cap, ch);
    }
}

/// Where it's kept in the world store.
const STORE_KEY: &str = "redstone_ports";

pub fn load() {
    register_networks();
    let saved: Vec<(Key, RedstonePort)> = crate::saved::load(STORE_KEY);
    *PORTS.lock() = saved.into_iter().collect();
}

pub fn save() {
    let ports: Vec<(Key, RedstonePort)> = PORTS
        .lock()
        .iter()
        .map(|(k, p)| (k.clone(), p.clone()))
        .collect();
    crate::saved::save(STORE_KEY, &ports);
}

pub fn register(registry: &mut Registry) {
    // A placed port starts as an unnamed input; right-click opens its
    // screen (`port.rs`).
    registry.on::<yog_api::event::block::Place, _>(|e, cx| {
        let phase = cx.phase();
        if phase == EventPhase::Pre && e.block_id == Blocks::REDSTONE_PORT {
            PORTS.lock().insert(
                (e.dimension.clone(), e.pos.x, e.pos.y, e.pos.z),
                RedstonePort::new(),
            );
        }
        if phase == EventPhase::Post && is_cable(&e.block_id) {
            CABLES_CHANGED.store(true, Ordering::Relaxed);
        }
        true
    });
    registry.on::<yog_api::event::block::Break, _>(|e, cx| {
        let phase = cx.phase();
        if phase == EventPhase::Post {
            if e.block_id == Blocks::REDSTONE_PORT {
                PORTS
                    .lock()
                    .remove(&(e.dimension.clone(), e.pos.x, e.pos.y, e.pos.z));
            } else if is_cable(&e.block_id) {
                CABLES_CHANGED.store(true, Ordering::Relaxed);
            }
        }
        true
    });
}

#[cfg(test)]
mod routing_tests;
