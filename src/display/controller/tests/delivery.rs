use std::cell::RefCell;
use yog_api::{BlockPos, Point};
use yog_script_native::YsDisplayDeliveryService;

#[test]
fn frame_delivery_matches_the_historical_visibility_ledger_and_age() {
    let ticks = [0, 1, 19, 20, 21, 40, u64::MAX - 15, u64::MAX];
    let times = [0, 1, 19, 20, u64::MAX - 1, u64::MAX];
    let mut cases = 0;
    for tick in ticks {
        let service = YsDisplayDeliveryService::new(tick);
        for size in [1u16, 8, 1024] {
            let reach = 160.0 + f64::from(size);
            for (dx, dy, dz) in [
                (0.0, 0.0, 0.0),
                (reach, 0.0, 0.0),
                (reach + 1.0, 0.0, 0.0),
                (0.0, -reach, 0.0),
                (0.0, 0.0, reach),
                (reach, reach, 0.0),
                (f64::NAN, 0.0, 0.0),
                (0.0, f64::INFINITY, 0.0),
            ] {
                let (x, y, z) = (-300, 64, 190);
                let px = f64::from(x) + dx;
                let py = f64::from(y) + f64::from(size) / 2.0 + dy;
                let pz = f64::from(z) + dz;
                for viewer_dim in ["overworld", "nether"] {
                    for same in [false, true] {
                        for shown in times {
                            let mut expected = Vec::new();
                            let outside = viewer_dim != "overworld"
                                || dx * dx + dy * dy + dz * dz > reach * reach;
                            let visible = !outside;
                            let publish = visible && (!same || tick.is_multiple_of(20));
                            if visible {
                                expected.push(None);
                                if publish {
                                    expected.push(Some(tick.saturating_sub(shown)));
                                }
                            }
                            let trace = RefCell::new(Vec::new());
                            let actual = service.ys_Deliver(
                                "overworld",
                                viewer_dim,
                                BlockPos::new(x, y, z),
                                i32::from(size),
                                Point {
                                    x: px,
                                    y: py,
                                    z: pz,
                                },
                                shown,
                                || {
                                    trace.borrow_mut().push(None);
                                    same
                                },
                                |age| trace.borrow_mut().push(Some(age)),
                            );
                            assert_eq!((actual, trace.into_inner()), (publish, expected));
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 4608);
}
