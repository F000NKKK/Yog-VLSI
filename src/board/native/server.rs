//! The server side: every ALU's board, kept, ticked, saved and shown to
//! whoever has its screen open.

use super::{
    AluId, Board, BoardFrame, BoardView, Node, Pin, Request, Saved, Wire, REQUEST_CHANNEL, SIDES,
    VIEW_CHANNEL,
};
use crate::cables;
use crate::content::Tier;
use crate::vm::NestedPin;
use std::collections::HashMap;
use yog_api::sync::{LazyLock, Mutex};
use yog_api::{BlockPos, EventPhase, Registry};
use yog_script_native::{YsBoardBusTopology, YsBoardScreenSession, YsBoardTickSchedule};

pub(super) static BOARDS: LazyLock<Mutex<HashMap<AluId, Board>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn side_index(name: &str) -> Option<u8> {
    SIDES.iter().position(|s| *s == name).map(|i| i as u8)
}

/// A board pin as a nested ALU's (`None` for a bus: no cables inside a chip).
pub(super) fn nested_pin(pin: &Pin) -> Option<NestedPin> {
    Some(match pin.node {
        Node::In => NestedPin::In(side_index(&pin.name)?),
        Node::Out => NestedPin::Out(side_index(&pin.name)?),
        Node::Chip(slot) => NestedPin::Chip {
            slot,
            label: pin.name.clone(),
        },
        // A bus pin is its channel's number, from 1.
        Node::Bus(side) => NestedPin::Bus {
            side,
            channel: u16::try_from(YsBoardBusTopology::ys_NestedIndex(i32::from(
                pin.name.parse::<u16>().ok()?,
            )))
            .ok()?,
        },
    })
}

/// The wires of the ALU at `alu`, as an ALU inside a chip keeps them (a
/// design is saved with it in it).
pub fn nested_wires(alu: &AluId) -> Vec<(NestedPin, NestedPin)> {
    BOARDS
        .lock()
        .get(alu)
        .map(|b| {
            b.saved
                .wires
                .iter()
                .filter_map(|w| Some((nested_pin(&w.from)?, nested_pin(&w.to)?)))
                .collect()
        })
        .unwrap_or_default()
}

/// Gives the ALU at `alu` the board `wires` (a design with an ALU in it
/// opened in the editor).
pub fn restore(alu: AluId, tier: Tier, wires: &[(NestedPin, NestedPin)]) {
    let pin = |p: &NestedPin| match p {
        NestedPin::In(i) => Pin::new(Node::In, SIDES[*i as usize % 6]),
        NestedPin::Out(i) => Pin::new(Node::Out, SIDES[*i as usize % 6]),
        NestedPin::Chip { slot, label } => Pin::new(Node::Chip(*slot), label.as_str()),
        NestedPin::Bus { side, channel } => Pin::new(Node::Bus(*side), (channel + 1).to_string()),
    };
    let mut board = Board::new(tier);
    board.saved.wires = wires
        .iter()
        .map(|(f, t)| Wire {
            from: pin(f),
            to: pin(t),
        })
        .collect();
    BOARDS.lock().insert(alu, board);
}

/// Forgets the boards of the ALUs inside `lo`..`hi` of `dimension` (an
/// editor field going).
pub fn forget_in(dimension: &str, lo: BlockPos, hi: BlockPos) {
    BOARDS.lock().retain(|a, _| {
        !(a.dimension == dimension
            && (lo.x..=hi.x).contains(&a.x)
            && (lo.y..=hi.y).contains(&a.y)
            && (lo.z..=hi.z).contains(&a.z))
    });
}
/// Who has which ALU open, and what they were last sent.
pub(super) struct Watching {
    alu: AluId,
    session: YsBoardScreenSession,
    last: Option<BoardView>,
}

impl Watching {
    fn new(alu: AluId) -> Self {
        Self {
            alu,
            session: YsBoardScreenSession::new(),
            last: None,
        }
    }

    fn watch(&mut self, session: u64) {
        self.session.ys_Watch(session);
        self.last = None;
    }

    fn frame(&mut self, view: BoardView) -> Option<BoardFrame> {
        let session = self
            .session
            .ys_Frame(|| self.last.as_ref() == Some(&view))?;
        self.last = Some(view.clone());
        Some(BoardFrame { session, view })
    }
}
pub(super) static WATCHERS: LazyLock<Mutex<HashMap<String, Watching>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub(super) static TICKS: Mutex<u64> = Mutex::new(0);

pub fn tick() {
    let n = {
        let mut t = TICKS.lock();
        *t += 1;
        *t
    };
    let schedule = YsBoardTickSchedule::new();
    let names = if schedule.ys_SyncDue(n) {
        Some(cables::port_names())
    } else {
        None
    };
    let cables_changed = cables::cables_changed();
    {
        let mut boards = BOARDS.lock();
        // Each a share of what's left of the tick's budget, starting each
        // tick one further along: no ALU always last.
        let started = std::time::Instant::now();
        let mut order: Vec<_> = boards.iter_mut().collect();
        schedule.ys_Run(
            n,
            order.len() as i64,
            || started.elapsed().as_nanos().min(i64::MAX as u128) as i64,
            |index, share| {
                let (alu, board) = &mut order[index as usize];
                if names.is_some() || cables_changed || !board.cables_known {
                    board.sync_cables(alu);
                }
                if let Some(names) = &names {
                    board.sync_chips(alu);
                    board.side_names = SIDES
                        .iter()
                        .filter_map(|&side| {
                            Some((side.to_string(), cables::side_port_name(alu, side, names)?))
                        })
                        .collect();
                }
                board.tick(
                    alu,
                    std::time::Instant::now() + std::time::Duration::from_nanos(share as u64),
                );
            },
        );
    }
    if schedule.ys_SendDue(n) {
        send_views();
    }
}

pub(super) fn send_views() {
    let boards = BOARDS.lock();
    let mut watchers = WATCHERS.lock();
    for (player, watching) in watchers.iter_mut() {
        send_view(player, &boards, watching);
    }
}

fn send_view(player: &str, boards: &HashMap<AluId, Board>, watching: &mut Watching) {
    if !watching.session.ys_IsOpen() {
        return;
    }
    let Some(board) = boards.get(&watching.alu) else {
        return;
    };
    if let Some(frame) = watching.frame(board.view(&watching.alu)) {
        let bytes = yog_api::yog_data::to_bytes(&frame);
        yog_api::event::net::send_to_player(player, VIEW_CHANNEL, &bytes);
    }
}

/// Acknowledges the opening immediately rather than waiting for the next tick.
fn watch(player: &str, session: u64) {
    let boards = BOARDS.lock();
    if let Some(watching) = WATCHERS.lock().get_mut(player) {
        watching.watch(session);
        send_view(player, &boards, watching);
    }
}

fn unwatch(player: &str, session: u64) {
    let mut watchers = WATCHERS.lock();
    if watchers
        .get(player)
        .is_some_and(|w| w.session.ys_Matches(session))
    {
        watchers.remove(player);
    }
}

fn change_board(player: &str, request: Request) {
    let Some(alu) = request.alu().cloned() else {
        return;
    };
    let mut boards = BOARDS.lock();
    let mut watchers = WATCHERS.lock();
    let Some(watching) = watchers
        .get_mut(player)
        .filter(|w| w.alu == alu && w.session.ys_IsOpen())
    else {
        return;
    };
    if let Some(board) = boards.get_mut(&alu) {
        if let Err(error) = board.apply(request) {
            yog_api::event::chat::actionbar(player, &error);
        }
        // Also echo a rejected edit, so the optimistic local view is restored.
        watching.last = None;
        send_view(player, &boards, watching);
    }
}

/// Where it's kept in the world store.
pub(super) const STORE_KEY: &str = "boards";

pub fn load() {
    let saved: Vec<(AluId, Saved)> = crate::saved::load(STORE_KEY);
    let mut boards = BOARDS.lock();
    boards.clear();
    for (alu, saved) in saved {
        let mut board = Board::new(saved.tier);
        board.saved = saved;
        board.sync_chips(&alu);
        boards.insert(alu, board);
    }
}

pub fn save() {
    let saved: Vec<(AluId, Saved)> = BOARDS
        .lock()
        .iter()
        .map(|(k, b)| (k.clone(), b.saved.clone()))
        .collect();
    crate::saved::save(STORE_KEY, &saved);
}

#[yog_api::script_export(BoardHost)]
pub fn setup(registry: &mut Registry) {
    // Opening an ALU: it gets a board (if new) and the player watches it.
    registry.on::<yog_api::event::block::Use, _>(|e, cx| -> bool {
        let phase = cx.phase();
        let Some(tier) = Tier::from_alu(&e.block_id) else {
            return true;
        };
        if phase != EventPhase::Pre {
            return true;
        }
        let alu = AluId {
            dimension: e.dimension.clone(),
            x: e.pos.x,
            y: e.pos.y,
            z: e.pos.z,
        };
        {
            let mut boards = BOARDS.lock();
            let board = boards
                .entry(alu.clone())
                .or_insert_with(|| Board::new(tier));
            board.saved.tier = tier;
            board.sync_chips(&alu);
        }
        WATCHERS
            .lock()
            .insert(e.player_name.clone(), Watching::new(alu));
        true // its inventory opens
    });

    registry.on::<yog_api::event::block::Break, _>(|e, cx| {
        let phase = cx.phase();
        if phase == EventPhase::Post && Tier::from_alu(&e.block_id).is_some() {
            let alu = AluId {
                dimension: e.dimension.clone(),
                x: e.pos.x,
                y: e.pos.y,
                z: e.pos.z,
            };
            BOARDS.lock().remove(&alu);
        }
        true
    });

    registry.on_packet(REQUEST_CHANNEL, |ev| {
        let Ok(request) = yog_api::yog_data::read_bytes::<Request>(&ev.payload) else {
            return;
        };
        match request {
            Request::Watch { session } => watch(&ev.player, session),
            Request::Unwatch { session } => unwatch(&ev.player, session),
            request => change_board(&ev.player, request),
        }
    });
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
