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
