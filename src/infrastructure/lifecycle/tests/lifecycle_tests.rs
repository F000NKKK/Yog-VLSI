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

// Mod registration now uses the real Registry/DI entry point. Its four
// screen modes and ordered registrations are covered by check-registration.py.
