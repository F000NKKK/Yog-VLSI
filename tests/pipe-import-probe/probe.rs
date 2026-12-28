use std::{ffi::c_void, ptr, sync::Mutex};
use yog_abi::{
    ABI_VERSION, YogApi, YogBus, YogBytes, YogGfxApi, YogHandlerFn, YogReply, YogStatus, YogStr,
    status,
};
use yog_api::{Message, Registry, Schema, Service};
use yog_pipes::PipePos;
use yog_script_native::{
    ys_ReadAnalogSide, ys_ReadBusLevel, ys_RefreshCable, ys_RemoveEditorBlock, ys_WriteAnalogSide,
    ys_WriteBusLevel,
};

#[derive(Schema)]
#[data(crate = "::yog_api::yog_data")]
struct Request {
    capability: String,
    pos: PipePos,
    channel: u8,
}

#[derive(Schema)]
#[data(crate = "::yog_api::yog_data")]
struct EmitRequest {
    capability: String,
    pos: PipePos,
    channel: u8,
    level: u8,
}

type Frame = (String, String, Vec<u8>);
static CALLS: Mutex<Vec<Frame>> = Mutex::new(Vec::new());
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
    let frame = if id == address("yog-pipes:level") {
        let Some(r) = Request::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        check_position(&r.capability, &r.pos);
        CALLS
            .lock()
            .unwrap()
            .push(("level".into(), r.pos.dim.clone(), bytes.to_vec()));
        match r.pos.dim.as_str() {
            "test:ok" if r.capability == "yog-vlsi:analog" => Ok::<u8, String>(13).to_bytes(),
            "玩家🌍" if r.capability == "yog-vlsi:analog" => Ok::<u8, String>(7).to_bytes(),
            "test:ok" | "玩家🌍" => Ok::<u8, String>(r.channel).to_bytes(),
            "test:zero" => Ok::<u8, String>(0).to_bytes(),
            "test:error" => Err::<u8, String>("@нет сети🌍".into()).to_bytes(),
            "test:missing" => return status::NO_HANDLER,
            "test:failed" => return status::FAILED,
            "test:malformed" => vec![255],
            _ => return status::BAD_PAYLOAD,
        }
    } else if id == address("yog-pipes:emit") {
        let Some(r) = EmitRequest::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        check_position(&r.capability, &r.pos);
        assert!(r.level <= 15, "native digital level is a nibble");
        CALLS
            .lock()
            .unwrap()
            .push(("emit".into(), r.pos.dim.clone(), bytes.to_vec()));
        match r.pos.dim.as_str() {
            "test:ok" | "玩家🌍" => Ok::<(), String>(()).to_bytes(),
            "test:error" => Err::<(), String>("@нет сети🌍".into()).to_bytes(),
            "test:empty-error" => Err::<(), String>(String::new()).to_bytes(),
            "test:missing" => return status::NO_HANDLER,
            "test:failed" => return status::FAILED,
            "test:malformed" => vec![255],
            "test:bad-unit" => Ok::<bool, String>(true).to_bytes(),
            _ => return status::BAD_PAYLOAD,
        }
    } else if id == address(yog_api::event::world::SetBlock::ADDRESS) {
        let Some(r) = yog_api::event::world::SetBlock::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        assert_eq!((r.pos.x, r.pos.y, r.pos.z), (-30_000_000, -64, 30_000_000));
        assert_eq!(r.block, "minecraft:air");
        CALLS
            .lock()
            .unwrap()
            .push(("set-block".into(), r.dim, bytes.to_vec()));
        true.to_bytes()
    } else if id == address("yog-pipes:refresh") {
        let Some(pos) = PipePos::from_bytes(bytes) else {
            return status::BAD_PAYLOAD;
        };
        check_position("yog-vlsi:digital", &pos);
        CALLS
            .lock()
            .unwrap()
            .push(("refresh".into(), pos.dim.clone(), bytes.to_vec()));
        match pos.dim.as_str() {
            "test:ok" | "玩家🌍" => Ok::<(), String>(()).to_bytes(),
            "test:error" => Err::<(), String>("@нет сети🌍".into()).to_bytes(),
            "test:empty-error" => Err::<(), String>(String::new()).to_bytes(),
            "test:missing" => return status::NO_HANDLER,
            "test:failed" => return status::FAILED,
            "test:malformed" => vec![255],
            "test:bad-unit" => Ok::<bool, String>(true).to_bytes(),
            _ => return status::BAD_PAYLOAD,
        }
    } else {
        return status::NO_HANDLER;
    };
    unsafe { YogReply::send(reply, &frame) };
    status::OK
}
fn check_position(capability: &str, pos: &PipePos) {
    if capability == "yog-vlsi:analog" {
        assert_eq!(
            (pos.x + 30_000_000).abs() + (pos.y + 64).abs() + (pos.z - 30_000_000).abs(),
            1
        );
    } else {
        assert_eq!(capability, "yog-vlsi:digital");
        assert_eq!((pos.x, pos.y, pos.z), (-30_000_000, -64, 30_000_000));
    }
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
fn main() {
    // Before host registration, the missing provider is an ordinary zero.
    assert_eq!(
        ys_ReadBusLevel(
            "yog-vlsi:digital",
            "test:missing",
            -30_000_000,
            -64,
            30_000_000,
            255
        ),
        0
    );
    assert_eq!(
        ys_WriteBusLevel(
            "yog-vlsi:digital",
            "test:missing",
            -30_000_000,
            -64,
            30_000_000,
            255,
            255
        )
        .as_deref(),
        Some("Yog Pipes isn't loaded")
    );
    assert!(ATOMS.lock().unwrap().is_empty());
    let _registry = unsafe { Registry::from_raw(&API) };
    let mut cases = 0;
    for dim in [
        "test:ok",
        "玩家🌍",
        "test:zero",
        "test:error",
        "test:missing",
        "test:failed",
        "test:malformed",
    ] {
        for channel in [0u8, 1, 128, 255] {
            let pos = PipePos {
                dim: dim.into(),
                x: -30_000_000,
                y: -64,
                z: 30_000_000,
            };
            let old = yog_pipes::level("yog-vlsi:digital".into(), pos, channel)
                .unwrap_or_else(|| Err("Yog Pipes isn't loaded".into()))
                .unwrap_or(0);
            let old_calls = std::mem::take(&mut *CALLS.lock().unwrap());
            assert_eq!(old_calls.len(), 1);
            let new = ys_ReadBusLevel(
                "yog-vlsi:digital",
                dim,
                -30_000_000,
                -64,
                30_000_000,
                channel,
            );
            assert_eq!(new, old, "{dim}:{channel}");
            assert_eq!(
                std::mem::take(&mut *CALLS.lock().unwrap()),
                old_calls,
                "exact one frame {dim}:{channel}"
            );
            cases += 1;
        }
    }
    println!(
        "PASS {cases} actual VLSI generated YS vs published Yog Pipes 0.15.0 Rust client ABI cases; exact request bytes, one request, zero on unavailable/Err, no Minecraft."
    );
    let mut write_cases = 0;
    let mut malformed_units = 0;
    for dim in [
        "test:ok",
        "玩家🌍",
        "test:error",
        "test:empty-error",
        "test:missing",
        "test:failed",
        "test:malformed",
        "test:bad-unit",
    ] {
        for channel in [0u8, 1, 128, 255] {
            for level in 0u8..=255 {
                let pos = PipePos {
                    dim: dim.into(),
                    x: -30_000_000,
                    y: -64,
                    z: 30_000_000,
                };
                let expected =
                    yog_pipes::emit("yog-vlsi:digital".into(), pos, channel, level.min(15))
                        .unwrap_or_else(|| Err("Yog Pipes isn't loaded".into()))
                        .err();
                let old_calls = std::mem::take(&mut *CALLS.lock().unwrap());
                assert_eq!(old_calls.len(), 1);
                let actual = ys_WriteBusLevel(
                    "yog-vlsi:digital",
                    dim,
                    -30_000_000,
                    -64,
                    30_000_000,
                    channel,
                    level,
                );
                if dim == "test:bad-unit" {
                    // The published generic Rust client discards the payload
                    // of Ok(()), even when a malformed peer sends a bool.
                    // TryImport validates the unit tag instead. Do not weaken
                    // the typed decoder merely to match that legacy tolerance.
                    assert_eq!(expected, None, "legacy unit decoder behavior");
                    assert_eq!(
                        actual.as_deref(),
                        Some("Yog Pipes isn't loaded"),
                        "invalid unit accepted"
                    );
                    malformed_units += 1;
                } else {
                    assert_eq!(actual, expected, "{dim}:{channel}:{level}");
                }
                assert_eq!(
                    std::mem::take(&mut *CALLS.lock().unwrap()),
                    old_calls,
                    "exact one emit frame {dim}:{channel}:{level}"
                );
                write_cases += 1;
            }
        }
    }
    assert_eq!(write_cases, 8192);
    assert_eq!(malformed_units, 1024);
    println!(
        "PASS {write_cases} actual generated YS vs published Rust client emit cases: {} exact outcomes, {malformed_units} strict invalid-unit rejections, one exact frame each; no Minecraft.",
        write_cases - malformed_units
    );

    let ids = [
        "yog-vlsi:analog_cable",
        "yog-vlsi:digital_cable",
        "yog-vlsi:redstone_port",
    ];
    let mut refresh_cases = 0;
    for dim in [
        "test:ok",
        "玩家🌍",
        "test:error",
        "test:empty-error",
        "test:missing",
        "test:failed",
        "test:malformed",
        "test:bad-unit",
    ] {
        for block in [
            ids[0],
            ids[1],
            ids[2],
            "minecraft:air",
            "yog-vlsi:analog_cable_extra",
            "yog-vlsi:redstone_port[facing=north]",
            "",
        ] {
            let expected = if ids.contains(&block) {
                yog_pipes::refresh(PipePos {
                    dim: dim.into(),
                    x: -30_000_000,
                    y: -64,
                    z: 30_000_000,
                })
                .unwrap_or_else(|| Err("Yog Pipes isn't loaded".into()))
                .err()
            } else {
                None
            };
            let old_calls = std::mem::take(&mut *CALLS.lock().unwrap());
            assert_eq!(old_calls.len(), usize::from(ids.contains(&block)));
            let actual = ys_RefreshCable(
                dim,
                -30_000_000,
                -64,
                30_000_000,
                block,
                ids[0],
                ids[1],
                ids[2],
            );
            if dim == "test:bad-unit" && ids.contains(&block) {
                assert_eq!(expected, None);
                assert_eq!(actual.as_deref(), Some("Yog Pipes isn't loaded"));
            } else {
                assert_eq!(actual, expected, "{dim}:{block}");
            }
            assert_eq!(std::mem::take(&mut *CALLS.lock().unwrap()), old_calls);
            refresh_cases += 1;
        }
    }
    assert_eq!(refresh_cases, 56);
    println!(
        "PASS {refresh_cases} actual generated YS editor refresh cases: 24 exact single frames, 32 no-call cases, malformed unit rejected."
    );

    let mut removals = 0;
    for dim in [
        "test:ok",
        "玩家🌍",
        "test:error",
        "test:missing",
        "test:bad-unit",
    ] {
        for block in [ids[0], ids[1], ids[2], "minecraft:stone", "minecraft:air"] {
            let expected = ys_RefreshCable(
                dim,
                -30_000_000,
                -64,
                30_000_000,
                block,
                ids[0],
                ids[1],
                ids[2],
            );
            let refresh_frames = std::mem::take(&mut *CALLS.lock().unwrap());
            let actual = ys_RemoveEditorBlock(
                dim,
                -30_000_000,
                -64,
                30_000_000,
                block,
                ids[0],
                ids[1],
                ids[2],
                "minecraft:air",
            );
            assert_eq!(actual, expected);
            let frames = std::mem::take(&mut *CALLS.lock().unwrap());
            assert_eq!(frames.len(), 1 + refresh_frames.len());
            assert_eq!(frames[0].0, "set-block");
            assert_eq!(frames[0].1, dim);
            assert_eq!(&frames[1..], refresh_frames.as_slice());
            removals += 1;
        }
    }
    assert_eq!(removals, 25);
    println!(
        "PASS {removals} generated editor removals: world write before topology refresh, no refresh for unrelated blocks."
    );

    let mut analog_reads = 0;
    let mut analog_writes = 0;
    for (side, delta) in [
        ("N", (0, 0, -1)),
        ("S", (0, 0, 1)),
        ("E", (1, 0, 0)),
        ("W", (-1, 0, 0)),
        ("U", (0, 1, 0)),
        ("D", (0, -1, 0)),
        ("?", (0, -1, 0)),
    ] {
        for active in [false, true] {
            for dim in [
                "test:ok",
                "玩家🌍",
                "test:zero",
                "test:error",
                "test:missing",
                "test:failed",
                "test:malformed",
            ] {
                let pos = PipePos {
                    dim: dim.into(),
                    x: -30_000_000 + delta.0,
                    y: -64 + delta.1,
                    z: 30_000_000 + delta.2,
                };
                let expected = if active {
                    yog_pipes::level("yog-vlsi:analog".into(), pos, 0)
                        .and_then(Result::ok)
                        .unwrap_or(0)
                } else {
                    0
                };
                let old_calls = std::mem::take(&mut *CALLS.lock().unwrap());
                assert_eq!(old_calls.len(), usize::from(active));
                let actual = ys_ReadAnalogSide(
                    "yog-vlsi:analog",
                    dim,
                    -30_000_000,
                    -64,
                    30_000_000,
                    side,
                    active,
                    0,
                );
                assert_eq!(actual, expected);
                assert_eq!(std::mem::take(&mut *CALLS.lock().unwrap()), old_calls);
                analog_reads += 1;
            }
            for dim in [
                "test:ok",
                "玩家🌍",
                "test:error",
                "test:empty-error",
                "test:missing",
                "test:failed",
                "test:malformed",
                "test:bad-unit",
            ] {
                for level in 0u8..=255 {
                    let pos = PipePos {
                        dim: dim.into(),
                        x: -30_000_000 + delta.0,
                        y: -64 + delta.1,
                        z: 30_000_000 + delta.2,
                    };
                    let expected = if active {
                        yog_pipes::emit("yog-vlsi:analog".into(), pos, 0, level.min(15))
                            .unwrap_or_else(|| Err("Yog Pipes isn't loaded".into()))
                            .err()
                    } else {
                        None
                    };
                    let old_calls = std::mem::take(&mut *CALLS.lock().unwrap());
                    assert_eq!(old_calls.len(), usize::from(active));
                    let actual = ys_WriteAnalogSide(
                        "yog-vlsi:analog",
                        dim,
                        -30_000_000,
                        -64,
                        30_000_000,
                        side,
                        active,
                        0,
                        level,
                    );
                    if active && dim == "test:bad-unit" {
                        assert_eq!(expected, None);
                        assert_eq!(actual.as_deref(), Some("Yog Pipes isn't loaded"));
                    } else {
                        assert_eq!(actual, expected);
                    }
                    assert_eq!(std::mem::take(&mut *CALLS.lock().unwrap()), old_calls);
                    analog_writes += 1;
                }
            }
        }
    }
    assert_eq!((analog_reads, analog_writes), (98, 28672));
    println!(
        "PASS {analog_reads} analog face reads and {analog_writes} analog face writes: all faces/fallback, cached absence, exact frames, malformed-unit rejection."
    );
}
