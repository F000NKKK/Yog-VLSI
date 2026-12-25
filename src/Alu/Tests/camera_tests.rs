use super::Camera;

fn same_float(actual: f32, expected: f32) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

fn same_point(actual: (f32, f32), expected: (f32, f32)) {
    same_float(actual.0, expected.0);
    same_float(actual.1, expected.1);
}

fn reference_local(camera: Camera, (x, y): (f32, f32)) -> (f32, f32) {
    (
        camera.pan.0 + x * camera.zoom,
        camera.pan.1 + y * camera.zoom,
    )
}

fn reference_world(camera: Camera, (x, y): (f32, f32)) -> (f32, f32) {
    (
        (x - camera.pan.0) / camera.zoom,
        (y - camera.pan.1) / camera.zoom,
    )
}

fn reference_zoom(camera: Camera, factor: f32, at: (f32, f32)) -> Camera {
    let zoom = (camera.zoom * factor).clamp(0.4, 3.0);
    let world = reference_world(camera, at);
    Camera {
        zoom,
        pan: (at.0 - world.0 * zoom, at.1 - world.1 * zoom),
    }
}

#[test]
fn generated_camera_preserves_binary32_operations_and_limits() {
    let mut random = 0x243f_6a88_u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        f32::from_bits(random)
    };
    for _ in 0..65_536 {
        let camera = Camera {
            zoom: next(),
            pan: (next(), next()),
        };
        let at = (next(), next());
        let from = (next(), next());
        let factor = next();
        same_point(camera.to_local(at), reference_local(camera, at));
        same_point(camera.to_world(at), reference_world(camera, at));
        let zoomed = camera.zoomed(factor, at);
        let expected = reference_zoom(camera, factor, at);
        same_float(zoomed.zoom, expected.zoom);
        same_point(zoomed.pan, expected.pan);
        let panned = camera.panned(from, at);
        same_float(panned.zoom, camera.zoom);
        same_point(
            panned.pan,
            (camera.pan.0 + at.0 - from.0, camera.pan.1 + at.1 - from.1),
        );
    }
    for factor in [
        f32::NEG_INFINITY,
        -0.0,
        0.0,
        0.4,
        1.0,
        3.0,
        f32::INFINITY,
        f32::NAN,
    ] {
        let camera = Camera::default();
        let at = (-0.0, 256.0);
        let actual = camera.zoomed(factor, at);
        let expected = reference_zoom(camera, factor, at);
        same_float(actual.zoom, expected.zoom);
        same_point(actual.pan, expected.pan);
    }
}
