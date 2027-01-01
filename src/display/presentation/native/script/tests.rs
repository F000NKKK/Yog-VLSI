use super::*;
use yog_api::Message;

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

#[test]
fn actual_generated_adapter_uses_the_probe_frame_shape() {
    let request = ScriptRequest {
        operation: 2,
        text: "239".into(),
    };
    let expected = BindingRequest {
        operation: 2,
        text: "239".into(),
    };
    assert_eq!(request.to_bytes(), expected.to_bytes());
    let fixture = BindingSnapshot {
        present: true,
        size: "8".into(),
        channel: "239".into(),
        summary: "Каналы 239–256".into(),
        ready: true,
    };
    let actual = ScriptSnapshot::from_bytes(&fixture.to_bytes()).unwrap();
    assert!(actual.present && actual.binding_3);
    assert_eq!(actual.binding_0, "8");
    assert_eq!(actual.binding_1, "239");
    assert_eq!(actual.binding_2, "Каналы 239–256");
}

#[derive(Schema)]
struct CommitFrame {
    size: i32,
    channel: i32,
}

#[test]
fn generated_jvm_display_service_frames_match_native_schema() {
    let commit = [0x04, 0x80, 0x10, 0xde, 0x03, 0x00];
    let actual = CommitFrame::from_bytes(&commit).unwrap();
    assert_eq!(actual.size, 1024);
    assert_eq!(actual.channel, 239);
    assert_eq!(actual.to_bytes(), commit);
    let response = [
        0x0a, 0x01, 0x10, 0xde, 0x03, 0x80, 0x10, 0x24, 0x80, 0x04, 0x00, 0x2b, 0xd0, 0x9a, 0xd0,
        0xb0, 0xd0, 0xbd, 0xd0, 0xb0, 0xd0, 0xbb, 0xd1, 0x8b, 0x20, 0x7b, 0x66, 0x69, 0x72, 0x73,
        0x74, 0x7d, 0xe2, 0x80, 0x93, 0x7b, 0x6c, 0x61, 0x73, 0x74, 0x7d, 0x3a, 0x20, 0xd0, 0xb4,
        0xd0, 0xb0, 0xd0, 0xbd, 0xd0, 0xbd, 0xd1, 0x8b, 0xd0, 0xb5, 0x2c,
    ];
    let snapshot = DisplaySnapshot::from_bytes(&response).unwrap();
    assert!(snapshot.present);
    assert_eq!(snapshot.size, 8);
    assert_eq!(snapshot.channel, 239);
    assert_eq!(snapshot.max_size, 1024);
    assert_eq!(snapshot.channels, 18);
    assert_eq!(snapshot.bus_channels, 256);
    assert_eq!(snapshot.summary_format, "Каналы {first}–{last}: данные");
    assert_eq!(snapshot.to_bytes(), response);
}
