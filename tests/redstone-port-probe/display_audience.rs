// The real SDK receives a fresh online list and one entity lookup per
// resolvable player. Preserve traversal order, including callbacks.
use super::{drain, status, Call, YogReply, YogStatus, CALLS};
use std::sync::Mutex;
use yog_api::event::{entity::Info, net::SendToPlayer, player::Online};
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

pub(super) unsafe fn send_reply(bytes: &[u8], reply: *const YogReply) -> YogStatus {
    let Some(request) = SendToPlayer::from_bytes(bytes) else {
        return status::BAD_PAYLOAD;
    };
    assert_eq!(request.to_bytes(), bytes);
    CALLS.lock().unwrap().push(Call::SendToPlayer(
        request.player.clone(),
        request.channel,
        request.payload,
        bytes.to_vec(),
    ));
    let frame = match request.player.as_str() {
        "player:bad" => vec![255],
        "player:unavailable" => return status::NO_HANDLER,
        "player:failed" => return status::FAILED,
        "player:declined" => false.to_bytes(),
        _ => true.to_bytes(),
    };
    unsafe { YogReply::send(reply, &frame) };
    status::OK
}

pub(super) fn removals() {
    let all = [
        "player:live",
        "player:declined",
        "玩家🌍",
        "player:bad",
        "player:unavailable",
        "player:failed",
        "player:live",
    ];
    let mut cases = 0;
    let mut calls = 0;
    for list in [
        Ok(Vec::new()),
        Ok(all.iter().map(|name| (*name).into()).collect()),
        Ok(all.iter().rev().map(|name| (*name).into()).collect()),
        Err(true),
        Err(false),
    ] {
        *PLAYERS.lock().unwrap() = list;
        for channel in ["yog-vlsi:display_frame_v3", "测试🌍"] {
            for payload in [vec![], vec![0, 127, 128, 255], (0..=255).collect()] {
                for player in yog_api::event::player::online() {
                    yog_api::event::net::send_to_player(&player, channel, &payload);
                }
                let expected = drain();
                yog_script_native::ys_BroadcastRemoval(channel, &payload);
                assert_eq!(drain(), expected, "removal broadcast {channel}");
                calls += expected.len();
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 30);
    assert_eq!(calls, 114);
    println!("PASS {cases} removal broadcasts, {calls} exact ordered SDK frames");
}
