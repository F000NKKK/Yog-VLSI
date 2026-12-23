//! Host-side comparison of actual Yog Script with the unchanged native GPU.
//! This exercises the interpreter, not the production JVM or its service bus.

#[cfg(test)]
#[path = "../../../src/gpu/mod.rs"]
mod gpu;

#[cfg(test)]
mod tests {
    use super::gpu::{self, Op};
    use yog_script_analyze::{check, system};
    use yog_script_run::{Interp, Program, Value};

    const SCRIPT: &str = include_str!("../fixtures/GpuRaster2D.ys");

    fn encoded(ops: &[Op]) -> Vec<Value> {
        ops.iter()
            .flat_map(|op| {
                let row = match *op {
                    Op::Clear { color, .. } => [0, 0, 0, 0, 0, i64::from(color)],
                    Op::Pixel { x, y, color } => {
                        [3, i64::from(x), i64::from(y), 0, 0, i64::from(color)]
                    }
                    Op::Line {
                        from: (x, y),
                        to: (x1, y1),
                        color,
                    } => [
                        4,
                        i64::from(x),
                        i64::from(y),
                        i64::from(x1),
                        i64::from(y1),
                        i64::from(color),
                    ],
                    Op::Draw(_) => panic!("3D draw does not belong to the 2D kernel"),
                };
                row.into_iter().map(Value::Int)
            })
            .collect()
    }

    fn channels(color: u8) -> [u8; 4] {
        [
            ((u16::from(color >> 5) * 255) / 7) as u8,
            ((u16::from((color >> 2) & 7) * 255) / 7) as u8,
            ((u16::from(color & 3) * 255) / 3) as u8,
            255,
        ]
    }

    fn compare(ops: &[Op]) {
        let (w, h, expected) = gpu::render(ops, 0.0);
        let checked = check("GpuRaster2D.ys", SCRIPT);
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        let program = Program::of(&[&system::DECLS, &checked.file.decls]);
        let result = Interp::new(&program)
            .call(
                "Render2D",
                vec![
                    Value::Int(i64::from(w)),
                    Value::Int(i64::from(h)),
                    Value::list(encoded(ops)),
                ],
            )
            .expect("render");
        let Value::List(pixels) = result else {
            panic!("expected a pixel array")
        };
        let actual: Vec<u8> = pixels
            .borrow()
            .iter()
            .flat_map(|p| {
                let Value::Int(n) = p else {
                    panic!("noninteger RGB332")
                };
                channels(u8::try_from(*n).expect("RGB332 range"))
            })
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn full_palette_and_overwrites() {
        let mut ops = vec![Op::Clear {
            color: 234,
            width: 16,
            height: 16,
        }];
        for color in 0..=u8::MAX {
            ops.push(Op::Pixel {
                x: u16::from(color % 16),
                y: u16::from(color / 16),
                color,
            });
        }
        compare(&ops);
        ops.extend([
            Op::Clear {
                color: 63,
                width: 1024,
                height: 1024,
            },
            Op::Pixel {
                x: 2,
                y: 3,
                color: 8,
            },
        ]);
        compare(&ops); // first CLEAR's dimensions remain authoritative
    }

    #[test]
    fn all_line_octants_clipping_and_degenerate_lines() {
        let mut ops = vec![Op::Clear {
            color: 0,
            width: 17,
            height: 17,
        }];
        for (i, end) in [
            (16, 8),
            (16, 12),
            (12, 16),
            (8, 16),
            (4, 16),
            (0, 12),
            (0, 8),
            (0, 4),
            (4, 0),
            (8, 0),
            (12, 0),
            (16, 4),
            (8, 8),
            (20, 13),
        ]
        .into_iter()
        .enumerate()
        {
            ops.push(Op::Line {
                from: (8, 8),
                to: end,
                color: (i + 1) as u8,
            });
            compare(&ops);
            ops.push(Op::Line {
                from: end,
                to: (8, 8),
                color: (i + 40) as u8,
            });
            compare(&ops);
        }
        compare(&[
            Op::Clear {
                color: 6,
                width: 1,
                height: 1024,
            },
            Op::Line {
                from: (0, 1023),
                to: (0, 0),
                color: 255,
            },
        ]);
    }

    #[test]
    fn generated_java_is_accepted_by_the_compiler_backend() {
        let checked = check("GpuRaster2D.ys", SCRIPT);
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        let generated = yog_script_java::compile("GpuRaster2D.ys", SCRIPT, &checked, "vlsi.parity")
            .unwrap_or_else(|problems| panic!("{problems:#?}"));
        assert!(generated.source.contains("Render2D"));
        assert!(generated.source.contains("Line"));
    }

    #[test]
    fn randomized_frames_match_every_pixel() {
        let mut seed = 0x7d57_5961u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for _ in 0..64 {
            let width = (next() % 32 + 1) as u16;
            let height = (next() % 32 + 1) as u16;
            let mut ops = vec![Op::Clear {
                color: next() as u8,
                width,
                height,
            }];
            for _ in 0..20 {
                let a = ((next() % 64) as u16, (next() % 64) as u16);
                let b = ((next() % 64) as u16, (next() % 64) as u16);
                let color = next() as u8;
                ops.push(if next() % 2 == 0 {
                    Op::Pixel {
                        x: a.0,
                        y: a.1,
                        color,
                    }
                } else {
                    Op::Line {
                        from: a,
                        to: b,
                        color,
                    }
                });
            }
            compare(&ops);
        }
    }

    #[test]
    fn malformed_batches_are_rejected() {
        let checked = check("GpuRaster2D.ys", SCRIPT);
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        let program = Program::of(&[&system::DECLS, &checked.file.decls]);
        for (w, h, row) in [
            (0, 1, vec![]),
            (1, 1025, vec![]),
            (1, 1, vec![1]),
            (1, 1, vec![1, 0, 0, 0, 0, 0]),
            (1, 1, vec![4, 0, 0, 65536, 0, 1]),
            (1, 1, vec![3, 0, 0, 0, 0, 256]),
        ] {
            let result = Interp::new(&program)
                .call(
                    "Render2D",
                    vec![
                        Value::Int(w),
                        Value::Int(h),
                        Value::list(row.into_iter().map(Value::Int).collect()),
                    ],
                )
                .expect("render");
            let Value::List(pixels) = result else {
                panic!("expected a pixel array")
            };
            assert!(pixels.borrow().is_empty());
        }
    }
}
