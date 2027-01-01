//! Actual native ↔ generated Java view-model frames on the game service bus.
//! No player or rendered client is required, and no world edit is submitted.
use yog_api::Schema;

#[derive(Schema)]
struct Load {
    snapshot: PortSnapshot,
}

#[derive(Schema)]
struct PortSnapshot {
    present: bool,
    label: String,
    mode: i32,
    channel: i32,
    redstone: bool,
    title: String,
    channel_limit: i32,
}

#[derive(Schema)]
struct BindingRequest {
    operation: i32,
    text: String,
}

#[derive(Schema)]
struct BindingSnapshot {
    present: bool,
    title: String,
    label: String,
    input: bool,
    output: bool,
    chip: bool,
    bidirectional: bool,
    channel_visible: bool,
    channel: String,
    ready: bool,
}

impl BindingSnapshot {
    fn mode(&self, expected: i32, chip: bool) -> bool {
        self.present
            && self.ready
            && self.input == (expected == 0)
            && self.output == (expected == 1)
            && self.bidirectional == (expected == 2)
            && self.chip == chip
            && self.channel_visible != chip
    }
}

fn load(mode: i32, redstone: bool, channel: i32) -> Option<bool> {
    yog_api::call_export(
        "yog-vlsi",
        "script_port_load",
        &Load {
            snapshot: PortSnapshot {
                present: true,
                label: "начало".into(),
                mode,
                channel,
                redstone,
                title: if redstone {
                    "Redstone title"
                } else {
                    "Chip title"
                }
                .into(),
                channel_limit: 256,
            },
        },
    )
}

fn bind(operation: i32, text: &str) -> Option<BindingSnapshot> {
    // This address is derived from cables/port/views/script/Port.yui by the real CLI.
    yog_api::call_export(
        "yog-vlsi",
        "yui/generatedyui6361626c65732f706f72742f76696577732f7363726970742f506f7274/bindings",
        &BindingRequest {
            operation,
            text: text.into(),
        },
    )
}

fn check() -> Option<bool> {
    for mode in 0..=2 {
        if load(mode, false, 0) != Some(true) {
            return Some(false);
        }
        let initial = bind(0, "")?;
        if !initial.mode(mode, true)
            || initial.title != "Chip title"
            || initial.label != "начало"
            || !initial.channel.is_empty()
        {
            return Some(false);
        }
        let edited = bind(1, "новое имя")?;
        if edited.label != "новое имя" || !edited.mode(mode, true) {
            return Some(false);
        }
        for (operation, mode) in [(2, 0), (3, 1), (4, 2)] {
            if !bind(operation, "")?.mode(mode, true) {
                return Some(false);
            }
        }
        // There is no client edit in this headless server. Done must be
        // rejected by actual native bridge without closing/consuming state.
        if !bind(6, "")?.mode(2, true) {
            return Some(false);
        }
    }
    for mode in 0..=1 {
        if load(mode, true, 256) != Some(true) {
            return Some(false);
        }
        let initial = bind(0, "")?;
        if !initial.mode(mode, false)
            || initial.title != "Redstone title"
            || initial.channel != "256"
            || initial.label != "начало"
        {
            return Some(false);
        }
        if !bind(4, "")?.mode(mode, false) {
            return Some(false);
        }
        if !bind(2, "")?.mode(0, false) || !bind(3, "")?.mode(1, false) {
            return Some(false);
        }
        for text in ["", "17", "x", "999", "65536"] {
            let edited = bind(5, text)?;
            if edited.channel != text || !edited.mode(1, false) {
                return Some(false);
            }
        }
    }
    for (mode, redstone, channel) in [
        (2, true, 0),
        (-1, false, 0),
        (3, false, 0),
        (0, true, -1),
        (0, true, 257),
        (0, false, 1),
    ] {
        if load(mode, redstone, channel) != Some(false) || bind(0, "")?.ready {
            return Some(false);
        }
    }
    // A successful reopen replaces the entire previous VM, including title,
    // fields, selected mode and visibility.
    if load(0, false, 0) != Some(true) {
        return Some(false);
    }
    let reset = bind(0, "")?;
    Some(
        reset.mode(0, true)
            && reset.label == "начало"
            && reset.channel.is_empty()
            && reset.title == "Chip title",
    )
}

pub(super) fn verify(stage: &str) -> bool {
    if std::env::var_os("VLSI_PORT_MVVM_PROBE").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return true;
    }
    let ok = check() == Some(true);
    if ok {
        yog_api::info!("VLSI-PORT-MVVM {stage} PASS: actual generated typed bindings");
    } else {
        yog_api::error!("VLSI-PORT-MVVM {stage} FAIL");
    }
    ok
}
