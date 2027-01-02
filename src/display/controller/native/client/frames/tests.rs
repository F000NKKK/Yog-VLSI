use super::super::super::Facing;
use super::*;

const OVERWORLD: &str = "minecraft:overworld";
const NETHER: &str = "minecraft:the_nether";

fn key(dimension: &str) -> Key {
    (dimension.into(), 1, 2, 3)
}

fn frame(size: u16, version: u64) -> Frame {
    Frame {
        epoch: (1, 2),
        instance: 1,
        dimension: OVERWORLD.into(),
        pos: (1, 2, 3),
        facing: Facing::N,
        size,
        version,
        age: u64::MAX,
        ops: vec![],
    }
}

#[test]
fn removing_last_picture_retires_texture_exactly_once() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    cache.receive(frame(8, 1), now);
    cache.visible.get_mut(&key(OVERWORLD)).unwrap().texture = Some(Texture { handle: 42 });
    cache.receive(frame(0, 1), now);
    cache.receive(frame(0, 1), now);
    cache.expire(now + FORGET_AFTER);
    assert!(cache.visible.is_empty());
    assert_eq!(
        cache
            .retired
            .drain(..)
            .map(|t| t.handle)
            .collect::<Vec<_>>(),
        vec![42]
    );
    assert!(cache.retired.is_empty());
}

#[test]
fn replacement_preserves_texture_until_render_or_expiry() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    cache.receive(frame(8, 1), now);
    cache.visible.get_mut(&key(OVERWORLD)).unwrap().texture = Some(Texture { handle: 17 });
    cache.receive(frame(8, 2), now);
    assert!(cache.retired.is_empty());
    assert_eq!(cache.visible[&key(OVERWORLD)].texture.unwrap().handle, 17);
    cache.receive(frame(8, 2), now + Duration::from_secs(1));
    cache.expire(now + FORGET_AFTER);
    assert!(cache.retired.is_empty());
    cache.expire(now + FORGET_AFTER + Duration::from_secs(1));
    assert!(cache.visible.is_empty());
    assert_eq!(cache.retired.len(), 1);
    assert_eq!(cache.retired[0].handle, 17);
}

#[test]
fn a_foreign_dimension_tombstone_does_not_remove_the_current_picture() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    cache.receive(frame(8, 1), now);
    let mut foreign = frame(8, 1);
    foreign.dimension = NETHER.into();
    cache.receive(foreign.clone(), now);
    cache.visible.get_mut(&key(OVERWORLD)).unwrap().texture = Some(Texture { handle: 12 });
    cache.visible.get_mut(&key(NETHER)).unwrap().texture = Some(Texture { handle: 34 });
    foreign.size = 0;
    cache.receive(foreign, now);
    assert!(cache.visible.contains_key(&key(OVERWORLD)));
    assert!(!cache.visible.contains_key(&key(NETHER)));
    assert_eq!(
        cache.retired.iter().map(|t| t.handle).collect::<Vec<_>>(),
        vec![34]
    );
    cache.retain_dimension(Some(NETHER));
    assert!(cache.visible.is_empty());
    assert_eq!(
        cache.retired.iter().map(|t| t.handle).collect::<Vec<_>>(),
        vec![34, 12]
    );
}

#[test]
fn world_selection_removes_only_other_dimensions_and_disconnect_clears_all() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    cache.receive(frame(8, 1), now);
    let mut foreign = frame(8, 1);
    foreign.dimension = NETHER.into();
    cache.receive(foreign, now);
    cache.visible.get_mut(&key(OVERWORLD)).unwrap().texture = Some(Texture { handle: 1 });
    cache.visible.get_mut(&key(NETHER)).unwrap().texture = Some(Texture { handle: 2 });
    cache.retain_dimension(Some(NETHER));
    assert_eq!(cache.visible.len(), 1);
    assert!(cache.visible.contains_key(&key(NETHER)));
    cache.retain_dimension(None);
    cache.retain_dimension(None);
    assert!(cache.visible.is_empty());
    assert_eq!(
        cache.retired.iter().map(|t| t.handle).collect::<Vec<_>>(),
        vec![1, 2]
    );
}

#[test]
fn wire_frame_keeps_dimension_identity() {
    let mut original = frame(8, 1);
    original.dimension = NETHER.into();
    let encoded = yog_api::yog_data::to_bytes(&original);
    let decoded = yog_api::yog_data::read_bytes::<Frame>(&encoded).unwrap();
    assert_eq!(decoded.epoch, original.epoch);
    assert_eq!(decoded.instance, original.instance);
    assert_eq!(decoded.dimension, NETHER);
    assert_eq!(decoded.pos, original.pos);
    assert_eq!(decoded.version, original.version);
}

#[test]
fn a_new_incarnation_replaces_equal_version_and_ignores_old_frames() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    let mut original = frame(8, 41);
    original.ops = vec![gpu::Op::Pixel {
        x: 1,
        y: 1,
        color: 3,
    }];
    cache.receive(original.clone(), now);
    let mut replacement = original.clone();
    replacement.instance += 1;
    replacement.ops = vec![gpu::Op::Pixel {
        x: 2,
        y: 2,
        color: 5,
    }];
    cache.visible.get_mut(&key(OVERWORLD)).unwrap().texture = Some(Texture { handle: 19 });
    cache.receive(replacement.clone(), now + Duration::from_secs(1));
    let shown = &cache.visible[&key(OVERWORLD)];
    assert_eq!(shown.frame.ops, replacement.ops);
    assert_eq!(shown.frame.instance, replacement.instance);
    assert_eq!(shown.texture.unwrap().handle, 19);
    assert!(shown.playback.ys_NeedsRedraw(cache.timestamp(now)));
    original.version += 1;
    cache.receive(original.clone(), now);
    original.size = 0;
    cache.receive(original, now);
    assert_eq!(cache.visible[&key(OVERWORLD)].frame.ops, replacement.ops);
    assert!(cache.retired.is_empty());
}

#[test]
fn tombstone_prevents_resurrection_until_fresh_incarnation() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    let mut old = frame(8, 16);
    cache.receive(old.clone(), now);
    let mut gone = old.clone();
    gone.size = 0;
    cache.receive(gone.clone(), now);
    cache.receive(old.clone(), now);
    old.version += 1;
    cache.receive(old.clone(), now);
    assert!(cache.visible.is_empty());
    assert!(cache.has_cached_frames());
    old.instance += 1;
    old.version = 0;
    cache.receive(old.clone(), now);
    cache.receive(gone, now);
    assert_eq!(cache.visible[&key(OVERWORLD)].frame.instance, old.instance);
    let mut stale_version = old.clone();
    old.version = 2;
    cache.receive(old.clone(), now);
    stale_version.version = 1;
    cache.receive(stale_version, now);
    assert_eq!(cache.visible[&key(OVERWORLD)].frame.version, 2);
    old.size = 0;
    cache.receive(old, now);
    cache.expire(now + FORGET_AFTER);
    assert!(!cache.has_cached_frames());
}

#[test]
fn new_server_epoch_releases_old_textures_and_accepts_reused_counter() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    let mut old = frame(8, 100);
    old.instance = 100;
    cache.receive(old, now);
    cache.visible.get_mut(&key(OVERWORLD)).unwrap().texture = Some(Texture { handle: 7 });
    let mut next = frame(8, 0);
    next.epoch = (3, 4);
    cache.receive(next.clone(), now);
    assert_eq!(cache.visible[&key(OVERWORLD)].frame.epoch, next.epoch);
    assert_eq!(cache.visible[&key(OVERWORLD)].frame.instance, 1);
    assert_eq!(
        cache.retired.iter().map(|t| t.handle).collect::<Vec<_>>(),
        vec![7]
    );
    next.size = 0;
    cache.receive(next.clone(), now);
    assert!(cache.has_cached_frames());
    cache.retain_dimension(None);
    assert!(!cache.has_cached_frames());
    next.size = 8;
    cache.receive(next, now);
    assert!(cache.visible.contains_key(&key(OVERWORLD)));
}

#[test]
fn frame_stamp_matches_legacy_delivery_rules() {
    // Includes unsigned values above i64::MAX and reused counters after a new
    // incarnation; no signed casts or packet copies are involved.
    let instances = [0, 1, 2, i64::MAX as u64 + 1, u64::MAX];
    let versions = [0, 1, i64::MAX as u64 + 1, u64::MAX];
    let sizes = [0, 1, 8, 1024, u16::MAX];
    let faces = [Facing::N, Facing::S, Facing::E, Facing::W];
    let mut checked = 0;
    for instance in instances {
        for version in versions {
            for size in sizes {
                for facing in faces {
                    let mut incoming = frame(size, version);
                    incoming.instance = instance;
                    incoming.facing = facing;
                    let stamp = incoming.delivery_stamp();
                    assert_eq!(stamp.ys_IsRemoval(), size == 0);
                    assert!(stamp.ys_Accepts(None, None));
                    for old_instance in instances {
                        assert_eq!(
                            stamp.ys_Accepts(None, Some(old_instance)),
                            old_instance < instance,
                        );
                        for old_version in versions {
                            for old_size in sizes {
                                for old_facing in faces {
                                    let previous = yog_script_native::YsDisplayFrameStamp::new(
                                        old_instance,
                                        old_version,
                                        old_size,
                                        old_facing as u8,
                                    );
                                    assert_eq!(
                                        stamp.ys_Accepts(Some(previous), None),
                                        old_instance <= instance,
                                    );
                                    assert_eq!(
                                        stamp.ys_IsStale(previous),
                                        old_instance == instance && old_version > version,
                                    );
                                    assert_eq!(
                                        stamp.ys_Matches(previous),
                                        (instance, version, size, facing)
                                            == (old_instance, old_version, old_size, old_facing),
                                    );
                                    for removed in instances {
                                        assert_eq!(
                                            stamp.ys_Accepts(Some(previous), Some(removed)),
                                            old_instance <= instance && removed < instance,
                                        );
                                        checked += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 800_000);
}

#[test]
fn duplicate_delivery_keeps_animation_origin_and_new_version_restarts_it() {
    let mut cache = DisplayFrames::default();
    let now = Instant::now();
    let mut picture = frame(8, 1);
    picture.age = 20;
    picture.ops.push(gpu::Op::Draw(gpu::Draw {
        mode: gpu::mode::LINES,
        color: 255,
        turn: [0; 3],
        spin: [1, 0, 0],
        scale: 32,
        vertices: vec![],
        indices: vec![],
    }));
    cache.receive(picture.clone(), now);
    let at = cache.timestamp(now);
    let show = cache.visible.get_mut(&key(OVERWORLD)).unwrap();
    show.playback.ys_Refresh(
        at,
        20.0,
        |_| 0.0,
        |ticks| {
            assert_eq!(ticks, 20.0);
            1.0
        },
    );

    // A heartbeat carries a newer age but the same picture identity.
    // It may extend the lifetime, not restart animation or invalidate the texture.
    let later = now + Duration::from_secs(2);
    picture.age = 999;
    cache.receive(picture.clone(), later);
    let at = cache.timestamp(later);
    let show = cache.visible.get_mut(&key(OVERWORLD)).unwrap();
    assert_eq!(show.playback.ys_Elapsed(at), 2_000_000_000);
    show.playback.ys_Refresh(
        at,
        20.0,
        |ns| Duration::from_nanos(ns).as_secs_f32(),
        |ticks| {
            assert_eq!(ticks, 60.0);
            2.0
        },
    );
    let at = cache.timestamp(later + Duration::from_secs(1));
    assert!(!cache.visible[&key(OVERWORLD)].playback.ys_IsExpired(at));

    picture.version += 1;
    picture.age = 5;
    let replacement = later + Duration::from_millis(1);
    cache.receive(picture, replacement);
    let at = cache.timestamp(replacement);
    let show = cache.visible.get_mut(&key(OVERWORLD)).unwrap();
    assert_eq!(show.playback.ys_Elapsed(at), 0);
    assert!(show.playback.ys_NeedsRedraw(at));
    show.playback.ys_Refresh(
        at,
        20.0,
        |_| 0.0,
        |ticks| {
            assert_eq!(ticks, 5.0);
            1.0
        },
    );
}
