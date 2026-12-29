//! An isolated ABI host that records the actual mod registration entry
//! point; it never runs the game or invokes any registered callbacks.
use std::{ffi::c_void, fmt::Write, path::PathBuf, ptr, sync::Mutex};
use yog_abi::{
    ABI_VERSION, YogApi, YogBus, YogBytes, YogGfxApi, YogHandlerFn, YogReply, YogStatus, YogStr,
    status,
};
use yog_api::{
    Message, Service,
    event::{bus::Descriptor, command::CommandSpec, content::Register},
};

static ATOMS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static TRACE: Mutex<Vec<String>> = Mutex::new(Vec::new());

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
    // Strings are never removed or mutated. Moving String handles does
    // not invalidate the immutable heap bytes borrowed by the ABI.
    let atoms = ATOMS.lock().unwrap();
    id.checked_sub(8000)
        .and_then(|i| atoms.get(i as usize))
        .map_or(YogStr::EMPTY, |s| YogStr::from_str(s))
}

fn record(kind: &str, id: u32, detail: &str) {
    let name = unsafe { atom_name(ptr::null_mut(), id).as_str() };
    TRACE
        .lock()
        .unwrap()
        .push(format!("{kind}\t{name}\t{detail}"));
}

fn record_frame(kind: &str, id: u32, bytes: &[u8]) {
    let mut hex = String::new();
    for byte in bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    record(kind, id, &hex);
}

unsafe extern "C" fn call(
    _: *mut c_void,
    id: u32,
    payload: YogBytes,
    reply: *const YogReply,
) -> YogStatus {
    let bytes = unsafe { payload.as_slice() };
    record_frame("call", id, bytes);
    if id == address(Register::ADDRESS) {
        let Some(value) = Register::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        record("content", id, &format!("{}:{}", value.kind, value.id));
    } else if id == address(CommandSpec::ADDRESS) {
        let Some(value) = CommandSpec::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        record(
            "command",
            id,
            &format!("{}:{}", value.name, value.schema.as_deref().unwrap_or("")),
        );
    } else if id == address(Descriptor::ADDRESS) {
        let Some(value) = Descriptor::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        record("descriptor", id, &value.address);
    } else {
        return status::NO_HANDLER;
    }
    unsafe { YogReply::send(reply, &true.to_bytes()) };
    status::OK
}

unsafe extern "C" fn emit(
    _: *mut c_void,
    id: u32,
    payload: YogBytes,
    _: *const YogReply,
) -> YogStatus {
    record_frame("emit", id, unsafe { payload.as_slice() });
    status::OK
}

unsafe extern "C" fn on(_: *mut c_void, id: u32, priority: i32, _: *mut c_void, _: YogHandlerFn) {
    record("on", id, &priority.to_string());
}

unsafe extern "C" fn provide(
    _: *mut c_void,
    id: u32,
    _: *mut c_void,
    _: YogHandlerFn,
) -> YogStatus {
    record("provide", id, "");
    status::OK
}

unsafe extern "C" fn provided(_: *mut c_void, id: u32) -> bool {
    record("provided", id, "");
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

fn main() {
    let path = PathBuf::from(std::env::args_os().nth(1).expect("mod library path"));
    let library = unsafe { libloading::Library::new(path) }.expect("load mod library");
    unsafe {
        let version = library
            .get::<unsafe extern "C" fn() -> u32>(b"yog_abi_version")
            .unwrap();
        let version = version();
        assert!(yog_abi::compatible(version), "compatible SDK ABI");
        if version >= 60_002 {
            // The production runtime admits only a successfully registered
            // generation. This host does not retain callback pointers.
            let register = library
                .get::<yog_abi::ModRegisterFn>(yog_abi::MOD_REGISTER_SYMBOL)
                .unwrap();
            let teardown = library
                .get::<yog_abi::ModTeardownFn>(yog_abi::MOD_TEARDOWN_SYMBOL)
                .unwrap();
            assert!(register(&API, c"yog-vlsi".as_ptr()), "checked registration");
            let count = TRACE.lock().unwrap().len();
            assert!(!register(&API, c"yog-vlsi".as_ptr()), "duplicate admission");
            assert_eq!(TRACE.lock().unwrap().len(), count);
            // The host never retained or invoked callback pointers, so
            // dispatch is already quiescent and its references are purged.
            assert!(teardown(), "checked generation retirement");
            assert_eq!(TRACE.lock().unwrap().len(), count);
        } else {
            let register = library
                .get::<unsafe extern "C" fn(*const YogApi, *const std::ffi::c_char)>(
                    b"yog_mod_register",
                )
                .unwrap();
            register(&API, c"yog-vlsi".as_ptr());
        }
    }
    for line in TRACE.lock().unwrap().iter() {
        println!("TRACE\t{line}");
    }
    // The callbacks belong to the library for the lifetime of the host.
    // No callbacks are invoked and the process exits after this snapshot.
    std::mem::forget(library);
}
