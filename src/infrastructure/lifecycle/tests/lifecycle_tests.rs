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

#[test]
fn authored_mod_composes_one_display_bus_per_container() {
    use yog_api::di::{Arc, ContainerBuilder};
    use yog_script_native::{YsCableNetworkContract, YsDisplayBusService, YsMod};

    let compose = || {
        let mut builder = ContainerBuilder::new();
        YsMod::ys_ConfigureServices(&mut builder);
        builder.build().unwrap()
    };
    let root = compose();
    let server = root.scope();
    let view = root.scope();
    let bus = server.resolve::<YsDisplayBusService>().unwrap();
    let view_bus = view.resolve::<YsDisplayBusService>().unwrap();
    assert!(Arc::ptr_eq(&bus, &view_bus));
    let unrelated = compose().scope().resolve::<YsDisplayBusService>().unwrap();
    assert!(!Arc::ptr_eq(&bus, &unrelated));
    assert_eq!(YsCableNetworkContract::k_Digital, crate::cables::DIGITAL);
    assert_eq!(YsCableNetworkContract::k_Analog, crate::cables::ANALOG);
    assert_eq!(
        YsCableNetworkContract::k_BusChannels,
        crate::cables::BUS_CHANNELS
    );
    let last = i32::from(crate::cables::BUS_CHANNELS) - YsDisplayBusService::k_Width + 1;
    for stored in -2..=i32::from(u16::MAX) {
        assert_eq!(bus.ys_FirstChannel(stored), stored.clamp(1, last));
        assert_eq!(
            view_bus.ys_FirstChannel(stored),
            bus.ys_FirstChannel(stored)
        );
    }
}
