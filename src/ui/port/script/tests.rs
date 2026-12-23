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
