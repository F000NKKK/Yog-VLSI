//! Actual Display MVVM frames, using the game service bus and generated adapter.
use yog_api::Schema;

#[derive(Schema)]
struct Load {
    present: bool,
    size: i32,
    channel: i32,
    max_size: i32,
    channels: i32,
    bus_channels: i32,
    summary_format: String,
}

#[derive(Schema)]
struct BindingRequest {
    operation: i32,
    text: String,
}

#[derive(Schema)]
struct BindingSnapshot {
    present: bool,
    size: String,
    channel: String,
    summary: String,
    ready: bool,
}

fn load(size: i32, channel: i32, max_size: i32, channels: i32, bus_channels: i32) -> Option<bool> {
    yog_api::call_export(
        "yog-vlsi",
        "script_display_load",
        &Load {
            present: true,
            size,
            channel,
            max_size,
            channels,
            bus_channels,
            summary_format: "Каналы {first}–{last}: данные".into(),
        },
    )
}

fn bind(operation: i32, text: &str) -> Option<BindingSnapshot> {
    yog_api::call_export(
        "yog-vlsi",
        "yui/generatedyui646973706c61792f70726573656e746174696f6e2f76696577732f7363726970742f446973706c6179/bindings",
        &BindingRequest {
            operation,
            text: text.into(),
        },
    )
}

fn check() -> Option<bool> {
    if load(8, 1, 1024, 18, 256) != Some(true) {
        return Some(false);
    }
    let initial = bind(0, "")?;
    if !initial.present
        || !initial.ready
        || initial.size != "8"
        || initial.channel != "1"
        || initial.summary != "Каналы 1–18: данные"
    {
        return Some(false);
    }
    for text in ["", "0", "1024", "65535", "-1", "x", "65536"] {
        let edited = bind(1, text)?;
        if edited.size != text || !edited.ready {
            return Some(false);
        }
    }
    for (text, first, last) in [
        ("", 1, 18),
        ("x", 1, 18),
        ("0", 1, 18),
        ("-0", 1, 18),
        ("+25", 25, 42),
        ("239", 239, 256),
        ("240", 239, 256),
        ("65535", 239, 256),
        ("65536", 1, 18),
        (" 17 ", 17, 34),
        ("１２", 1, 18),
    ] {
        let edited = bind(2, text)?;
        if edited.channel != text
            || edited.summary != format!("Каналы {first}–{last}: данные")
            || !edited.ready
        {
            return Some(false);
        }
    }
    // Enter forwards its own payload, even without another TextChanged.
    let entered_size = bind(4, "+64")?;
    let entered_channel = bind(5, " 17 ")?;
    if entered_size.size != "+64"
        || !entered_size.ready
        || entered_channel.channel != " 17 "
        || !entered_channel.ready
        || entered_channel.summary != "Каналы 17–34: данные"
    {
        return Some(false);
    }
    // Real Submit is refused because no client edit is open on this server.
    if !bind(3, "")?.ready {
        return Some(false);
    }
    for (size, channel, max_size, channels, bus) in [
        (0, 1, 1024, 18, 256),
        (1025, 1, 1024, 18, 256),
        (8, 0, 1024, 18, 256),
        (8, 240, 1024, 18, 256),
        (8, 1, 1024, 0, 256),
        (8, 1, 1024, 257, 256),
        (8, 1, 1024, 18, i32::MAX),
    ] {
        if load(size, channel, max_size, channels, bus) != Some(false) || bind(0, "")?.ready {
            return Some(false);
        }
    }
    if load(1024, 239, 1024, 18, 256) != Some(true) {
        return Some(false);
    }
    let reset = bind(0, "")?;
    Some(
        reset.present
            && reset.ready
            && reset.size == "1024"
            && reset.channel == "239"
            && reset.summary == "Каналы 239–256: данные",
    )
}

pub(super) fn verify(stage: &str) -> bool {
    if std::env::var_os("VLSI_DISPLAY_MVVM_PROBE").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return true;
    }
    let ok = check() == Some(true);
    if ok {
        yog_api::info!("VLSI-DISPLAY-MVVM {stage} PASS: actual generated typed bindings");
    } else {
        yog_api::error!("VLSI-DISPLAY-MVVM {stage} FAIL");
    }
    ok
}
