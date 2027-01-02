// The real generated network registration service on a test host, using native ABI frames.
use std::{
    ffi::c_void,
    ptr,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use yog_abi::{
    ABI_VERSION, YogApi, YogBus, YogBytes, YogGfxApi, YogHandlerFn, YogReply, YogStatus, YogStr,
    status,
};
use yog_api::Message;

// Deliberately non-default host atom numbering, assigned by name.
static ATOMS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static HANDLERS: Mutex<Vec<(u32, i32, usize, YogHandlerFn)>> = Mutex::new(Vec::new());
static PROVIDERS: Mutex<Vec<(u32, usize, YogHandlerFn)>> = Mutex::new(Vec::new());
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
    // Interned strings are never removed or mutated. Moving String handles
    // when the Vec grows does not move their immutable heap bytes.
    let atoms = ATOMS.lock().unwrap();
    id.checked_sub(8000)
        .and_then(|i| atoms.get(i as usize))
        .map_or(YogStr::EMPTY, |s| YogStr::from_str(s))
}
unsafe extern "C" fn emit(
    _: *mut c_void,
    id: u32,
    bytes: YogBytes,
    _: *const YogReply,
) -> YogStatus {
    let name = ATOMS.lock().unwrap()[(id - 8000) as usize].clone();
    TRACE
        .lock()
        .unwrap()
        .push((name, unsafe { bytes.as_slice() }.to_vec()));
    status::OK
}
unsafe extern "C" fn on(
    _: *mut c_void,
    id: u32,
    priority: i32,
    ctx: *mut c_void,
    handler: YogHandlerFn,
) {
    HANDLERS
        .lock()
        .unwrap()
        .push((id, priority, ctx as usize, handler));
}
unsafe extern "C" fn provide(
    _: *mut c_void,
    id: u32,
    ctx: *mut c_void,
    handler: YogHandlerFn,
) -> YogStatus {
    PROVIDERS.lock().unwrap().push((id, ctx as usize, handler));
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
    call: import_call,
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
use std::collections::HashMap;
use yog_pipes::{AttachDef, CapabilityDef, Distribution, EndpointDef, EndpointTarget, Mechanic};
use yog_script_native::ys_RegisterNetworks;
static TRACE: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());
static MODE: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
unsafe extern "C" fn import_call(
    _: *mut c_void,
    id: u32,
    bytes: YogBytes,
    reply: *const YogReply,
) -> YogStatus {
    let name = ATOMS.lock().unwrap()[(id - 8000) as usize].clone();
    TRACE
        .lock()
        .unwrap()
        .push((name, unsafe { bytes.as_slice() }.to_vec()));
    let step = CALLS.fetch_add(1, Ordering::SeqCst);
    let response: Result<(), String> = match MODE.load(Ordering::SeqCst) {
        0 => return status::NO_HANDLER,
        1 => Ok(()),
        _ => match step % 3 {
            0 => Ok(()),
            1 => Err(format!("error {step} 世界🌍")),
            _ => return status::NO_HANDLER,
        },
    };
    unsafe { YogReply::send(reply, &response.to_bytes()) };
    status::OK
}
const ANALOG: &str = "yog-vlsi:analog";
const DIGITAL: &str = "yog-vlsi:digital";
const BUS_CHANNELS: u16 = 256;
const NO_PIPES: &str = "Yog Pipes isn't loaded";
struct Blocks;
impl Blocks {
    const ANALOG_CABLE: &str = "yog-vlsi:analog_cable";
    const DIGITAL_CABLE: &str = "yog-vlsi:digital_cable";
    const REDSTONE_PORT: &str = "yog-vlsi:redstone_port";
    const DISPLAY: &str = "yog-vlsi:display";
}
fn pipes<T>(answer: Option<Result<T, String>>) -> Result<T, String> {
    answer.unwrap_or_else(|| Err(NO_PIPES.to_string()))
}
// Independent oracle: original Rust registrations, intentionally in the test only.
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
            yog_api::warn!("[yog-vlsi] Yog Pipes: {e}");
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

fn main() {
    let _registry = unsafe { yog_api::Registry::from_raw(&API) };

    for mode in 0..3 {
        MODE.store(mode, Ordering::SeqCst);
        CALLS.store(0, Ordering::SeqCst);
        register_networks();
        let original = std::mem::take(&mut *TRACE.lock().unwrap());
        assert_eq!(CALLS.load(Ordering::SeqCst), 7);
        assert_eq!(
            original
                .iter()
                .filter(|(name, _)| name.contains("log"))
                .count(),
            [7, 0, 4][mode]
        );
        CALLS.store(0, Ordering::SeqCst);
        ys_RegisterNetworks(ANALOG, DIGITAL, BUS_CHANNELS);
        let candidate = std::mem::take(&mut *TRACE.lock().unwrap());
        assert_eq!(CALLS.load(Ordering::SeqCst), 7);
        assert_eq!(original, candidate, "mode {mode}");
    }
    println!(
        "PASS 21 real VLSI network requests + 11 warning records, order and ABI bytes identical, missing/OK/mixed provider"
    );
}
