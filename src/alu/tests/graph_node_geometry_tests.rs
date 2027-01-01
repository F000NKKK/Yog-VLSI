use yog_api::graphics::Vec2;
use yog_script_native::{YsGraphCamera, YsGraphNodeGeometry};

#[test]
fn graph_node_geometry_preserves_projected_bounds_and_hit_regions() {
    for zoom in [0.4f32, 0.6, 1.0, 1.25, 2.0, 3.0] {
        for pan in [
            Vec2::new(-512.5, 92.5),
            Vec2::new(0.0, 0.0),
            Vec2::new(17.25, -14.875),
        ] {
            let camera = YsGraphCamera::new(zoom, pan);
            for origin in [Vec2::new(-8.125, -4.5), Vec2::new(1.0, 37.25)] {
                for size in [Vec2::new(10.0, 12.0), Vec2::new(50.125, 64.75)] {
                    let header = 10.0;
                    let grip = 4.0;
                    let actual =
                        YsGraphNodeGeometry::new(origin, size, header, 1.0).ys_Project(camera);
                    let x = origin.x * zoom + pan.x;
                    let y = origin.y * zoom + pan.y;
                    let w = size.x * zoom;
                    let h = size.y * zoom;
                    let head = header * zoom;
                    assert_eq!(actual.ys_Origin(), Vec2::new(x, y));
                    assert_eq!(actual.ys_Size(), Vec2::new(w, h));
                    assert_eq!(actual.ys_Header(), head);
                    assert_eq!(actual.ys_Scale(), zoom);
                    for px in [x - 0.1, x, x + w / 2.0, x + w, x + w + 0.1, f32::NAN] {
                        for py in [
                            y - 0.1,
                            y,
                            y + head,
                            y + head + 0.1,
                            y + h - grip * zoom - 1.0,
                            y + h,
                            y + h + 1.0,
                            y + h + 1.1,
                            f32::NAN,
                        ] {
                            let at = Vec2::new(px, py);
                            let horizontal = px >= x && px <= x + w;
                            assert_eq!(
                                actual.ys_Contains(at),
                                horizontal && py >= y && py <= y + h
                            );
                            assert_eq!(
                                actual.ys_ContainsHeader(at),
                                horizontal && py >= y && py <= y + head
                            );
                            assert_eq!(
                                actual.ys_ContainsGrip(at, grip),
                                horizontal && py >= y + h - grip * zoom - 1.0 && py <= y + h + 1.0
                            );
                        }
                    }
                }
            }
        }
    }
}
