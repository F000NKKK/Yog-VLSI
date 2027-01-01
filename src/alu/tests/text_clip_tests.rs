use super::{Canvas2D, ClippedCanvas, TEXT_H};
use yog_api::ui::{Rect, Vec2};

// Independent historical 0.5-pixel tolerance, not the implementation constant.
const SLACK: f32 = 0.5;
use std::cell::RefCell;
use std::hint::black_box;
use std::time::Instant;

type TextCall = (String, u32, u32, u32, u32);

#[derive(Default)]
struct Recorder {
    widths: RefCell<Vec<String>>,
    text: RefCell<Vec<TextCall>>,
}

fn measured(text: &str) -> f32 {
    // Deliberately non-additive widths, like a kerning-aware host.
    text.chars()
        .map(|ch| if ch.is_ascii() { 5.0 } else { 7.0 })
        .sum::<f32>()
        - if text.contains("AV") { 2.0 } else { 0.0 }
}

impl Canvas2D for Recorder {
    fn fill(&self, _: Vec2, _: Vec2, _: u32) {}
    fn text(&self, text: &str, at: Vec2, scale: f32, color: u32) {
        let (x, y) = (at.x, at.y);
        self.text.borrow_mut().push((
            text.to_owned(),
            x.to_bits(),
            y.to_bits(),
            scale.to_bits(),
            color,
        ));
    }
    fn measure(&self, text: &str) -> f32 {
        self.widths.borrow_mut().push(text.to_owned());
        measured(text)
    }
}

/// Independent reference copied from the old text draw path.
fn previous(canvas: &dyn Canvas2D, text: &str, x: f32, y: f32, scale: f32, color: u32) {
    let bounds = Rect::new(10.0, 4.0, 70.0, 32.0);
    if y < bounds.y - SLACK || y + TEXT_H * scale > bounds.bottom() + SLACK {
        return;
    }
    let width = |t: &str| canvas.measure(t) * scale;
    let (mut start, mut x) = (0, x);
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let byte = |k: usize| chars.get(k).map_or(text.len(), |(i, _)| *i);
    while x < bounds.x - SLACK && start < chars.len() {
        let (i, c) = chars[start];
        x += width(&text[i..i + c.len_utf8()]);
        start += 1;
    }
    let from = byte(start);
    let mut end = chars.len();
    while end > start && x + width(&text[from..byte(end)]) > bounds.right() + SLACK {
        end -= 1;
    }
    if end > start {
        canvas.text(&text[from..byte(end)], Vec2::new(x, y), scale, color);
    }
}

fn clip(canvas: &dyn Canvas2D) -> ClippedCanvas<'_> {
    ClippedCanvas::new(canvas, Rect::new(10.0, 4.0, 70.0, 32.0), TEXT_H)
}

#[test]
fn clipping_preserves_unicode_and_identical_host_width_calls() {
    for text in [
        "",
        "AV",
        "ASCII label",
        "Входы: АЛУ",
        "Aé漢🙂V",
        "а\u{301}б\u{306}в",
        "Смешанный длинный AV сигнал 🔌",
    ] {
        for x in [
            -100.0,
            -5.0,
            9.49,
            9.5,
            10.0,
            40.0,
            80.0,
            81.0,
            100.0,
            f32::NAN,
        ] {
            for y in [0.0, 3.49, 3.5, 4.0, 20.0, 36.0] {
                for scale in [0.25, 0.75, 1.0, 1.75, 2.5] {
                    let before = Recorder::default();
                    let after = Recorder::default();
                    previous(&before, text, x, y, scale, 0xffabcdef);
                    clip(&after).text(text, Vec2::new(x, y), scale, 0xffabcdef);
                    assert_eq!(
                        *before.text.borrow(),
                        *after.text.borrow(),
                        "{text:?} {x} {y} {scale}"
                    );
                    assert_eq!(
                        *before.widths.borrow(),
                        *after.widths.borrow(),
                        "{text:?} {x} {y} {scale}"
                    );
                }
            }
        }
    }
}

#[test]
fn clipping_rejects_non_numeric_vertical_spans_before_measuring() {
    let recorder = Recorder::default();
    let c = clip(&recorder);
    c.text("invalid origin", Vec2::new(20.0, f32::NAN), 1.0, u32::MAX);
    c.text("invalid height", Vec2::new(20.0, 10.0), f32::NAN, u32::MAX);
    assert!(recorder.text.borrow().is_empty());
    assert!(recorder.widths.borrow().is_empty());
}

struct TimingCanvas;
impl Canvas2D for TimingCanvas {
    fn fill(&self, _: Vec2, _: Vec2, _: u32) {}
    fn text(&self, text: &str, at: Vec2, scale: f32, color: u32) {
        let (x, y) = (at.x, at.y);
        black_box((text, x, y, scale, color));
    }
    fn measure(&self, text: &str) -> f32 {
        measured(black_box(text))
    }
}

#[test]
#[ignore = "local timing, not a CI assertion"]
fn text_clipping_cost() {
    let c = clip(&TimingCanvas);
    let variants = [
        ("visible", "Входы AV", 20.0),
        ("clipped", "Длинная надпись AV графа", -10.0),
    ];
    for (name, text, x) in variants {
        let mut timings = [Vec::new(), Vec::new()];
        for trial in 0..7 {
            for mode in [trial % 2, 1 - trial % 2] {
                let start = Instant::now();
                const N: usize = 65_536;
                for _ in 0..N {
                    if mode == 0 {
                        previous(
                            black_box(&TimingCanvas),
                            black_box(text),
                            black_box(x),
                            8.0,
                            1.0,
                            u32::MAX,
                        );
                    } else {
                        black_box(&c).text(
                            black_box(text),
                            Vec2::new(black_box(x), 8.0),
                            1.0,
                            u32::MAX,
                        );
                    }
                }
                timings[mode].push(start.elapsed().as_nanos() as f64 / N as f64);
            }
        }
        for values in &mut timings {
            values.sort_by(f64::total_cmp);
        }
        println!(
            "{name}: {:.2} -> {:.2} ns/label",
            timings[0][3], timings[1][3]
        );
    }
}
