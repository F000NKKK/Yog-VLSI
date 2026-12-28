use super::{
    ANALOG, AROUND_BASE, AROUND_DELTAS, BlockPos, CALLS, Call, DIGITAL, Schema, YogReply,
    YogStatus, drain, status,
};
use std::collections::BTreeMap;
use yog_api::Message;

const CAPABILITY: &str = "yog-vlsi:analog";

#[derive(Schema)]
#[data(crate = "::yog_api::yog_data")]
struct NetworkRequest {
    capability: String,
    pos: yog_pipes::PipePos,
}

/// The native client retains the full unsigned network identity and nested
/// reply; this fixture returns the published provider's real Schema frames.
pub(super) unsafe fn network_reply(bytes: &[u8], reply: *const YogReply) -> YogStatus {
    let Some(request) = NetworkRequest::from_bytes(bytes) else {
        return status::BAD_PAYLOAD;
    };
    let p = request.pos;
    let at = BlockPos::new(p.x, p.y, p.z);
    CALLS.lock().unwrap().push(Call::PipeNetwork(
        p.dim.clone(),
        request.capability,
        at,
        bytes.to_vec(),
    ));
    let answer = match p.dim.split(':').nth(2) {
        Some("ok" | "zero") => Ok(Some(yog_pipes::NetworkInfo {
            network: if p.dim.ends_with(":zero") {
                0
            } else if p.y > AROUND_BASE.y {
                u64::MAX
            } else {
                1u64 << 63
            },
            size: u32::MAX,
            endpoints: 2,
            frozen: false,
            contents: vec![yog_pipes::Stack {
                resource: yog_pipes::Resource {
                    kind: "item".into(),
                    id: "minecraft:iron_ingot".into(),
                    data: vec![0, 255],
                },
                amount: u64::MAX,
            }],
        })),
        Some("empty") => Ok(None),
        Some("error") => Err("network changed".to_owned()),
        Some("missing") => return status::NO_HANDLER,
        Some("failed") => return status::FAILED,
        Some("malformed") => {
            // SAFETY: the test ABI passes a valid reply callback for this call.
            unsafe { YogReply::send(reply, &[255]) };
            return status::OK;
        }
        _ => return status::BAD_PAYLOAD,
    };
    // SAFETY: the reply callback is valid for this synchronous ABI call.
    unsafe { YogReply::send(reply, &answer.to_bytes()) };
    status::OK
}

fn insert_network(names: &mut BTreeMap<u64, String>, dim: &str, position: BlockPos, name: &str) {
    let pos = yog_pipes::PipePos {
        dim: dim.into(),
        x: position.x,
        y: position.y,
        z: position.z,
    };
    if let Some(Ok(Some(network))) = yog_pipes::network_info(CAPABILITY.into(), pos) {
        names.insert(network.network, name.into());
    }
}

pub(super) fn cases() {
    let mut cases = 0;
    for mask in 0u8..64 {
        for outcome in [
            "ok",
            "zero",
            "empty",
            "error",
            "missing",
            "failed",
            "malformed",
        ] {
            let dim = format!("around:{mask}:{outcome}");
            let mut expected = BTreeMap::new();
            for (dx, dy, dz) in AROUND_DELTAS {
                let position =
                    BlockPos::new(AROUND_BASE.x + dx, AROUND_BASE.y + dy, AROUND_BASE.z + dz);
                let state = yog_api::event::block::state(&dim, position);
                if state
                    .as_deref()
                    .is_some_and(|s| s.split('[').next() == Some(ANALOG))
                {
                    insert_network(&mut expected, &dim, position, "Порт🌍");
                }
            }
            let frames = drain();
            let mut actual = BTreeMap::new();
            yog_script_native::ys_VisitNamedNetworks(
                &dim,
                AROUND_BASE.x,
                AROUND_BASE.y,
                AROUND_BASE.z,
                ANALOG,
                DIGITAL,
                CAPABILITY,
                |network| {
                    actual.insert(network, "Порт🌍".into());
                },
            );
            assert_eq!(
                drain(),
                frames,
                "ordered state and network frames for {dim}"
            );
            assert_eq!(actual, expected, "named network IDs for {dim}");
            let analog_count = (mask & 0b010101).count_ones() as usize;
            assert_eq!(frames.len(), 6 + analog_count);
            if outcome == "ok" {
                assert_eq!(actual.contains_key(&u64::MAX), mask & 0b010000 != 0);
                assert_eq!(actual.contains_key(&(1u64 << 63)), mask & 0b000101 != 0);
                assert_eq!(
                    actual.len(),
                    usize::from(mask & 0b010000 != 0) + usize::from(mask & 0b000101 != 0)
                );
            } else if outcome == "zero" {
                assert_eq!(actual.contains_key(&0), analog_count > 0);
                assert_eq!(actual.len(), usize::from(analog_count > 0));
            } else {
                assert!(actual.is_empty());
            }
            cases += 1;
        }
    }
    assert_eq!(cases, 448);
    println!(
        "PASS {cases} real generated named-port discovery cases: exact state/network frames, six faces, all transport outcomes, unsigned IDs"
    );
}
