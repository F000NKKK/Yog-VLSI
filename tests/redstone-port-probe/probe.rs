// Exercise the generated VLSI methods through the real SDK's packed bus.
// No game or world state is involved.
use std::{ffi::c_void, ptr, sync::Mutex};
mod display_audience;
mod display_bus;
mod display_placement;
mod editor_interior;
mod editor_placement;
mod editor_skin;
mod named_port;
use yog_abi::{
    ABI_VERSION, YogApi, YogBus, YogBytes, YogGfxApi, YogHandlerFn, YogReply, YogStatus, YogStr,
    status,
};
use yog_api::event::block::{RedstonePower, SetRedstoneOutput, SetState, State};
use yog_api::event::chat::Actionbar;
use yog_api::event::entity::{Nbt, SetNbt};
use yog_api::event::player::{GiveItem, Info};
use yog_api::event::world::{FillRegion, ScanRegion, SetBlock};
use yog_api::{BlockPos, Message, PlayerInfo, Registry, Schema, Service};
use yog_script_native::{
    ys_CableIndex, ys_ClearChannel, ys_ClearInput, ys_ConfigurePort, ys_IsPort, ys_ReadInput,
    ys_RefreshAround, ys_TickPortInput, ys_TickPortOutput, ys_UpdateInput, ys_WriteOutput,
};

#[derive(Debug, PartialEq, Eq)]
enum Call {
    Read(String, BlockPos),
    Write(String, BlockPos, i32),
    State(String, BlockPos),
    ScanRegion(String, BlockPos, BlockPos, Vec<u8>),
    FillRegion(String, BlockPos, BlockPos, String, Vec<u8>),
    SetState(String, BlockPos, String, Vec<u8>),
    SetBlock(String, BlockPos, String, Vec<u8>),
    EditorWarning(String),
    EditorCapture(BlockPos, BlockPos, String),
    ForgetEditorPort(BlockPos),
    RestoreEditorItems(BlockPos),
    RestoreEditorPort(BlockPos),
    PipeRefresh(String, BlockPos, Vec<u8>),
    PipeNetwork(String, String, BlockPos, Vec<u8>),
    PipeLevel(String, String, BlockPos, u8, Vec<u8>),
    PipeEmit(String, String, BlockPos, u8, u8, Vec<u8>),
    PlayerRead(String),
    Online(Vec<u8>),
    BroadcastToPlayers(String, Vec<u8>, Vec<u8>),
    EntityInfoRead(String, Vec<u8>),
    Viewer(String, String, [u64; 3]),
    GiveItem(String, String, u32, Vec<u8>),
    Actionbar(String, String, Vec<u8>),
    EntityRead(String),
    EntityWrite(String, String),
    ReplacePort,
    DisplayRegister(u8, u8, bool),
}
#[derive(Schema)]
#[data(crate = "::yog_api::yog_data")]
struct LevelRequest {
    capability: String,
    pos: yog_pipes::PipePos,
    channel: u8,
}

#[derive(Schema)]
#[data(crate = "::yog_api::yog_data")]
struct EmitRequest {
    capability: String,
    pos: yog_pipes::PipePos,
    channel: u8,
    level: u8,
}
static CALLS: Mutex<Vec<Call>> = Mutex::new(Vec::new());
static ATOMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn address(name: &str) -> u32 {
    let mut atoms = ATOMS.lock().unwrap();
    if let Some(i) = atoms.iter().position(|a| a == name) {
        return 8000 + i as u32;
    }
    let id = 8000 + atoms.len() as u32;
    atoms.push(name.into());
    id
}
unsafe extern "C" fn atom(_: *mut c_void, name: YogStr) -> u32 {
    address(unsafe { name.as_str() })
}
unsafe extern "C" fn atom_name(_: *mut c_void, id: u32) -> YogStr {
    let atoms = ATOMS.lock().unwrap();
    // Interned strings remain immutable and are never removed.
    id.checked_sub(8000)
        .and_then(|i| atoms.get(i as usize))
        .map_or(YogStr::EMPTY, |s| YogStr::from_str(s))
}
unsafe extern "C" fn call(
    _: *mut c_void,
    id: u32,
    bytes: YogBytes,
    reply: *const YogReply,
) -> YogStatus {
    let bytes = unsafe { bytes.as_slice() };
    let frame = if id == address(RedstonePower::ADDRESS) {
        let Some(r) = RedstonePower::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let frame = match r.dim.as_str() {
            "test:live" => Some(15u8).to_bytes(),
            "test:high" => Some(255u8).to_bytes(),
            "玩家🌍" => Some(128u8).to_bytes(),
            "test:zero" => Some(0u8).to_bytes(),
            "test:missing" => None::<u8>.to_bytes(),
            "test:bad" => vec![255],
            _ => Vec::new(),
        };
        CALLS.lock().unwrap().push(Call::Read(r.dim, r.pos));
        if frame.is_empty() {
            return status::NO_HANDLER;
        }
        frame
    } else if id == address(State::ADDRESS) {
        let Some(r) = State::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let frame = if r.dim.starts_with("around:") {
            around_state_reply(&r.dim, r.pos)
        } else {
            state_reply(&r.dim)
        };
        CALLS.lock().unwrap().push(Call::State(r.dim, r.pos));
        if frame.is_empty() {
            return status::NO_HANDLER;
        }
        frame
    } else if id == address(ScanRegion::ADDRESS) {
        let Some(r) = ScanRegion::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        CALLS.lock().unwrap().push(Call::ScanRegion(
            r.dim.clone(),
            r.from,
            r.to,
            bytes.to_vec(),
        ));
        match r.dim.as_str() {
            "placement:missing" => return status::NO_HANDLER,
            "placement:malformed" => vec![255],
            dim if dim.starts_with("interior:missing:") => return status::NO_HANDLER,
            dim if dim.starts_with("interior:malformed:") => vec![255],
            dim if dim.starts_with("interior:") => editor_interior::reply(),
            _ => display_placement::reply(),
        }
    } else if id == address(FillRegion::ADDRESS) {
        let Some(r) = FillRegion::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let dim = r.dim.clone();
        CALLS.lock().unwrap().push(Call::FillRegion(
            r.dim,
            r.from,
            r.to,
            r.state,
            bytes.to_vec(),
        ));
        match dim.as_str() {
            "effects:missing" => return status::NO_HANDLER,
            "effects:malformed" => vec![255],
            "effects:refused" => None::<u32>.to_bytes(),
            _ => Some(1u32).to_bytes(),
        }
    } else if id == address(SetState::ADDRESS) {
        let Some(r) = SetState::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let dim = r.dim.clone();
        CALLS
            .lock()
            .unwrap()
            .push(Call::SetState(r.dim, r.pos, r.state, bytes.to_vec()));
        match dim
            .strip_prefix("effects:")
            .or_else(|| dim.strip_prefix("restore:"))
            .and_then(|tail| tail.split(':').next())
        {
            Some("missing") => return status::NO_HANDLER,
            Some("malformed") => vec![255],
            Some("refused") => false.to_bytes(),
            _ => true.to_bytes(),
        }
    } else if id == address(SetBlock::ADDRESS) {
        let Some(r) = SetBlock::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let dim = r.dim.clone();
        CALLS
            .lock()
            .unwrap()
            .push(Call::SetBlock(r.dim, r.pos, r.block, bytes.to_vec()));
        match dim.split(':').nth(3) {
            Some("missing") => return status::NO_HANDLER,
            Some("malformed") => vec![255],
            Some("refused") => false.to_bytes(),
            _ => true.to_bytes(),
        }
    } else if id == address("yog-pipes:level") {
        let Some(r) = LevelRequest::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let dim = r.pos.dim.clone();
        CALLS.lock().unwrap().push(Call::PipeLevel(
            dim.clone(),
            r.capability,
            BlockPos::new(r.pos.x, r.pos.y, r.pos.z),
            r.channel,
            bytes.to_vec(),
        ));
        match dim.as_str() {
            value if value.starts_with("display:") => {
                Ok::<u8, String>(display_bus::pattern(value, r.channel)).to_bytes()
            }
            "test:live" => Ok::<u8, String>(r.channel).to_bytes(),
            "test:high" => Ok::<u8, String>(255).to_bytes(),
            "玩家🌍" => Ok::<u8, String>(128).to_bytes(),
            "test:zero" => Ok::<u8, String>(0).to_bytes(),
            "test:error" => Err::<u8, String>("business failure".into()).to_bytes(),
            "test:failed" => return status::FAILED,
            "test:bad" | "test:malformed" => vec![255],
            _ => return status::NO_HANDLER,
        }
    } else if id == address("yog-pipes:emit") {
        let Some(r) = EmitRequest::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let dim = r.pos.dim.clone();
        CALLS.lock().unwrap().push(Call::PipeEmit(
            dim.clone(),
            r.capability,
            BlockPos::new(r.pos.x, r.pos.y, r.pos.z),
            r.channel,
            r.level,
            bytes.to_vec(),
        ));
        match dim.as_str() {
            value if value.starts_with("display:") => Ok::<(), String>(()).to_bytes(),
            "test:live" | "test:high" | "test:zero" | "玩家🌍" => {
                Ok::<(), String>(()).to_bytes()
            }
            "test:error" => Err::<(), String>("business failure".into()).to_bytes(),
            "test:failed" => return status::FAILED,
            "test:bad" | "test:malformed" => vec![255],
            _ => return status::NO_HANDLER,
        }
    } else if id == address("yog-pipes:network_info") {
        return unsafe { named_port::network_reply(bytes, reply) };
    } else if id == address("yog-pipes:refresh") {
        let Some(p) = yog_pipes::PipePos::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let pos = BlockPos::new(p.x, p.y, p.z);
        CALLS
            .lock()
            .unwrap()
            .push(Call::PipeRefresh(p.dim.clone(), pos, bytes.to_vec()));
        match p.dim.split(':').nth(2) {
            Some("ok") => Ok::<(), String>(()).to_bytes(),
            Some("error") => Err::<(), String>("refresh error".into()).to_bytes(),
            Some("missing") => return status::NO_HANDLER,
            Some("failed") => return status::FAILED,
            Some("malformed") => vec![255],
            _ => return status::BAD_PAYLOAD,
        }
    } else if id == address(yog_api::event::player::Online::ADDRESS) {
        return unsafe { display_audience::online_reply(bytes, reply) };
    } else if id == address(yog_api::event::net::BroadcastToPlayers::ADDRESS) {
        return unsafe { display_audience::broadcast_reply(bytes, reply) };
    } else if id == address(yog_api::event::entity::Info::ADDRESS) {
        return unsafe { display_audience::entity_reply(bytes, reply) };
    } else if id == address(Info::ADDRESS) {
        let Some(r) = Info::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        assert_eq!(r.to_bytes(), bytes);
        let frame = match r.player.as_str() {
            "player:live" => Some("test:live"),
            "player:empty" => Some("test:empty"),
            "player:unicode" => Some("玩家🌍"),
            "player:entity-missing" => Some("test:missing"),
            "player:entity-bad" => Some("test:bad"),
            "player:entity-unavailable" => Some("test:unavailable"),
            "player:missing" => None,
            "player:bad" => {
                CALLS.lock().unwrap().push(Call::PlayerRead(r.player));
                unsafe { YogReply::send(reply, &[255]) };
                return status::OK;
            }
            _ => {
                CALLS.lock().unwrap().push(Call::PlayerRead(r.player));
                return status::NO_HANDLER;
            }
        }
        .map(|uuid| PlayerInfo {
            uuid: uuid.into(),
            gamemode: match r.player.as_str() {
                "player:live" => "creative",
                "player:empty" => "survival",
                "player:unicode" => "冒険",
                "player:entity-missing" => "adventure",
                "player:entity-bad" => "spectator",
                _ => "survival",
            }
            .into(),
            selected_slot: 8,
            xp_level: 1,
            xp_total: 2,
            air: 300,
            may_fly: true,
            flying: false,
        })
        .to_bytes();
        CALLS.lock().unwrap().push(Call::PlayerRead(r.player));
        frame
    } else if id == address(GiveItem::ADDRESS) {
        let Some(r) = GiveItem::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let player = r.player.clone();
        CALLS
            .lock()
            .unwrap()
            .push(Call::GiveItem(r.player, r.item, r.count, bytes.to_vec()));
        match player.as_str() {
            "player:missing" => false.to_bytes(),
            "player:bad" => vec![255],
            "player:unavailable" => return status::NO_HANDLER,
            _ => true.to_bytes(),
        }
    } else if id == address(Actionbar::ADDRESS) {
        let Some(r) = Actionbar::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let player = r.player.clone();
        CALLS
            .lock()
            .unwrap()
            .push(Call::Actionbar(r.player, r.message, bytes.to_vec()));
        match player.as_str() {
            "player:missing" => false.to_bytes(),
            "player:bad" => vec![255],
            "player:unavailable" => return status::NO_HANDLER,
            _ => true.to_bytes(),
        }
    } else if id == address(Nbt::ADDRESS) {
        let Some(r) = Nbt::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let frame = match r.uuid.as_str() {
            "test:live" => {
                Some(r#"{Air:300s,Inventory:[{id:"minecraft:stone"}],Name:"🌍"}"#.to_owned())
                    .to_bytes()
            }
            "test:empty" => Some(String::new()).to_bytes(),
            "玩家🌍" => Some(r#"{Inventory:[],Name:"玩家🌍"}"#.to_owned()).to_bytes(),
            "test:missing" => None::<String>.to_bytes(),
            "test:bad" => vec![255],
            _ => Vec::new(),
        };
        CALLS.lock().unwrap().push(Call::EntityRead(r.uuid));
        if frame.is_empty() {
            return status::NO_HANDLER;
        }
        frame
    } else if id == address(SetNbt::ADDRESS) {
        let Some(r) = SetNbt::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let frame = match r.uuid.as_str() {
            "test:live" => true.to_bytes(),
            "test:missing" | "test:empty" => false.to_bytes(),
            "test:bad" => vec![255],
            _ => Vec::new(),
        };
        CALLS
            .lock()
            .unwrap()
            .push(Call::EntityWrite(r.uuid, r.snbt));
        if frame.is_empty() {
            return status::NO_HANDLER;
        }
        frame
    } else if id == address(SetRedstoneOutput::ADDRESS) {
        let Some(r) = SetRedstoneOutput::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        let success = r.dim == "test:live";
        CALLS
            .lock()
            .unwrap()
            .push(Call::Write(r.dim, r.pos, r.level));
        success.to_bytes()
    } else {
        return status::NO_HANDLER;
    };
    unsafe { YogReply::send(reply, &frame) };
    status::OK
}
unsafe extern "C" fn emit(_: *mut c_void, _: u32, _: YogBytes, _: *const YogReply) -> YogStatus {
    status::OK
}
unsafe extern "C" fn on(_: *mut c_void, _: u32, _: i32, _: *mut c_void, _: YogHandlerFn) {}
unsafe extern "C" fn provide(_: *mut c_void, _: u32, _: *mut c_void, _: YogHandlerFn) -> YogStatus {
    status::OK
}
unsafe extern "C" fn provided(_: *mut c_void, _: u32) -> bool {
    false
}
unsafe extern "C" fn gfx() -> *const YogGfxApi {
    ptr::null()
}
static BUS: YogBus = YogBus {
    abi_version: ABI_VERSION,
    size: size_of::<YogBus>() as u32,
    ctx: ptr::null_mut(),
    resolve: atom,
    call,
    emit,
    on,
    provide,
    provided,
    atom,
    atom_name,
};
static API: YogApi = YogApi {
    abi_version: ABI_VERSION,
    size: size_of::<YogApi>() as u32,
    bus: &BUS,
    gfx,
};

const PORT: &str = "yog-vlsi:redstone_port";
const ANALOG: &str = "yog-vlsi:analog_cable";
const DIGITAL: &str = "yog-vlsi:digital_cable";

fn state_reply(dim: &str) -> Vec<u8> {
    let state = match dim {
        "test:port" => Some(PORT),
        "test:port-props" => Some("yog-vlsi:redstone_port[power=0]"),
        "test:port-suffix" => Some("yog-vlsi:redstone_port_extra"),
        "test:analog" => Some(ANALOG),
        "test:analog-props" => Some("yog-vlsi:analog_cable[connected=true]"),
        "test:analog-suffix" => Some("yog-vlsi:analog_cable_extra[connected=true]"),
        "test:digital" => Some(DIGITAL),
        "test:digital-props" => Some("yog-vlsi:digital_cable[up=true][malformed]"),
        "test:digital-suffix" => Some("yog-vlsi:digital_cable_extra"),
        "test:wrong" => Some("minecraft:stone"),
        "test:empty" => Some(""),
        "test:leading-bracket" => Some("[yog-vlsi:analog_cable]"),
        "test:unicode" => Some("μ🌍:wire[属性=値]"),
        "test:unicode-suffix" => Some("μ🌍:wire-extra"),
        "test:missing" => None,
        "test:bad" => return vec![255],
        _ => return Vec::new(),
    };
    state.map(str::to_owned).to_bytes()
}

const AROUND_BASE: BlockPos = BlockPos {
    x: -16,
    y: 95,
    z: 31,
};
const AROUND_DELTAS: [(i32, i32, i32); 6] = [
    (0, 0, -1),
    (0, 0, 1),
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
];

fn around_state_reply(dim: &str, pos: BlockPos) -> Vec<u8> {
    let mask: u8 = dim.split(':').nth(1).unwrap().parse().unwrap();
    let delta = (
        pos.x - AROUND_BASE.x,
        pos.y - AROUND_BASE.y,
        pos.z - AROUND_BASE.z,
    );
    let face = AROUND_DELTAS
        .iter()
        .position(|v| *v == delta)
        .expect("adjacent face");
    if mask & (1 << face) != 0 {
        return Some(
            if face % 2 == 0 {
                "yog-vlsi:analog_cable[connected=true]"
            } else {
                "yog-vlsi:digital_cable[up=true]"
            }
            .to_string(),
        )
        .to_bytes();
    }
    match face {
        0 => Some("minecraft:stone".to_string()).to_bytes(),
        1 => Some("yog-vlsi:analog_cable_extra".to_string()).to_bytes(),
        2 => Some("yog-vlsi:redstone_port".to_string()).to_bytes(),
        3 => None::<String>.to_bytes(),
        4 => vec![255],
        _ => Vec::new(),
    }
}

fn around_cases() {
    let mut cases = 0;
    for mask in 0u8..64 {
        for outcome in ["ok", "error", "missing", "failed", "malformed"] {
            let dim = format!("around:{mask}:{outcome}");
            let refresh = |p: BlockPos| {
                let _ = yog_pipes::refresh(yog_pipes::PipePos {
                    dim: dim.clone(),
                    x: p.x,
                    y: p.y,
                    z: p.z,
                });
            };
            refresh(AROUND_BASE);
            for (dx, dy, dz) in AROUND_DELTAS {
                let at = BlockPos::new(AROUND_BASE.x + dx, AROUND_BASE.y + dy, AROUND_BASE.z + dz);
                let state = yog_api::event::block::state(&dim, at);
                if state
                    .as_deref()
                    .is_some_and(|s| matches!(s.split('[').next(), Some(ANALOG | DIGITAL)))
                {
                    refresh(at);
                }
            }
            let old = drain();
            assert_eq!(old.len(), 7 + mask.count_ones() as usize);
            ys_RefreshAround(&dim, AROUND_BASE, ANALOG, DIGITAL);
            assert_eq!(drain(), old, "{dim}");
            cases += 1;
        }
    }
    assert_eq!(cases, 320);
    println!(
        "PASS {cases} actual generated YS / published Rust Pipes refresh-around cases, exact center-first, ordered world queries, every neighbor mask, transport failures."
    );
}

fn state_cases(p: BlockPos) {
    let mut cases = 0;
    for dim in [
        "test:port",
        "test:port-props",
        "test:port-suffix",
        "test:analog",
        "test:analog-props",
        "test:analog-suffix",
        "test:digital",
        "test:digital-props",
        "test:digital-suffix",
        "test:wrong",
        "test:empty",
        "test:leading-bracket",
        "test:unicode",
        "test:unicode-suffix",
        "test:missing",
        "test:bad",
        "test:unavailable",
    ] {
        for prefix in [PORT, "μ🌍:wire", ""] {
            let previous =
                yog_api::event::block::state(dim, p).is_some_and(|s| s.starts_with(prefix));
            assert_eq!(drain(), vec![Call::State(dim.into(), p)]);
            assert_eq!(ys_IsPort(dim, p, prefix), previous);
            assert_eq!(drain(), vec![Call::State(dim.into(), p)]);
            cases += 1;
        }
        for choices in [
            [ANALOG, DIGITAL],
            [DIGITAL, ANALOG],
            ["μ🌍:wire", ""],
            [ANALOG, ANALOG],
        ] {
            let previous = yog_api::event::block::state(dim, p)
                .and_then(|state| {
                    choices
                        .iter()
                        .position(|id| state.split('[').next() == Some(*id))
                })
                .map_or(-1, |index| index as i32);
            assert_eq!(drain(), vec![Call::State(dim.into(), p)]);
            assert_eq!(ys_CableIndex(dim, p, choices[0], choices[1]), previous);
            assert_eq!(drain(), vec![Call::State(dim.into(), p)]);
            cases += 1;
        }
    }
    println!(
        "PASS {cases} state-query cases: exact historical prefixes/IDs, Unicode, empty and missing state, one SDK call"
    );
}

fn routing_cases() {
    // All values accepted by the persisted Rust schema, including an old
    // out-of-range channel; pure generated routing must not touch the bus.
    for channel in 0..=u16::MAX {
        let link = yog_script_native::YsRedstonePortLink::new(i32::from(channel));
        assert_eq!(link.ys_Digital(), channel != 0);
        let expected = if channel == 0 {
            0
        } else {
            i32::from(channel.min(256) - 1)
        };
        assert_eq!(link.ys_Index(256, 0), expected);
    }
    for level in 0..=u8::MAX {
        assert_eq!(yog_script_native::ys_SignalLevel(level), level.min(15));
    }
    for (side, expected) in [
        ("N", (0, 0, -1)),
        ("S", (0, 0, 1)),
        ("E", (1, 0, 0)),
        ("W", (-1, 0, 0)),
        ("U", (0, 1, 0)),
        ("D", (0, -1, 0)),
        ("", (0, -1, 0)),
        ("n", (0, -1, 0)),
        ("North", (0, -1, 0)),
        (" N", (0, -1, 0)),
        ("🌍", (0, -1, 0)),
    ] {
        let offset =
            yog_script_native::YsCableFaceOffset::new(yog_script_native::ys_SideIndex(side));
        assert_eq!((offset.ys_X(), offset.ys_Y(), offset.ys_Z()), expected);
    }
    assert!(drain().is_empty());
    println!("PASS 65536 port links, 256 signal levels and 11 face offsets; zero SDK calls");
}

fn drain() -> Vec<Call> {
    std::mem::take(&mut *CALLS.lock().unwrap())
}
fn editor_data_cases() {
    use yog_script_native::{ys_ReadEditorEntityData, ys_WriteEditorEntityData};
    let mut cases = 0;
    for uuid in [
        "test:live",
        "test:empty",
        "test:missing",
        "test:bad",
        "test:unavailable",
        "玩家🌍",
    ] {
        let old = yog_api::event::entity::nbt(uuid);
        assert_eq!(drain(), vec![Call::EntityRead(uuid.into())]);
        assert_eq!(ys_ReadEditorEntityData(uuid), old);
        assert_eq!(drain(), vec![Call::EntityRead(uuid.into())]);
        cases += 1;
        for snbt in [
            "",
            "{}",
            r#"{Inventory:[],Name:"玩家🌍"}"#,
            r#"{Inventory:[{components:{name:'a,b]'}}]}"#,
        ] {
            let old = yog_api::event::entity::set_nbt(uuid, snbt);
            let expected = vec![Call::EntityWrite(uuid.into(), snbt.into())];
            assert_eq!(drain(), expected);
            assert_eq!(ys_WriteEditorEntityData(uuid, snbt), old);
            assert_eq!(drain(), expected);
            cases += 1;
        }
    }
    println!("PASS {cases} editor NBT cases, exact packed read/write calls and results");
}

fn editor_player_cases() {
    use yog_script_native::{
        ys_ReadEditorPlayerData, ys_ReadEditorPlayerGamemode, ys_ReadEditorPlayerUuid,
    };
    let mut cases = 0;
    for player in [
        "player:live",
        "player:empty",
        "player:unicode",
        "player:entity-missing",
        "player:entity-bad",
        "player:entity-unavailable",
        "player:missing",
        "player:bad",
        "player:unavailable",
    ] {
        let old_uuid = yog_api::event::player::info(player).map(|p| p.uuid);
        assert_eq!(drain(), vec![Call::PlayerRead(player.into())]);
        assert_eq!(ys_ReadEditorPlayerUuid(player), old_uuid);
        assert_eq!(drain(), vec![Call::PlayerRead(player.into())]);
        let old_mode = yog_api::event::player::info(player).map(|p| p.gamemode.to_string());
        assert_eq!(drain(), vec![Call::PlayerRead(player.into())]);
        assert_eq!(ys_ReadEditorPlayerGamemode(player), old_mode);
        assert_eq!(drain(), vec![Call::PlayerRead(player.into())]);
        let old_data =
            yog_api::event::player::info(player).and_then(|p| yog_api::event::entity::nbt(&p.uuid));
        let mut expected = vec![Call::PlayerRead(player.into())];
        if let Some(uuid) = old_uuid {
            expected.push(Call::EntityRead(uuid));
        }
        assert_eq!(drain(), expected);
        assert_eq!(ys_ReadEditorPlayerData(player), old_data);
        assert_eq!(drain(), expected);
        cases += 3;
    }
    println!(
        "PASS {cases} editor player UUID/gamemode/snapshot cases, exact query order and unavailable short-circuit"
    );
}

fn legacy_refresh(dim: &str, p: BlockPos) {
    let refresh = |p: BlockPos| {
        let _ = yog_pipes::refresh(yog_pipes::PipePos {
            dim: dim.into(),
            x: p.x,
            y: p.y,
            z: p.z,
        });
    };
    refresh(p);
    for (dx, dy, dz) in AROUND_DELTAS {
        let at = BlockPos::new(p.x + dx, p.y + dy, p.z + dz);
        let state = yog_api::event::block::state(dim, at);
        if state
            .as_deref()
            .is_some_and(|s| matches!(s.split('[').next(), Some(ANALOG | DIGITAL)))
        {
            refresh(at);
        }
    }
}

fn service_cases(p: BlockPos) {
    const CAP_A: &str = "yog-vlsi:analog";
    const CAP_D: &str = "yog-vlsi:digital";
    let link = |channel: i32| {
        if channel == 0 {
            (CAP_A, 0)
        } else {
            (CAP_D, (channel.min(256) - 1) as u8)
        }
    };
    let mut ticks = 0;
    let mut config = 0;
    for dim in [
        "test:live",
        "test:high",
        "test:zero",
        "test:error",
        "test:failed",
        "test:missing",
        "test:bad",
        "玩家🌍",
        "around:0:ok",
        "around:21:ok",
        "around:63:malformed",
    ] {
        let pos = || yog_pipes::PipePos {
            dim: dim.into(),
            x: p.x,
            y: p.y,
            z: p.z,
        };
        for output in [false, true] {
            for stored in [0, 1, 2, 128, 256, 257, 65535] {
                let (cap, ch) = link(stored);
                for first in [false, true] {
                    if first {
                        legacy_refresh(dim, p);
                    }
                    let power = if output {
                        0
                    } else {
                        yog_api::event::block::redstone_power(dim, p).unwrap_or(0)
                    };
                    let _ = yog_pipes::emit(cap.into(), pos(), ch, power);
                    let old = drain();
                    ys_TickPortInput(
                        dim, p, output, stored, first, ANALOG, DIGITAL, CAP_A, CAP_D, 256, 0,
                    );
                    assert_eq!(
                        drain(),
                        old,
                        "input service {dim}:{output}:{stored}:{first}"
                    );
                    ticks += 1;
                }
                if output {
                    let level = yog_pipes::level(cap.into(), pos(), ch)
                        .and_then(Result::ok)
                        .unwrap_or(0);
                    yog_api::event::block::set_redstone_output(dim, p, i32::from(level));
                }
                let old = drain();
                ys_TickPortOutput(dim, p, output, stored, CAP_A, CAP_D, 256, 0);
                assert_eq!(drain(), old, "output service {dim}:{output}:{stored}");
                ticks += 1;
            }
            for previous in [-1, 0, 1, 2, 128, 256, 257, 65535] {
                if !output {
                    yog_api::event::block::set_redstone_output(dim, p, 0);
                }
                CALLS.lock().unwrap().push(Call::ReplacePort);
                if previous >= 0 {
                    let (cap, ch) = link(previous);
                    let _ = yog_pipes::emit(cap.into(), pos(), ch, 0);
                }
                let old = drain();
                let mut replacements = 0;
                ys_ConfigurePort(
                    dim,
                    p,
                    output,
                    || {
                        replacements += 1;
                        CALLS.lock().unwrap().push(Call::ReplacePort);
                        previous
                    },
                    CAP_A,
                    CAP_D,
                    256,
                    0,
                );
                assert_eq!(replacements, 1);
                assert_eq!(drain(), old, "configure service {dim}:{output}:{previous}");
                config += 1;
            }
        }
    }
    assert_eq!(ticks, 462);
    assert_eq!(config, 176);
    println!(
        "PASS {ticks} full port service ticks and {config} configuration changes: exact refresh/read/emit and Clear/Replace/Clear order"
    );
}

fn main() {
    // The global SDK pointer is valid for this entire isolated process.
    let _registry = unsafe { Registry::from_raw(&API) };
    let p = BlockPos::new(-16, 95, 31);
    state_cases(p);
    around_cases();
    named_port::cases();
    routing_cases();
    service_cases(p);
    display_bus::cases(p);
    display_placement::cases();
    display_placement::effects();
    display_placement::refunds();
    display_placement::transitions();
    display_audience::cases();
    display_audience::removals();
    editor_skin::cases();
    editor_skin::shell_cases();
    editor_interior::cases();
    editor_interior::capture_cases();
    editor_placement::cases();
    editor_data_cases();
    editor_player_cases();
    let mut checks = 0;
    for (dim, expected) in [
        ("test:live", 15),
        ("test:zero", 0),
        ("test:missing", 0),
        ("test:bad", 0),
        ("test:unavailable", 0),
    ] {
        for output in [false, true] {
            let old = if output {
                0
            } else {
                yog_api::event::block::redstone_power(dim, p).unwrap_or(0)
            };
            let old_calls = drain();
            assert_eq!(ys_ReadInput(dim, p, output), old);
            assert_eq!(old, if output { 0 } else { expected });
            assert_eq!(drain(), old_calls);
            assert_eq!(old_calls.len(), usize::from(!output));
            if !output {
                yog_api::event::block::set_redstone_output(dim, p, 0);
            }
            let old_calls = drain();
            ys_ClearInput(dim, p, output);
            assert_eq!(drain(), old_calls);
            assert_eq!(old_calls.len(), usize::from(!output));
            checks += 1;
        }
    }
    assert_eq!(checks, 10);
    println!("PASS {checks} vanilla input and clear direction cases, exact SDK frame equivalence");
    let mut cases = 0;
    for dim in [
        "test:live",
        "test:high",
        "test:zero",
        "test:missing",
        "test:bad",
        "test:unavailable",
        "test:error",
        "test:failed",
        "test:malformed",
        "玩家🌍",
    ] {
        for output in [false, true] {
            for capability in ["yog-vlsi:analog", "yog-vlsi:digital"] {
                for channel in [0u8, 1, 7, 15, 128, 255] {
                    let pos = || yog_pipes::PipePos {
                        dim: dim.into(),
                        x: p.x,
                        y: p.y,
                        z: p.z,
                    };
                    let power = if output {
                        0
                    } else {
                        yog_api::event::block::redstone_power(dim, p).unwrap_or(0)
                    };
                    let _ = yog_pipes::emit(capability.into(), pos(), channel, power);
                    let old = drain();
                    assert_eq!(old.len(), if output { 1 } else { 2 });
                    assert!(
                        matches!(old.last(),Some(Call::PipeEmit(_,_,_,ch,level,_)) if *ch==channel && *level==power)
                    );
                    ys_UpdateInput(dim, p, output, capability, channel);
                    assert_eq!(drain(), old, "input {dim}:{output}:{capability}:{channel}");
                    if output {
                        let level = yog_pipes::level(capability.into(), pos(), channel)
                            .and_then(Result::ok)
                            .unwrap_or(0);
                        yog_api::event::block::set_redstone_output(dim, p, i32::from(level));
                    }
                    let old = drain();
                    assert_eq!(old.len(), if output { 2 } else { 0 });
                    ys_WriteOutput(dim, p, output, capability, channel);
                    assert_eq!(drain(), old, "output {dim}:{output}:{capability}:{channel}");
                    let _ = yog_pipes::emit(capability.into(), pos(), channel, 0);
                    let old = drain();
                    assert_eq!(old.len(), 1);
                    ys_ClearChannel(dim, p, capability, channel);
                    assert_eq!(drain(), old, "reset {dim}:{capability}:{channel}");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 240);
    println!(
        "PASS {cases} Redstone Port triples (720 operations): original raw power, channel reset, exact provider frames and lazy world output."
    );
}
