// The real SDK receives a fresh online list and one entity lookup per
// resolvable player. Preserve traversal order, including callbacks.
use super::{drain, status, Call, YogReply, YogStatus, CALLS};
use std::sync::Mutex;
use yog_api::event::{entity::Info, net::BroadcastToPlayers, player::Online};
use yog_api::{EntityInfo, Message, Point};

static PLAYERS: Mutex<Result<Vec<String>, bool>> = Mutex::new(Ok(Vec::new()));

pub(super) unsafe fn online_reply(bytes: &[u8], reply: *const YogReply) -> YogStatus {
    let Some(_) = Online::from_bytes(bytes) else {
        return status::BAD_PAYLOAD;
    };
    CALLS.lock().unwrap().push(Call::Online(bytes.to_vec()));
    let frame = match &*PLAYERS.lock().unwrap() {
        Ok(players) => players.to_bytes(),
        Err(true) => vec![255],
        Err(false) => return status::NO_HANDLER,
    };
    unsafe { YogReply::send(reply, &frame) };
    status::OK
}

pub(super) unsafe fn entity_reply(bytes: &[u8], reply: *const YogReply) -> YogStatus {
    let Some(request) = Info::from_bytes(bytes) else {
        return status::BAD_PAYLOAD;
    };
    CALLS
        .lock()
        .unwrap()
        .push(Call::EntityInfoRead(request.uuid.clone(), bytes.to_vec()));
    let frame = match request.uuid.as_str() {
        "test:missing" => None::<EntityInfo>.to_bytes(),
        "test:bad" => vec![255],
        "test:unavailable" => return status::NO_HANDLER,
        name => Some(EntityInfo {
            type_id: "minecraft:player".into(),
            dimension: if name == "test:live" {
                "overworld"
            } else {
                "世界🌍"
            }
            .into(),
            pos: Point {
                x: -0.5,
                y: 64.25,
                z: 31.0,
            },
            eye_height: 1.62,
            width: 0.6,
            height: 1.8,
            flags: u32::MAX,
            name: name.into(),
        })
        .to_bytes(),
    };
    unsafe { YogReply::send(reply, &frame) };
    status::OK
}

fn visit(name: &str, dimension: &str, pos: Point) {
    CALLS.lock().unwrap().push(Call::Viewer(
        name.into(),
        dimension.into(),
        [pos.x.to_bits(), pos.y.to_bits(), pos.z.to_bits()],
    ));
}

pub(super) fn cases() {
    let names = [
        "player:live",
        "player:empty",
        "player:unicode",
        "player:entity-missing",
        "player:entity-bad",
        "player:entity-unavailable",
        "player:missing",
        "player:bad",
        "player:unavailable",
    ];
    let mut cases = 0;
    let mut calls = 0;
    for mask in 0..(1 << names.len()) {
        let players: Vec<String> = names
            .iter()
            .enumerate()
            .filter(|(index, _)| mask & (1 << index) != 0)
            .map(|(_, name)| (*name).into())
            .collect();
        for list in [Ok(players.clone()), Ok(players.into_iter().rev().collect())] {
            *PLAYERS.lock().unwrap() = list;
            for name in yog_api::event::player::online() {
                if let Some(info) = yog_api::event::player::info(&name)
                    .and_then(|p| yog_api::event::entity::info(&p.uuid))
                {
                    visit(&name, &info.dimension, info.pos);
                }
            }
            let expected = drain();
            yog_script_native::ys_Visit(visit);
            assert_eq!(drain(), expected, "audience mask {mask}");
            calls += expected.len();
            cases += 1;
        }
    }
    for list in [
        Err(true),
        Err(false),
        Ok(vec!["player:live".into(), "player:live".into()]),
    ] {
        *PLAYERS.lock().unwrap() = list;
        for name in yog_api::event::player::online() {
            if let Some(info) = yog_api::event::player::info(&name)
                .and_then(|p| yog_api::event::entity::info(&p.uuid))
            {
                visit(&name, &info.dimension, info.pos);
            }
        }
        let expected = drain();
        yog_script_native::ys_Visit(visit);
        assert_eq!(drain(), expected);
        calls += expected.len();
        cases += 1;
    }
    println!("PASS {cases} audience discovery cases, {calls} exact ordered SDK/callback records");
}

static BROADCAST_REPLY: Mutex<Result<bool, YogStatus>> = Mutex::new(Ok(true));

pub(super) unsafe fn broadcast_reply(bytes: &[u8], reply: *const YogReply) -> YogStatus {
    let Some(request) = BroadcastToPlayers::from_bytes(bytes) else {
        return status::BAD_PAYLOAD;
    };
    assert_eq!(request.to_bytes(), bytes);
    CALLS.lock().unwrap().push(Call::BroadcastToPlayers(
        request.channel,
        request.payload,
        bytes.to_vec(),
    ));
    let frame = match *BROADCAST_REPLY.lock().unwrap() {
        Ok(value) => value.to_bytes(),
        Err(code) => return code,
    };
    unsafe { YogReply::send(reply, &frame) };
    status::OK
}

pub(super) fn removals() {
    // The SDK handles the live audience; the mod never asks for Online or
    // issues per-player sends, even when the host declines the broadcast.
    let mut cases = 0;
    for response in [
        Ok(true),
        Ok(false),
        Err(status::NO_HANDLER),
        Err(status::FAILED),
    ] {
        *BROADCAST_REPLY.lock().unwrap() = response;
        for channel in ["yog-vlsi:display_frame_v3", "测试🌍"] {
            for payload in [vec![], vec![0, 127, 128, 255], (0..=255).collect()] {
                let request = BroadcastToPlayers {
                    channel: channel.into(),
                    payload: payload.clone(),
                };
                let expected = vec![Call::BroadcastToPlayers(
                    request.channel.clone(),
                    payload.clone(),
                    request.to_bytes(),
                )];
                let accepted = yog_api::net::broadcast_to_players(channel, payload);
                assert_eq!(accepted, response.unwrap_or(false));
                assert_eq!(drain(), expected, "removal broadcast {channel}");
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 24);
    println!("PASS {cases} removal broadcasts, one exact SDK frame each");
}
