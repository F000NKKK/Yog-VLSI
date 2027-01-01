use super::{Camera, graph_coordinates, graph_point};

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
        camera.ys_Pan().x + x * camera.ys_Zoom(),
        camera.ys_Pan().y + y * camera.ys_Zoom(),
    )
}

fn reference_world(camera: Camera, (x, y): (f32, f32)) -> (f32, f32) {
    (
        (x - camera.ys_Pan().x) / camera.ys_Zoom(),
        (y - camera.ys_Pan().y) / camera.ys_Zoom(),
    )
}

fn reference_zoom(camera: Camera, factor: f32, at: (f32, f32)) -> Camera {
    let zoom = (camera.ys_Zoom() * factor).clamp(0.4, 3.0);
    let world = reference_world(camera, at);
    Camera::new(
        zoom,
        graph_point((at.0 - world.0 * zoom, at.1 - world.1 * zoom)),
    )
}

#[test]
fn generated_camera_preserves_binary32_operations_and_limits() {
    assert_eq!(std::mem::size_of::<Camera>(), 12);
    let mut random = 0x243f_6a88_u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        f32::from_bits(random)
    };
    for _ in 0..65_536 {
        let camera = Camera::new(next(), graph_point((next(), next())));
        let at = (next(), next());
        let from = (next(), next());
        let factor = next();
        same_point(
            graph_coordinates(camera.ys_ToLocal(graph_point(at))),
            reference_local(camera, at),
        );
        same_point(
            graph_coordinates(camera.ys_ToWorld(graph_point(at))),
            reference_world(camera, at),
        );
        let zoomed = camera.ys_Zoomed(factor, graph_point(at));
        let expected = reference_zoom(camera, factor, at);
        same_float(zoomed.ys_Zoom(), expected.ys_Zoom());
        same_point(
            (zoomed.ys_Pan().x, zoomed.ys_Pan().y),
            (expected.ys_Pan().x, expected.ys_Pan().y),
        );
        let panned = camera.ys_Panned(graph_point(from), graph_point(at));
        same_float(panned.ys_Zoom(), camera.ys_Zoom());
        same_point(
            (panned.ys_Pan().x, panned.ys_Pan().y),
            (
                camera.ys_Pan().x + at.0 - from.0,
                camera.ys_Pan().y + at.1 - from.1,
            ),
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
        let camera = Camera::ys_Default();
        let at = (-0.0, 256.0);
        let actual = camera.ys_Zoomed(factor, graph_point(at));
        let expected = reference_zoom(camera, factor, at);
        same_float(actual.ys_Zoom(), expected.ys_Zoom());
        same_point(
            (actual.ys_Pan().x, actual.ys_Pan().y),
            (expected.ys_Pan().x, expected.ys_Pan().y),
        );
    }
}
