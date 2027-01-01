use super::*;
use yog_api::Message;

// The compiler-generated native request and snapshot types are the exact
// frame shape used by the independent actual Minecraft probe.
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

#[test]
fn actual_generated_adapter_uses_the_probe_frame_shape() {
    let request = ScriptRequest {
        operation: 5,
        text: "123".into(),
    };
    let expected = BindingRequest {
        operation: 5,
        text: "123".into(),
    };
    assert_eq!(request.to_bytes(), expected.to_bytes());
    let fixture = BindingSnapshot {
        present: true,
        title: "title".into(),
        label: "сигнал".into(),
        input: false,
        output: true,
        chip: false,
        bidirectional: false,
        channel_visible: true,
        channel: "256".into(),
        ready: true,
    };
    let frame = fixture.to_bytes();
    let actual = ScriptSnapshot::from_bytes(&frame).unwrap();
    assert!(actual.present && actual.binding_3 && actual.binding_6 && actual.binding_8);
    assert!(!actual.binding_2 && !actual.binding_4 && !actual.binding_5);
    assert_eq!(actual.binding_0, "title");
    assert_eq!(actual.binding_1, "сигнал");
    assert_eq!(actual.binding_7, "256");
}

fn edit(name: &str, x: i32) -> PortEdit {
    PortEdit {
        dimension: "minecraft:overworld".into(),
        pos: (x, 0, 0),
        label: name.into(),
        mode: PortMode::Input,
        redstone: false,
        channel: 0,
    }
}

#[test]
fn replacing_a_screen_revokes_the_old_target_without_losing_the_pending_one() {
    let mut session = EditSession::default();
    let first = edit("first", 1);
    let next = edit("next", 2);
    session.request(first.clone());
    assert_eq!(session.begin(), Some(first));
    session.request(next.clone());
    assert!(session.active.is_none());
    session.end(); // removal of the preceding screen precedes the new open
    assert_eq!(session.begin(), Some(next));
    session.end();
    assert!(session.active.is_none());
    assert!(session.begin().is_none());
}

#[test]
fn rejected_transport_restores_only_the_same_active_edit() {
    let mut session = EditSession::default();
    let first = edit("first", 1);
    let next = edit("next", 2);
    session.request(first.clone());
    session.begin();
    assert!(
        session
            .take_valid("bad\nname", PortMode::Output, "")
            .is_none()
    );
    let (revision, original, outgoing) =
        session.take_valid("changed", PortMode::Output, "").unwrap();
    assert_eq!(outgoing.pos, first.pos);
    assert_eq!(outgoing.label, "changed");
    assert!(
        session
            .take_valid("duplicate", PortMode::Input, "")
            .is_none()
    );
    assert!(!session.finish(revision, original, false));
    assert_eq!(session.active.as_ref(), Some(&first));
    let (revision, original, _) = session.take_valid("changed", PortMode::Output, "").unwrap();
    session.request(next.clone());
    session.end();
    session.begin();
    assert!(!session.finish(revision, original, true));
    assert_eq!(session.active.as_ref(), Some(&next));
    let (revision, original, _) = session.take_valid("done", PortMode::Input, "").unwrap();
    assert!(session.finish(revision, original, true));
    assert!(session.active.is_none());
}

#[derive(Schema)]
struct CommitFrame {
    label: String,
    mode: i32,
    channel: String,
}

#[test]
fn generated_jvm_port_service_frames_match_native_schema() {
    let commit = [
        0x03, 0x00, 0x04, 0x01, 0x0c, 0xd1, 0x81, 0xd0, 0xb8, 0xd0, 0xb3, 0xd0, 0xbd, 0xd0, 0xb0,
        0xd0, 0xbb, 0x00, 0x0e,
    ];
    let actual = CommitFrame::from_bytes(&commit).unwrap();
    assert_eq!(actual.label, "сигнал");
    assert_eq!(actual.mode, 2);
    assert_eq!(actual.channel, "");
    assert_eq!(actual.to_bytes(), commit);
    let response = [
        0x08, 0x01, 0x00, 0x04, 0x00, 0x00, 0x01, 0x80, 0x04, 0x04, 0x6e, 0x65, 0x78, 0x74, 0x04,
        0x63, 0x68, 0x69, 0x70, 0x0a,
    ];
    let snapshot = PortSnapshot::from_bytes(&response).unwrap();
    assert!(snapshot.present);
    assert_eq!(snapshot.label, "next");
    assert_eq!(snapshot.mode, 2);
    assert_eq!(snapshot.channel, 0);
    assert!(!snapshot.redstone);
    assert_eq!(snapshot.title, "chip");
    assert_eq!(snapshot.channel_limit, 256);
    assert_eq!(snapshot.to_bytes(), response);
}

#[test]
fn multiple_packets_before_deferred_open_coalesce_to_the_latest_target() {
    let mut session = EditSession::default();
    let first = edit("first", 1);
    let next = edit("next", 2);
    assert!(session.request(first));
    assert!(!session.request(next.clone()));
    assert_eq!(session.begin(), Some(next));
    assert!(session.pending.is_none());
}
