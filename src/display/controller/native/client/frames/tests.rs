use super::super::super::Facing;
use super::*;

const OVERWORLD: &str = "minecraft:overworld";
const NETHER: &str = "minecraft:the_nether";

fn key(dimension: &str) -> Key {
    (dimension.into(), 1, 2, 3)
}

fn frame(size: u16, version: u64) -> Frame {
    Frame {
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
    assert_eq!(decoded.dimension, NETHER);
    assert_eq!(decoded.pos, original.pos);
    assert_eq!(decoded.version, original.version);
}
