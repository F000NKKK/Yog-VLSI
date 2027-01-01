//! VLSI Workbench: designs live on Blueprints, chips are fabricated from
//! them.
//!
//! The block's inventory screen (`workbench.yui`) has a chip slot (where a
//! fabricated chip comes out), six resource slots and a Blueprint slot.
//! Whatever goes into a resource slot is swallowed into the workbench's own
//! store (blocks count ×9, quartz blocks ×4), so it holds any amount. A
//! blank Blueprint gets a name and a tier (Create); a written one opens in
//! the editor or is fabricated into a chip, paid from the store.
//!
//! The server owns stores and requests. The generated view calls
//! the authored Workbench and WorkbenchViewModel on the client.

yog_api::ui_include!("workbench/views/script/Workbench");

mod client;
mod sessions;
use sessions::Sessions;

use std::collections::HashMap;
use yog_api::sync::{LazyLock, Mutex};

use yog_api::Schema;
use yog_api::{BlockPos, EventPhase, Registry};

use crate::chip::{Blueprint, ChipMeta};
use crate::content::Items;
use crate::content::Tier;
use crate::designs;
use crate::editor;
use crate::res::Strings;
use crate::resources::{Amounts, Resource};

pub const WORKBENCH_ID: &str = crate::content::Blocks::VLSI_WORKBENCH;
pub const BLUEPRINT_ID: &str = Items::BLUEPRINT;

/// The workbench's own slots.
const CHIP_SLOT: u32 = 0;
const BLUEPRINT_SLOT: u32 = 7;
/// Client → server requests.
const BIND_CHANNEL: &str = "yog-vlsi:wb_bind";
const REQUEST_CHANNEL: &str = "yog-vlsi:wb_request";
/// Server → client state.
const STATE_CHANNEL: &str = "yog-vlsi:wb_state";
/// Server ticks between looks at the open workbenches.
const TICK_EVERY: u64 = 5;
/// A workbench in the world.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Schema)]
pub struct BenchId {
    pub dimension: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BenchId {
    fn pos(&self) -> BlockPos {
        BlockPos {
            x: self.x,
            y: self.y,
            z: self.z,
        }
    }
}

/// What's on the Blueprint slot.
#[derive(Debug, Clone, PartialEq, Schema)]
pub enum BlueprintView {
    None,
    Blank,
    Design {
        name: String,
        tier: Tier,
        ports: usize,
        blocks: usize,
        cost: Amounts,
    },
}

/// What a workbench screen shows — sent to the player who has it open.
#[derive(Debug, Clone, PartialEq, Schema)]
pub struct BenchState {
    pub bench: BenchId,
    pub session: u64,
    pub generation: u64,
    pub stored: Amounts,
    pub blueprint: BlueprintView,
    /// The chip slot is empty (a fabricated chip can come out).
    pub chip_free: bool,
}

#[derive(Debug, Schema)]
enum Request {
    /// `design`: a ready-made one to start from ([`designs`]).
    Create {
        bench: BenchId,
        name: String,
        tier: Tier,
        design: Option<String>,
    },
    Edit {
        bench: BenchId,
    },
    Fabricate {
        bench: BenchId,
    },
}

#[derive(Debug, Schema)]
struct SessionRequest {
    session: u64,
    generation: u64,
    request: Request,
}

// ── The server side ──────────────────────────────────────────────────────────

/// Each workbench's store.
static STORES: LazyLock<Mutex<HashMap<BenchId, Amounts>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// Who has actually opened a workbench, and what they were last sent.
static SESSIONS: LazyLock<Mutex<Sessions>> = LazyLock::new(|| Mutex::new(Sessions::default()));
static TICKS: Mutex<u64> = Mutex::new(0);

/// Moves what's in the resource slots of `bench` into its store.
fn absorb(bench: &BenchId) {
    let mut gained = [0u64; 6];
    for r in Resource::ALL {
        let Some(yog_api::Stack { item, count, .. }) =
            yog_api::event::block::inventory_slot(&bench.dimension, bench.pos(), r.slot())
        else {
            continue;
        };
        if let Some(units) = r.units_of(&item)
            && yog_api::event::block::set_inventory_slot(
                &bench.dimension,
                bench.pos(),
                r.slot(),
                item,
                0,
                "",
            )
        {
            gained[r.index()] += units * count as u64;
        }
    }
    if gained.iter().any(|g| *g > 0) {
        let mut stores = STORES.lock();
        let store = stores.entry(bench.clone()).or_default();
        for (s, g) in store.iter_mut().zip(gained) {
            *s = s.saturating_add(g);
        }
    }
}

fn blueprint_item(bench: &BenchId) -> Option<yog_api::Stack> {
    yog_api::event::block::inventory_slot(&bench.dimension, bench.pos(), BLUEPRINT_SLOT)
        .filter(|stack| stack.item.as_str() == BLUEPRINT_ID)
}

fn blueprint_in(bench: &BenchId) -> (BlueprintView, Option<Blueprint>) {
    match blueprint_item(bench) {
        Some(yog_api::Stack { snbt: nbt, .. }) => match Blueprint::from_nbt(&nbt) {
            Some(bp) => {
                let view = BlueprintView::Design {
                    name: bp.name.clone(),
                    tier: bp.tier,
                    ports: bp.circuit.ports.len(),
                    blocks: bp.circuit.blocks.len(),
                    cost: crate::resources::circuit_cost(&bp.circuit, &|id| {
                        crate::chip::CircuitData::load_for_chip(id)
                    }),
                };
                (view, Some(bp))
            }
            None => (BlueprintView::Blank, None),
        },
        _ => (BlueprintView::None, None),
    }
}

fn state_of(bench: &BenchId, session: u64, generation: u64) -> BenchState {
    BenchState {
        bench: bench.clone(),
        session,
        generation,
        stored: STORES.lock().get(bench).copied().unwrap_or_default(),
        blueprint: blueprint_in(bench).0,
        chip_free: yog_api::event::block::inventory_slot(&bench.dimension, bench.pos(), CHIP_SLOT)
            .is_none(),
    }
}

/// Every few ticks: swallow resources, and tell watchers what changed.
pub fn tick() {
    SESSIONS.lock().expire_pending();
    let n = {
        let mut t = TICKS.lock();
        *t += 1;
        *t
    };
    if n % TICK_EVERY != 0 {
        return;
    }
    let watchers = SESSIONS.lock().watching();
    for (player, bench, session, generation) in watchers {
        if !SESSIONS.lock().authorizes(&player, &bench, session) {
            continue;
        }
        if !bench.is_live(&player) {
            SESSIONS.lock().close_if_current(&player, &bench, session);
            continue;
        }
        absorb(&bench);
        let Some(generation) = generation else {
            continue;
        };
        let state = state_of(&bench, session, generation);
        if SESSIONS.lock().changed(&player, &state) {
            let bytes = yog_api::yog_data::to_bytes(&state);
            yog_api::event::net::send_to_player(&player, STATE_CHANNEL, &bytes);
        }
    }
}

impl Request {
    fn bench(&self) -> &BenchId {
        match self {
            Self::Create { bench, .. } | Self::Edit { bench } | Self::Fabricate { bench } => bench,
        }
    }
}

/// Runs a client's request; the reply goes to its action bar.
fn run_request(player: &str, request: Request) -> String {
    match request {
        Request::Create {
            bench,
            name,
            tier,
            design,
        } => {
            if !matches!(blueprint_in(&bench).0, BlueprintView::Blank) {
                return Strings::workbench_need_blank();
            }
            let mut bp = Blueprint::new(name.clone(), tier);
            if let Some(design) = design {
                let Some(d) = designs::named(&design) else {
                    return Strings::workbench_no_design(&design);
                };
                bp.circuit = d.circuit(tier);
            }
            if !yog_api::event::block::set_inventory_slot(
                &bench.dimension,
                bench.pos(),
                BLUEPRINT_SLOT,
                BLUEPRINT_ID,
                1,
                bp.to_nbt(),
            ) {
                return Strings::workbench_write_failed();
            }
            Strings::workbench_created(&name, tier.name())
        }
        Request::Edit { bench } => {
            let Some(bp) = blueprint_in(&bench).1 else {
                return Strings::workbench_need_written();
            };
            let back = yog_api::event::player::info(player)
                .and_then(|i| yog_api::event::entity::position(i.uuid))
                .map(|p| (p.x, p.y, p.z))
                .unwrap_or((
                    bench.x as f64 + 0.5,
                    bench.y as f64 + 1.0,
                    bench.z as f64 + 0.5,
                ));
            let source = editor::Source {
                dimension: bench.dimension.clone(),
                pos: bench.pos(),
                slot: BLUEPRINT_SLOT,
            };
            match editor::enter(player, &bp, source, &bench.dimension, back) {
                Ok(()) => String::new(),
                Err(e) => e,
            }
        }
        Request::Fabricate { bench } => fabricate(player, &bench),
    }
}

#[derive(Schema)]
struct FabricationFeedback {
    player: String,
}

fn fabricate(player: &str, bench: &BenchId) -> String {
    let Some(bp) = blueprint_item(bench).and_then(|item| Blueprint::from_nbt(&item.snbt)) else {
        return Strings::workbench_need_written();
    };
    if yog_api::event::block::inventory_slot(&bench.dimension, bench.pos(), CHIP_SLOT).is_some() {
        return Strings::workbench_take_chip();
    }
    let cost = crate::resources::fabrication_cost(&bp.circuit, &|id| {
        crate::chip::CircuitData::load_for_chip(id)
    });
    let stored = STORES.lock().get(bench).copied().unwrap_or_default();
    let shortfalls = crate::resources::shortfalls(stored, cost);
    let missing: Vec<String> = Resource::ALL
        .iter()
        .filter_map(|r| {
            let units = shortfalls[r.index()];
            (units != 0).then(|| format!("{} {}", r.shown(units), r.name()))
        })
        .collect();
    if !missing.is_empty() {
        return Strings::workbench_not_enough(missing.join(", "));
    }
    let meta = ChipMeta {
        id: crate::chip::new_id(),
        tier: bp.tier,
        name: bp.name.clone(),
        ports: bp.circuit.ports.clone(),
    };
    bp.circuit.save_for_chip(&meta.id);
    if !yog_api::event::block::set_inventory_slot(
        &bench.dimension,
        bench.pos(),
        CHIP_SLOT,
        bp.tier.chip(),
        1u32,
        meta.to_nbt(),
    ) {
        return Strings::workbench_chip_failed();
    }
    let mut stores = STORES.lock();
    let store = stores.entry(bench.clone()).or_default();
    for (s, c) in store.iter_mut().zip(cost) {
        *s -= c;
    }
    drop(stores);
    // The Script provider may be absent during a reload. Feedback is
    // best-effort and must not alter a committed fabrication.
    let _: Option<bool> = yog_api::call_export(
        "yog-vlsi",
        "fabrication_feedback",
        &FabricationFeedback {
            player: player.to_owned(),
        },
    );
    Strings::workbench_fabricated(&meta.name, bp.tier.name(), meta.ports.len())
}

/// The block, its screen, and the server side.
#[yog_api::script_export(WorkbenchHost)]
pub fn setup(registry: &mut Registry) {
    // The screen's markup lays out the block's inventory
    // (content/vlsi_workbench.yblock opens it).
    let screen = register(registry);

    registry.on_client_packet(STATE_CHANNEL, move |ev| {
        if let Ok(state) = yog_api::yog_data::read_bytes::<BenchState>(&ev.payload) {
            screen.update(move |_| client::apply(state));
        }
    });

    registry.on_packet(BIND_CHANNEL, |ev| {
        let Ok(generation) = yog_api::yog_data::read_bytes::<u64>(&ev.payload) else {
            return;
        };
        let Some((bench, session)) = SESSIONS.lock().target(&ev.player) else {
            return;
        };
        if bench.is_live(&ev.player) {
            SESSIONS
                .lock()
                .bind(&ev.player, &bench, session, generation);
        }
    });

    registry.on_packet(REQUEST_CHANNEL, |ev| {
        let Ok(SessionRequest {
            session,
            generation,
            request,
        }) = yog_api::yog_data::read_bytes::<SessionRequest>(&ev.payload)
        else {
            return;
        };
        let bench = request.bench().clone();
        // Reject unrelated targets before looking at player or block state.
        if !SESSIONS
            .lock()
            .authorizes_command(&ev.player, &bench, session, generation)
        {
            return;
        }
        if !bench.is_live(&ev.player) {
            SESSIONS
                .lock()
                .close_if_current(&ev.player, &bench, session);
            return;
        }
        let reply = run_request(&ev.player, request);
        if !reply.is_empty() {
            yog_api::event::chat::actionbar(&ev.player, &reply);
        }
        // Whatever changed shows on the next look.
        SESSIONS.lock().refresh(&ev.player, &bench, session);
    });

    // Use Post is accepted, but still precedes the vanilla menu opening.
    // Wait for the real container Open Post before admitting any request.
    registry.on::<yog_api::event::block::Use, _>(|e, cx| -> bool {
        match cx.phase() {
            EventPhase::Pre => SESSIONS.lock().begin_use(&e.player_name),
            EventPhase::Post if e.block_id == WORKBENCH_ID => {
                let bench = BenchId {
                    dimension: e.dimension.clone(),
                    x: e.pos.x,
                    y: e.pos.y,
                    z: e.pos.z,
                };
                SESSIONS.lock().accepted_use(&e.player_name, bench);
            }
            _ => {}
        }
        true // the inventory opens
    });
    registry.on::<yog_api::event::container::Open, _>(|ev, cx| -> bool {
        if cx.phase() == EventPhase::Post {
            SESSIONS
                .lock()
                .opened(&ev.player_name, &ev.container_type, &ev.dimension);
        }
        true
    });
    registry.on::<yog_api::event::container::Close, _>(|ev, _| {
        SESSIONS.lock().closed(&ev.player_name);
    });
    registry.on::<yog_api::event::player::session::Leave, _>(|ev, _| {
        SESSIONS.lock().left(&ev.player_name);
    });
    registry.on::<yog_api::event::block::Break, _>(|ev, cx| -> bool {
        if cx.phase() == EventPhase::Post && ev.block_id == WORKBENCH_ID {
            SESSIONS.lock().invalidate(&BenchId {
                dimension: ev.dimension.clone(),
                x: ev.pos.x,
                y: ev.pos.y,
                z: ev.pos.z,
            });
        }
        true
    });
}

/// Where it's kept in the world store.
const STORE_KEY: &str = "workbenches";

pub fn load_resources() {
    SESSIONS.lock().clear();
    *TICKS.lock() = 0;
    let saved: Vec<(BenchId, Amounts)> = crate::saved::load(STORE_KEY);
    *STORES.lock() = saved.into_iter().collect();
}

pub fn save_resources() {
    let stores: Vec<(BenchId, Amounts)> =
        STORES.lock().iter().map(|(k, v)| (k.clone(), *v)).collect();
    crate::saved::save(STORE_KEY, &stores);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(stored: Amounts, blueprint: BlueprintView) -> BenchState {
        BenchState {
            session: 1,
            generation: 1,
            bench: BenchId {
                dimension: "minecraft:overworld".into(),
                x: 0,
                y: 0,
                z: 0,
            },
            stored,
            blueprint,
            chip_free: true,
        }
    }

    #[test]
    fn slots_fit_the_screen_apart() {
        let def = yog_kit::inventory_of::<View>().unwrap();
        assert_eq!(def.slot_count, 8);
        assert!(def.include_player_inventory);
        let (px, py) = def.player_inv_offset;
        // The player's inventory (9×18 by 3×18 + 4 + 18) stays on screen.
        assert!(px + 9.0 * 18.0 <= WIDTH && py + 76.0 <= HEIGHT, "{px},{py}");
        for (i, a) in def.layout.iter().enumerate() {
            assert!(
                a.x >= 0.0 && a.y >= 0.0 && a.x + 16.0 <= WIDTH && a.y + 16.0 < py,
                "slot {i} at {a:?}"
            );
            for b in &def.layout[i + 1..] {
                assert!(
                    (a.x - b.x).abs() >= 18.0 || (a.y - b.y).abs() >= 18.0,
                    "{a:?} overlaps {b:?}"
                );
            }
        }
    }

    #[test]
    fn request_and_state_wire_preserve_session_identity() {
        let state = BenchState {
            session: u64::MAX,
            generation: u64::MAX,
            ..state([0; 6], BlueprintView::Blank)
        };
        let request = SessionRequest {
            session: state.session,
            generation: state.generation,
            request: Request::Create {
                bench: state.bench.clone(),
                name: "Fixture".into(),
                tier: Tier::ALL[0],
                design: None,
            },
        };
        let bytes = yog_api::yog_data::to_bytes(&request);
        let decoded = yog_api::yog_data::read_bytes::<SessionRequest>(&bytes).unwrap();
        assert_eq!(decoded.session, u64::MAX);
        assert_eq!(decoded.generation, u64::MAX);
        assert_eq!(decoded.request.bench(), &state.bench);
        let bytes = yog_api::yog_data::to_bytes(&state);
        assert_eq!(
            yog_api::yog_data::read_bytes::<BenchState>(&bytes).unwrap(),
            state
        );
    }

    /// The screen's resource slots take what the resources' table says they're worth.
    #[test]
    fn resource_slots_take_the_resources_inputs() {
        let def = yog_kit::inventory_of::<View>().unwrap();
        for r in Resource::ALL {
            let mut accepts = def.layout[r.slot() as usize].accepts.clone();
            let mut inputs: Vec<String> = r.inputs().iter().map(|(i, _)| i.to_string()).collect();
            accepts.sort();
            inputs.sort();
            assert_eq!(accepts, inputs, "{}", r.name());
        }
    }
}
