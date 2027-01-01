use super::*;
use yog_api::Message;

fn state(generation: u64, session: u64) -> BenchState {
    BenchState {
        generation,
        session,
        bench: BenchId {
            dimension: "fixture".into(),
            x: 1,
            y: 2,
            z: 3,
        },
        stored: [0; 6],
        blueprint: BlueprintView::Blank,
        chip_free: true,
    }
}

fn command(generation: u64, session: u64, action: i32) -> Command {
    Command {
        generation,
        session,
        action,
        name: "Adder".into(),
        tier: 0,
        template: 0,
    }
}

#[test]
fn transport_does_not_accept_stale_or_retargeted_snapshots() {
    let first = state(1, u64::MAX);
    let mut client = ClientSession {
        generation: Some(1),
        target: None,
    };
    assert!(client.accepts(&first));
    assert!(!client.accepts(&state(1, 0)));
    assert!(client.request(command(1, u64::MAX, 0)).is_none());
    client.target = Some((first.bench.clone(), first.session));
    assert!(!client.accepts(&state(1, 1)));
    assert!(!client.accepts(&state(2, u64::MAX)));
    let mut retargeted = first.clone();
    retargeted.bench.x += 1;
    assert!(!client.accepts(&retargeted));
    let out = client.request(command(1, u64::MAX, 0)).unwrap();
    assert_eq!((out.generation, out.session), (1, u64::MAX));
    assert_eq!(out.request.bench(), &first.bench);
    assert!(client.request(command(1, 1, 0)).is_none());
    assert!(client.request(command(1, u64::MAX, 99)).is_none());
    let mut invalid = command(1, u64::MAX, 0);
    invalid.template = -1;
    assert!(client.request(invalid).is_none());
    let closed = ClientSession::default();
    assert!(!closed.accepts(&first));
    let reopened = ClientSession {
        generation: Some(2),
        target: None,
    };
    assert!(reopened.accepts(&state(2, 1)));
}

/// These are the byte frames emitted by the generated JVM descriptors.
/// Keep both codecs honest: a lone argument still has the script envelope.
#[test]
fn generated_jvm_frames_match_native_schema() {
    fn bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }
    let begin = bytes("010200");
    let begin_request = BeginRequest::from_bytes(&begin).unwrap();
    assert_eq!(begin_request.generation, 1);
    assert_eq!(begin_request.to_bytes(), begin);

    let send = bytes("070602010000020205416464657206");
    let request = SendRequest::from_bytes(&send).unwrap();
    let command = &request.command;
    assert_eq!(
        (command.generation, command.session, command.action),
        (1, u64::MAX, 0)
    );
    assert_eq!(
        (&*command.name, command.tier, command.template),
        ("Adder", 1, 1)
    );
    assert_eq!(request.to_bytes(), send);

    let load = bytes(
        "191802010400010408010106050203011212020201040202050605416464657204576f6f640449726f6e05696e7075740553746f6e6503414e44024f5223",
    );
    let request = Load::from_bytes(&load).unwrap();
    let snapshot = &request.snapshot;
    assert_eq!(
        (
            snapshot.generation,
            snapshot.session,
            snapshot.blueprint_state
        ),
        (1, u64::MAX, 2)
    );
    assert_eq!(
        (
            &*snapshot.design_name,
            &*snapshot.design_tier,
            snapshot.ports,
            snapshot.blocks
        ),
        ("Adder", "Wood", 2, 4)
    );
    assert!(snapshot.chip_free);
    assert_eq!(snapshot.tiers, ["Wood", "Stone"]);
    assert_eq!(snapshot.templates, ["AND", "OR"]);
    let material = &snapshot.materials[0];
    assert_eq!(
        (
            &*material.name,
            &*material.inputs,
            material.stored,
            material.required,
            material.unit
        ),
        ("Iron", "input", u64::MAX, 9, 9)
    );
    assert_eq!(request.to_bytes(), load);
}
