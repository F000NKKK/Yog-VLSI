use std::cell::RefCell;

#[test]
fn native_script_preserves_server_lifecycle_order() {
    let calls = RefCell::new(Vec::new());
    let mark = |name| {
        let calls = &calls;
        move || calls.borrow_mut().push(name)
    };
    yog_script_native::ys_ServerTick(
        mark("inputs"),
        mark("board"),
        mark("display"),
        mark("outputs"),
        mark("workbench"),
    );
    assert_eq!(
        &*calls.borrow(),
        &["inputs", "board", "display", "outputs", "workbench"]
    );
    calls.borrow_mut().clear();
    yog_script_native::ys_ServerStarted(
        mark("resources"),
        mark("board"),
        mark("cables"),
        mark("editor"),
        mark("ports"),
        mark("display"),
        mark("pending"),
    );
    assert_eq!(
        &*calls.borrow(),
        &[
            "resources",
            "board",
            "cables",
            "editor",
            "ports",
            "display",
            "pending"
        ]
    );
    calls.borrow_mut().clear();
    yog_script_native::ys_ServerSaving(
        mark("editor"),
        mark("resources"),
        mark("board"),
        mark("cables"),
        mark("ports"),
        mark("display"),
    );
    assert_eq!(
        &*calls.borrow(),
        &["editor", "resources", "board", "cables", "ports", "display"]
    );
}

/// The historical register() order, including both logs and the native
/// script provider hook. Failure must not proceed to any later component.
const INITIALIZATION: [&str; 13] = [
    "initializing",
    "script",
    "workbench",
    "alu",
    "board",
    "port",
    "display-ui",
    "display",
    "editor",
    "commands",
    "cables",
    "lifecycle",
    "ready",
];

fn initialize(calls: &RefCell<Vec<&'static str>>, fault: Option<&str>) {
    let mark = |name| {
        move || {
            calls.borrow_mut().push(name);
            assert_ne!(fault, Some(name), "test registration fault");
        }
    };
    yog_script_native::ys_Initialize(
        mark("initializing"),
        mark("script"),
        mark("workbench"),
        mark("alu"),
        mark("board"),
        mark("port"),
        mark("display-ui"),
        mark("display"),
        mark("editor"),
        mark("commands"),
        mark("cables"),
        mark("lifecycle"),
        mark("ready"),
    );
}

#[test]
fn native_script_preserves_mod_registration_order() {
    let calls = RefCell::new(Vec::new());
    initialize(&calls, None);
    assert_eq!(calls.into_inner(), INITIALIZATION);
}

#[test]
fn native_script_stops_registration_on_every_failed_callback() {
    for (index, fault) in INITIALIZATION.iter().enumerate() {
        let calls = RefCell::new(Vec::new());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            initialize(&calls, Some(fault));
        }));
        assert!(result.is_err(), "{fault}");
        assert_eq!(&*calls.borrow(), &INITIALIZATION[..=index]);
    }
}
