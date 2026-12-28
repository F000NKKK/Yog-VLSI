use super::*;
use crate::{
    chip::{CircuitBlock, Port},
    vm::PortMode,
};

#[test]
fn metadata_projection_preserves_native_nbt_and_all_port_directions() {
    for tier in Tier::ALL {
        let ports = [PortMode::Input, PortMode::Output, PortMode::Bidirectional]
            .into_iter()
            .enumerate()
            .map(|(i, dir)| Port {
                label: format!(r#"Контакт {i} "q" \"#),
                x: i as u32,
                y: 0,
                z: 0,
                dir,
            })
            .collect::<Vec<_>>();
        let mut bp = Blueprint::new("Схема", tier);
        bp.circuit.ports = ports.clone();
        let data = tooltip_blueprint(bp.to_nbt()).unwrap();
        assert_eq!(
            (data.name, data.tier, data.ports, data.blocks),
            ("Схема".to_owned(), tier.name(), 3, 0)
        );
        // Long, real native NBT payload crosses the existing deflate threshold.
        bp.circuit.blocks = (0..4096)
            .map(|i| CircuitBlock {
                x: i % 16,
                y: i / 256,
                z: (i / 16) % 16,
                state: format!("minecraft:stone[probe={i}]"),
                items: vec![],
                redstone_port: None,
            })
            .collect();
        let snbt = bp.to_nbt();
        assert!(snbt.contains(crate::nbt::PACKED));
        assert_eq!(tooltip_blueprint(snbt).unwrap().blocks, 4096);

        let meta = ChipMeta {
            id: "stored".into(),
            name: "Чип".into(),
            tier,
            ports,
        };
        let data = tooltip_chip(meta.to_nbt()).unwrap();
        assert_eq!(
            (data.name, data.tier, data.steps),
            ("Чип".to_owned(), tier.name(), tier.steps_per_tick())
        );
        for (port, original) in data.ports.iter().zip(&meta.ports) {
            assert_eq!(port.label, original.label);
            assert_eq!(
                (port.input, port.output),
                (original.dir.inputs(), original.dir.outputs())
            );
        }
        let empty = ChipMeta {
            ports: vec![],
            ..meta
        };
        assert!(tooltip_chip(empty.to_nbt()).unwrap().ports.is_empty());
    }
    assert!(tooltip_blueprint("{}".into()).is_none());
    assert!(tooltip_chip("{YogVlsiChip:\"z:broken\"}".into()).is_none());
    assert_eq!(
        tooltip_chip_items(),
        Tier::ALL
            .iter()
            .map(|tier| tier.chip().to_owned())
            .collect::<Vec<_>>()
    );
}

/// Captures actual registered native export frames for the separate JVM parity
/// runner. Normal tests also check that the native decoder accepts the replies.
#[test]
fn tooltip_exports_use_native_frames() {
    use std::fmt::Write as _;
    use yog_api::{Message, YogBytes, YogReply};
    fn serve(name: &str, request: &[u8]) -> Vec<u8> {
        let exports = yog_api::__yog_export_registry().lock();
        let entry = exports
            .iter()
            .find(|e| e.name == name)
            .expect("registered export");
        let mut reply = Vec::new();
        let status = unsafe {
            (entry.handler)(
                std::ptr::null_mut(),
                YogBytes::new(request),
                &YogReply::to_vec(&mut reply),
            )
        };
        assert_eq!(status, 0, "{name}");
        reply
    }
    fn capture(name: &str, bytes: &[u8]) {
        let mut hex = String::new();
        for b in bytes {
            write!(hex, "{b:02x}").unwrap();
        }
        println!("TOOLTIP {name} {hex}");
    }
    let mut empty = yog_api::yog_data::frame::Packer::new();
    let at = empty.begin();
    empty.end(at);
    let items = serve("tooltip_chip_items", &empty.finish());
    assert_eq!(
        Vec::<String>::from_bytes(&items).unwrap(),
        tooltip_chip_items()
    );
    capture("items", &items);
    for tier in Tier::ALL {
        let ports = [PortMode::Input, PortMode::Output, PortMode::Bidirectional]
            .into_iter()
            .enumerate()
            .map(|(i, dir)| Port {
                label: ["A", "B", "В"][i].into(),
                x: i as u32,
                y: 0,
                z: 0,
                dir,
            })
            .collect::<Vec<_>>();
        let mut bp = Blueprint::new("Схема", tier);
        bp.circuit.ports = ports.clone();
        let reply = serve("tooltip_blueprint", &bp.to_nbt().to_bytes());
        assert_eq!(
            Option::<BlueprintTextData>::from_bytes(&reply)
                .flatten()
                .unwrap()
                .ports,
            3
        );
        capture(&format!("blueprint-{}", tier.id()), &reply);
        let meta = ChipMeta {
            id: "stored".into(),
            name: "Чип".into(),
            tier,
            ports,
        };
        let reply = serve("tooltip_chip", &meta.to_nbt().to_bytes());
        assert_eq!(
            Option::<ChipTextData>::from_bytes(&reply)
                .flatten()
                .unwrap()
                .ports
                .len(),
            3
        );
        capture(&format!("chip-{}", tier.id()), &reply);
        let empty = ChipMeta {
            ports: vec![],
            ..meta
        };
        let reply = serve("tooltip_chip", &empty.to_nbt().to_bytes());
        assert!(
            Option::<ChipTextData>::from_bytes(&reply)
                .flatten()
                .unwrap()
                .ports
                .is_empty()
        );
        capture(&format!("empty-{}", tier.id()), &reply);
    }
    let reply = serve("tooltip_blueprint", &"{}".to_owned().to_bytes());
    assert!(
        Option::<BlueprintTextData>::from_bytes(&reply)
            .unwrap()
            .is_none()
    );
    capture("blank-blueprint", &reply);
    let reply = serve("tooltip_chip", &"{}".to_owned().to_bytes());
    assert!(
        Option::<ChipTextData>::from_bytes(&reply)
            .unwrap()
            .is_none()
    );
    capture("blank-chip", &reply);
}
