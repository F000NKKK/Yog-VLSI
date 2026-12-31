use super::super::super::Facing;
use super::*;

fn frame(size: u16, version: u64) -> Frame {
    Frame {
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
    cache.visible.get_mut(&(1, 2, 3)).unwrap().texture = Some(Texture { handle: 42 });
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
    cache.visible.get_mut(&(1, 2, 3)).unwrap().texture = Some(Texture { handle: 17 });
    cache.receive(frame(8, 2), now);
    assert!(cache.retired.is_empty());
    assert_eq!(cache.visible[&(1, 2, 3)].texture.unwrap().handle, 17);
    cache.receive(frame(8, 2), now + Duration::from_secs(1));
    cache.expire(now + FORGET_AFTER);
    assert!(cache.retired.is_empty());
    cache.expire(now + FORGET_AFTER + Duration::from_secs(1));
    assert!(cache.visible.is_empty());
    assert_eq!(cache.retired.len(), 1);
    assert_eq!(cache.retired[0].handle, 17);
}
