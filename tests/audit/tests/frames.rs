//! The pixel audit a frame at a time (#89): each frame is the last one with the later things left
//! out, so that two frames differ only where something of a later frame is painted, and the last
//! is the plain picture, byte for byte.

use std::io::Cursor;
use tympan_model::figure::Frames;

use crate::support::overlap::{Alone, before_snap};
use crate::support::{generate, passing, setting};
use tympan_engine::fixes::apply;
use tympan_engine::{Options, Outcome, Want, run_frames, run_with};
use tympan_kit::builtin;
use tympan_text::Fonts;

fn drawn(source: &[u8], want: Want, every_frame: bool) -> Outcome {
    let options = Options {
        theme: "",
        want,
        geometry: false,
    };
    let run = if every_frame { run_frames } else { run_with };
    run("figure.toml", source, None, &Alone, &options)
}

/// The figure with a `reveal` on every box, by turns 1, 2 and 3, and the tool's own fix where
/// that says too little.
fn stepped(source: &str) -> Option<String> {
    let mut boxes = 0;
    let mut out = String::new();
    for line in source.lines() {
        out.push_str(line);
        out.push('\n');
        if line.starts_with("[box.") && line.ends_with(']') {
            out.push_str(&format!("reveal = {}\n", boxes % 3 + 1));
            boxes += 1;
        }
    }
    let found = drawn(out.as_bytes(), Want::ReportOnly, false).report;
    let fix = found
        .findings()
        .diagnostics
        .iter()
        .flat_map(|d| &d.fixes)
        .next();
    let fixed = match fix {
        Some(fix) => apply(&out, fix.edits())?,
        None => out,
    };
    let passes = before_snap(fixed.as_bytes());
    (passes.ok()
        && passes
            .content
            .frames
            .as_deref()
            .is_some_and(|f| f.len() > 1))
    .then_some(fixed)
}

fn figures() -> Vec<(String, String)> {
    let seed = setting("AUDIT_SEED", 28);
    let wanted = setting("AUDIT_FRAME_FIGURES", 24) as usize;
    let text = |source: Vec<u8>| String::from_utf8(source).ok();
    let corpus = passing().into_iter();
    let generated = (0..)
        .map(move |i| (format!("generated {seed}/{i}"), generate::numbered(seed, i)))
        .filter_map(|(name, source)| Some((name, stepped(&source)?)))
        .take(wanted);
    corpus
        .filter_map(|(name, source)| Some((name, stepped(&text(source)?)?)))
        .chain(generated)
        .collect()
}

/// Width, height and the bytes of the pixels.
fn decode(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .expect("a PNG");
    let mut data = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut data).expect("a frame");
    data.truncate(info.buffer_size());
    (info.width as usize, info.height as usize, data)
}

#[test]
fn frames_differ_only_where_later_things_are_painted() {
    let kit = builtin("light").expect("a kit");
    let figures = figures();
    assert!(figures.len() > 20, "{}", figures.len());
    for (name, source) in figures {
        let figure = tympan_source::parse("figure.toml", source.as_bytes()).expect("parses");
        let frames = Frames::in_figure(&figure).expect("frames");
        let fonts = Fonts::new(&kit.typography.fonts)
            .with_math(kit.typography.math.filter(|_| figure.settings.math));
        let placed = tympan_layout::layout(&figure, &kit, &fonts).expect("placed");
        let want = Want::Png {
            width: None,
            scale: tympan_engine::Scale::TWO,
            upscale: false,
        };
        let outcome = drawn(source.as_bytes(), want, true);
        let last = outcome.artifact.expect("drawn");
        let plain = drawn(source.as_bytes(), want, false).artifact;
        assert_eq!(plain.as_ref(), Some(&last), "{name}: the last frame");
        assert_eq!(
            outcome.earlier.len() + 1,
            usize::from(frames.count()),
            "{name}"
        );

        let (width, height, whole) = decode(&last);
        let bytes = whole.len() / (width * height);
        let scale = |v: i32| i64::from(v) * width as i64 / i64::from(placed.drawing().width.max(1));
        for (n, earlier) in outcome.earlier.iter().enumerate() {
            let frame = n + 1;
            // Where something later may be painted: its rectangle, and two pixels round it for
            // the snapping and the soft edges.
            let mut later = vec![false; width * height];
            for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
                if usize::from(frames.of(what)) <= frame {
                    continue;
                }
                let r = item.rect;
                let span = |low: i32, high: i32, most: usize| {
                    let low = (scale(low) - 2).max(0) as usize;
                    low..((scale(high) + 3).max(0) as usize).min(most)
                };
                for y in span(r.y0, r.y1, height) {
                    for x in span(r.x0, r.x1, width) {
                        later[y * width + x] = true;
                    }
                }
            }
            let (w, h, part) = decode(earlier);
            assert_eq!((w, h), (width, height), "{name}: one canvas");
            let moved = (0..width * height)
                .find(|&i| !later[i] && part[i * bytes..][..bytes] != whole[i * bytes..][..bytes]);
            assert_eq!(
                moved.map(|i| (i % width, i / width)),
                None,
                "{name}: frame {frame} differs where nothing later is"
            );
            assert_ne!(part, whole, "{name}: frame {frame} shows everything");
        }
    }
}
