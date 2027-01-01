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
//! This file is the screen's code-behind — the view model `WorkbenchVm` —
//! and the server side: the stores, the requests, and the state each
//! player with a workbench open is kept up to date with.

yog_api::ui_include!("workbench/views/native/workbench");

mod presentation;
mod sessions;
use presentation::Presentation;
use sessions::Sessions;

use std::collections::HashMap;
use yog_api::sync::{LazyLock, Mutex};

use yog_api::Schema;
use yog_api::{BlockPos, EventPhase, Registry};
use yog_kit::prelude::*;
use yog_script_native::YsBoardScreenSession;

use crate::chip::{Blueprint, ChipMeta};
use crate::content::Items;
use crate::content::Tier;
use crate::designs;
use crate::editor;
use crate::res::{Colors, Strings};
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
/// Where a vial is full: a million, on a log scale.
const VIAL_FULL_LOG10: f32 = 6.0;
/// Inner height of a vial: an 18px slot minus its 1px border.
const VIAL_HEIGHT: f32 = 16.0;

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

// ── The screen's view model ──────────────────────────────────────────────────

/// One line of the fabrication cost.
pub struct CostRow {
    pub text: String,
    pub color: u32,
}

pub struct WorkbenchVm {
    generation: YsBoardScreenSession,
    /// The open workbench, as the server last described it.
    state: Option<BenchState>,
    presentation: Option<Presentation>,
    /// A new design's name, tier and what it starts as (an index into
    /// [`designs::all`], past the empty one).
    name: String,
    tier: Option<Tier>,
    template: usize,
}

impl Default for WorkbenchVm {
    fn default() -> Self {
        Self {
            generation: YsBoardScreenSession::new(),
            state: None,
            presentation: None,
            name: String::new(),
            tier: None,
            template: 0,
        }
    }
}

impl ViewModel for WorkbenchVm {
    fn on_open(&mut self, _cx: &mut Cx<'_, Self>) {
        self.reset();
        let generation = self.generation.ys_Open();
        yog_api::event::net::send_to_server(
            BIND_CHANNEL,
            &yog_api::yog_data::to_bytes(&generation),
        );
    }

    fn on_close(&mut self, _cx: &mut Cx<'_, Self>) {
        self.generation.ys_Close();
        self.reset();
    }
}

impl WorkbenchVm {
    fn reset(&mut self) {
        self.state = None;
        self.presentation = None;
        self.name.clear();
        self.tier = None;
        self.template = 0;
    }

    /// The server's latest word on the open workbench.
    pub fn apply(&mut self, state: BenchState) {
        if state.session == 0
            || !self.generation.ys_Matches(state.generation)
            || self
                .state
                .as_ref()
                .is_some_and(|previous| previous.session != state.session)
        {
            return;
        }
        if self
            .state
            .as_ref()
            .is_none_or(|previous| previous.session != state.session)
        {
            self.name.clear();
            self.tier = None;
            self.template = 0;
        }
        self.presentation = Presentation::project(&state);
        self.state = Some(state);
    }

    fn stored(&self, r: Resource) -> u64 {
        self.state.as_ref().map_or(0, |s| s.stored[r.index()])
    }
    fn design(&self) -> Option<(&str, Tier, usize, usize, &Amounts)> {
        match &self.state.as_ref()?.blueprint {
            BlueprintView::Design {
                name,
                tier,
                ports,
                blocks,
                cost,
            } => Some((name, *tier, *ports, *blocks, cost)),
            _ => None,
        }
    }

    pub fn amount(&self, r: Resource) -> String {
        self.presentation
            .as_ref()
            .map_or_else(|| r.shown(self.stored(r)), |p| p.material(r).stored.clone())
    }
    /// Fill height of `r`'s vial — log scale, full at a million.
    pub fn vial(&self, r: Resource) -> f32 {
        if let Some(p) = &self.presentation {
            return p.material(r).vial;
        }
        let n = (self.stored(r) / r.unit().max(1)) as f32;
        VIAL_HEIGHT * ((n + 1.0).log10() / VIAL_FULL_LOG10).min(1.0)
    }
    pub fn resource_tooltip(&self, r: Resource) -> String {
        let inputs: Vec<String> = r
            .inputs()
            .iter()
            .map(|(id, units)| {
                // A tag: its name (Iron Nuggets).
                let name = match id.strip_prefix('#') {
                    Some(tag) => yog_api::tag_name(yog_api::yog_ids::kind::ITEM, tag),
                    None => crate::resources::item_name(id),
                };
                match units {
                    1 => name,
                    n => format!("{name} ×{n}"),
                }
            })
            .collect();
        Strings::screen_workbench_resource_tooltip(r.name(), self.stored(r), inputs.join(", "))
    }

    pub fn no_blueprint(&self) -> bool {
        self.state
            .as_ref()
            .is_none_or(|s| s.blueprint == BlueprintView::None)
    }
    pub fn blank(&self) -> bool {
        self.state
            .as_ref()
            .is_some_and(|s| s.blueprint == BlueprintView::Blank)
    }
    pub fn has_design(&self) -> bool {
        self.design().is_some()
    }
    pub fn design_name(&self) -> String {
        self.design().map(|d| d.0.to_string()).unwrap_or_default()
    }
    pub fn design_tier(&self) -> String {
        self.design()
            .map(|(_, tier, ports, blocks, _)| {
                Strings::screen_workbench_design_tier(tier.name(), ports, blocks)
            })
            .unwrap_or_default()
    }
    pub fn cost_rows(&self) -> Vec<CostRow> {
        let Some((.., cost)) = self.design() else {
            return Vec::new();
        };
        let rows: Vec<CostRow> = Resource::ALL
            .into_iter()
            .filter(|r| cost[r.index()] > 0)
            .map(|r| {
                let (need, have) = (cost[r.index()], self.stored(r));
                let (required, stored, met) = self.presentation.as_ref().map_or_else(
                    || (r.shown(need), r.shown(have), have >= need),
                    |p| {
                        let row = p.material(r);
                        (row.required.clone(), row.stored.clone(), row.cost_met)
                    },
                );
                CostRow {
                    text: Strings::screen_workbench_cost_row(r.name(), required, stored),
                    color: if met {
                        Colors::WORKBENCH_COST_MET
                    } else {
                        Colors::WORKBENCH_COST_SHORT
                    },
                }
            })
            .collect();
        if rows.is_empty() {
            return vec![CostRow {
                text: Strings::screen_workbench_free(),
                color: Colors::WORKBENCH_COST_MET,
            }];
        }
        rows
    }

    fn tier(&self) -> Tier {
        self.tier.unwrap_or(Tier::ALL[0])
    }
    pub fn tier_text(&self) -> String {
        Strings::screen_workbench_tier(self.tier().name())
    }
    pub fn next_tier(&mut self) {
        let i = Tier::ALL
            .iter()
            .position(|t| *t == self.tier())
            .unwrap_or(0);
        self.tier = Some(Tier::ALL[(i + 1) % Tier::ALL.len()]);
    }
    /// The ready-made design picked, if any.
    fn template(&self) -> Option<String> {
        self.template
            .checked_sub(1)
            .and_then(|i| designs::all().get(i).map(|d| d.name.clone()))
    }
    pub fn template_text(&self) -> String {
        Strings::screen_workbench_template(
            self.template()
                .unwrap_or_else(Strings::screen_workbench_template_empty),
        )
    }
    pub fn next_template(&mut self) {
        self.template = (self.template + 1) % (designs::all().len() + 1);
    }
    pub fn can_create(&self) -> bool {
        self.blank() && (!self.name.trim().is_empty() || self.template > 0)
    }
    pub fn can_fabricate(&self) -> bool {
        if let Some(p) = &self.presentation {
            return p.can_fabricate;
        }
        let Some(state) = &self.state else {
            return false;
        };
        let Some((.., cost)) = self.design() else {
            return false;
        };
        state.chip_free
            && Resource::ALL
                .iter()
                .all(|r| state.stored[r.index()] >= cost[r.index()])
    }

    pub fn create(&mut self) {
        if !self.can_create() {
            return;
        }
        if let Some(s) = &self.state {
            let design = self.template();
            // Unnamed, it's called what it starts as.
            let name = Some(self.name.trim().to_string())
                .filter(|n| !n.is_empty())
                .or(design.clone())
                .unwrap_or_default();
            send(
                s.session,
                s.generation,
                Request::Create {
                    bench: s.bench.clone(),
                    name,
                    tier: self.tier(),
                    design,
                },
            );
            self.name.clear();
        }
    }
    pub fn edit(&mut self) {
        if !self.has_design() {
            return;
        }
        if let Some(s) = &self.state {
            send(
                s.session,
                s.generation,
                Request::Edit {
                    bench: s.bench.clone(),
                },
            );
        }
    }
    pub fn fabricate(&mut self) {
        if !self.can_fabricate() {
            return;
        }
        if let Some(s) = &self.state {
            send(
                s.session,
                s.generation,
                Request::Fabricate {
                    bench: s.bench.clone(),
                },
            );
        }
    }
}

/// The game's name of item or block `id`.
fn send(session: u64, generation: u64, request: Request) {
    let bytes = yog_api::yog_data::to_bytes(&SessionRequest {
        session,
        generation,
        request,
    });
    yog_api::event::net::send_to_server(REQUEST_CHANNEL, &bytes);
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
            screen.update(move |vm| vm.apply(state));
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
    fn blank_blueprint_then_design() {
        let mut h = yog_kit::testing::TestHost::<View>::new(WorkbenchVm::default());
        h.open();
        assert!(!h.widget(ids::FABRICATE).unwrap().enabled);

        let blank = state([0; 6], BlueprintView::Blank);
        h.handle().update(move |vm| vm.apply(blank));
        h.frame();
        h.type_into(ids::NAME, "Adder");
        assert!(h.vm().can_create());

        let cost = [3, 0, 0, 0, 0, 1];
        h.vm_mut().apply(state(
            [5, 0, 0, 0, 0, 0],
            BlueprintView::Design {
                name: "Adder".into(),
                tier: Tier::ALL[0],
                ports: 2,
                blocks: 4,
                cost,
            },
        ));
        assert!(!h.vm().can_fabricate(), "no stone stored");
        h.vm_mut().apply(state(
            [5, 0, 0, 0, 0, 1],
            BlueprintView::Design {
                name: "Adder".into(),
                tier: Tier::ALL[0],
                ports: 2,
                blocks: 4,
                cost,
            },
        ));
        assert!(h.vm().can_fabricate());
        assert_eq!(h.vm().cost_rows().len(), 2);
    }

    #[test]
    fn client_draft_tracks_session_not_coordinates() {
        let mut h = yog_kit::testing::TestHost::<View>::new(WorkbenchVm::default());
        h.open();
        let initial = state([0; 6], BlueprintView::Blank);
        h.vm_mut().apply(initial.clone());
        h.vm_mut().name = "Adder".into();
        h.vm_mut().next_tier();
        h.vm_mut().next_template();
        h.vm_mut().apply(initial.clone());
        assert_eq!(h.vm().name, "Adder");
        assert_eq!(h.vm().tier(), Tier::ALL[1]);
        h.vm_mut().apply(BenchState {
            session: 2,
            ..initial.clone()
        });
        assert_eq!(h.vm().name, "Adder");
        h.close();
        h.vm_mut().apply(initial.clone());
        assert!(h.vm().state.is_none());
        h.open();
        h.vm_mut().apply(initial.clone());
        assert!(h.vm().state.is_none());
        h.vm_mut().apply(BenchState {
            session: 1,
            generation: 2,
            ..initial.clone()
        });
        assert!(h.vm().name.is_empty());
        assert_eq!(h.vm().tier(), Tier::ALL[0]);
        assert_eq!(h.vm().template, 0);
        h.vm_mut().name = "New draft".into();
        h.vm_mut().apply(initial);
        assert_eq!(h.vm().name, "New draft");
        assert_eq!(h.vm().state.as_ref().unwrap().generation, 2);
        h.close();
        assert!(h.vm().state.is_none());
        assert!(!h.vm().can_create());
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

    #[test]
    fn vials_fill_on_a_log_scale() {
        let mut vm = WorkbenchVm::default();
        assert_eq!(vm.generation.ys_Open(), 1);
        // Iron and gold count nuggets: 9 ingots, 999 999 ingots.
        vm.apply(state(
            [0, 81, 8_999_991, 0, 0, 5_000_000],
            BlueprintView::None,
        ));
        assert_eq!(vm.vial(Resource::Redstone), 0.0);
        assert!(vm.vial(Resource::Iron) > 0.0 && vm.vial(Resource::Iron) < VIAL_HEIGHT / 2.0);
        assert!((vm.vial(Resource::Gold) - VIAL_HEIGHT).abs() < 0.01);
        assert_eq!(vm.vial(Resource::Stone), VIAL_HEIGHT);
        assert_eq!(vm.amount(Resource::Stone), "5m");
        assert_eq!(vm.amount(Resource::Iron), "9");
        assert_eq!(
            (
                Resource::Iron.shown(21),
                Resource::Iron.shown(5),
                Resource::Redstone.shown(21)
            ),
            ("2.3".into(), "0.5".into(), "21".into()),
            "an ingot is 9 nuggets"
        );
    }
}
