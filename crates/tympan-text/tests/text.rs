//! The measured rectangle of a run contains its ink, shaping and outlines use one location of
//! a variable font, and a font file can do no worse than be refused.
//!
//! The containment test does not take the crate's word for where the ink is: it draws every
//! glyph itself with skrifa, at a location it computes itself from the axes, and compares the
//! unrounded points with `Run::ink` without rounding anything. A Bezier curve lies inside the
//! hull of its points, so points inside mean curves inside.

use skrifa::instance::{Location, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::kit::{Feature, FontData, FontId, TextStyle};
use tympan_model::text::{Measure, MissingChar, Outlines, Run, TextError};
use tympan_text::Fonts;

const SANS: &[u8] = include_bytes!("fonts/DMSans-Variable.ttf");

fn fonts_of(bytes: &[u8]) -> Fonts {
    Fonts::new(&[FontData {
        id: FontId(0),
        bytes: bytes.to_vec(),
    }])
}

fn style(size: i32, weight: u16) -> TextStyle {
    TextStyle {
        font: FontId(0),
        size: size * 1024,
        weight,
        optical_size: None,
        tracking: 0,
        features: Vec::new(),
        line_height: size * 1500,
        uppercase: false,
        wrap_width: None,
        fallbacks: Vec::new(),
        mono: None,
        italic: None,
    }
}

fn feature(tag: &str, value: u32) -> Feature {
    Feature::new(tag, value).unwrap()
}

/// Every point of a glyph as skrifa draws it, unrounded.
#[derive(Default)]
struct Points(Vec<(f32, f32)>);

impl OutlinePen for Points {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.extend([(cx, cy), (x, y)]);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0.extend([(ax, ay), (bx, by), (x, y)]);
    }
    fn close(&mut self) {}
}

/// The location of a run's cut, worked out from the font's axes and `avar`.
fn location(run: &Run) -> Location {
    let optical = f64::from(run.instance.optical_size) / 1024.0;
    FontRef::new(SANS).unwrap().axes().location([
        ("wght", f32::from(run.instance.weight)),
        ("opsz", optical as f32),
    ])
}

fn raw_points(run: &Run, glyph: u16) -> Vec<(f32, f32)> {
    let font = FontRef::new(SANS).unwrap();
    let location = location(run);
    let mut points = Points::default();
    font.outline_glyphs()
        .get(GlyphId::from(glyph))
        .unwrap()
        .draw(
            DrawSettings::unhinted(Size::unscaled(), &location),
            &mut points,
        )
        .unwrap();
    points.0
}

fn path_points(commands: &[PathCommand]) -> Vec<Point> {
    let mut points = Vec::new();
    for command in commands {
        match *command {
            PathCommand::MoveTo(a) | PathCommand::LineTo(a) => points.push(a),
            PathCommand::QuadTo(a, b) => points.extend([a, b]),
            PathCommand::CubicTo(a, b, c) => points.extend([a, b, c]),
            PathCommand::Close => {}
        }
    }
    points
}

/// Asserts that the run's rectangle holds both the font's points and the path export draws
/// before its heights are fitted (`tests/heights.rs` has the fitted ones), and is no looser than
/// a font unit and a sub-unit on any side.
fn assert_contains_ink(fonts: &Fonts, run: &Run, label: &str) {
    // Both sides are multiplied by upem, so nothing is divided. Every value is an f32 point
    // plus a small integer times an integer below 2^24, which f64 holds exactly.
    let size = f64::from(run.size);
    let upem = f64::from(run.upem);
    let [x0, y0, x1, y1] = [
        run.unfitted.x0,
        run.unfitted.y0,
        run.unfitted.x1,
        run.unfitted.y1,
    ]
    .map(|v| f64::from(v) * upem);
    let mut hull: Option<[f64; 4]> = None;
    for glyph in &run.glyphs {
        let (gx, gy) = (f64::from(glyph.x), f64::from(glyph.y));
        let outline = fonts.outline(run.instance, glyph.id).unwrap();
        let drawn = path_points(&outline.commands)
            .into_iter()
            .map(|p| (f64::from(p.x), f64::from(p.y)));
        let raw = raw_points(run, glyph.id);
        assert_eq!(
            raw.len(),
            path_points(&outline.commands).len(),
            "{label}: the two drawings differ in shape"
        );
        let raw = raw.into_iter().map(|(x, y)| (f64::from(x), f64::from(y)));
        for (px, py) in raw.chain(drawn) {
            let x = (gx + px) * size;
            let y = -(gy + py) * size;
            assert!(
                x0 <= x && x <= x1 && y0 <= y && y <= y1,
                "{label}: {:?} glyph {} point ({px}, {py}) is outside {:?}",
                run.text,
                glyph.id,
                run.unfitted
            );
            let h = hull.get_or_insert([x, y, x, y]);
            *h = [h[0].min(x), h[1].min(y), h[2].max(x), h[3].max(y)];
        }
    }
    let slack = size + upem;
    if let Some([hx0, hy0, hx1, hy1]) = hull {
        assert!(
            hx0 - x0 < slack && hy0 - y0 < slack && x1 - hx1 < slack && y1 - hy1 < slack,
            "{label}: {:?} rectangle {:?} is loose",
            run.text,
            run.unfitted
        );
    }
}

#[test]
fn ink_is_inside_the_rectangle() {
    let fonts = fonts_of(SANS);
    let lines = [
        "jiffy fjord",
        "AVATAR Wave, To. Yo!",
        "ÅÉÎÕÜ ççç gjpqy",
        "q\u{301}x\u{308}J\u{30A}",
        "office flow 1/2 (a-b) → 0123456789",
        "straße",
        "f) ff] 'J'",
    ];
    let features: [&[Feature]; 3] = [
        &[],
        &[feature("kern", 0), feature("liga", 0)],
        &[
            feature("ss01", 1),
            feature("ss02", 1),
            feature("frac", 1),
            feature("case", 1),
            feature("smcp", 1),
        ],
    ];
    let (mut left, mut right) = (false, false);
    for line in lines {
        for size in [7 * 1024, 11 * 1024 + 341, 16 * 1024, 97 * 1024 + 1] {
            for weight in [100, 400, 650, 1000] {
                for (n, set) in features.iter().enumerate() {
                    for (tracking, uppercase) in [(0, false), (1500, true), (-300, false)] {
                        let style = TextStyle {
                            size,
                            tracking,
                            uppercase,
                            features: set.to_vec(),
                            // Every third cut pins the optical size away from the size.
                            optical_size: (n == 2).then_some(40 * 1024),
                            ..style(16, weight)
                        };
                        let run = fonts.run(line, &style).unwrap();
                        let label = format!("size {size} weight {weight} set {n} {tracking}");
                        assert_contains_ink(&fonts, &run, &label);
                        left |= run.ink.x0 < 0;
                        right |= run.ink.x1 > run.advance;
                    }
                }
            }
        }
    }
    assert!(left && right, "no case overhangs the advance box");
}

#[test]
fn shaping_and_outlines_use_the_same_location() {
    let fonts = fonts_of(SANS);
    let font = FontRef::new(SANS).unwrap();
    let mut widths = std::collections::BTreeSet::new();
    for weight in [100, 250, 400, 733, 1000] {
        for optical in [9, 14, 27, 40] {
            let style = TextStyle {
                optical_size: Some(optical * 1024),
                features: vec![feature("kern", 0), feature("liga", 0)],
                ..style(16, weight)
            };
            let run = fonts.run("Hamburgefonstiv", &style).unwrap();
            let location = location(&run);
            let metrics = font.glyph_metrics(Size::unscaled(), &location);
            // HarfRust's advances are HarfBuzz's whole units of skrifa's.
            let mut pen = 0;
            for glyph in &run.glyphs {
                let off = (glyph.x - pen) as f32;
                assert!(off.abs() < 0.5, "weight {weight} opsz {optical}");
                let advance = metrics.advance_width(GlyphId::from(glyph.id)).unwrap();
                pen = glyph.x + advance.round() as i32;

                let drawn = fonts.outline(run.instance, glyph.id).unwrap();
                let rounded: Vec<Point> = raw_points(&run, glyph.id)
                    .into_iter()
                    .map(|(x, y)| Point {
                        x: x.round() as i32,
                        y: y.round() as i32,
                    })
                    .collect();
                assert_eq!(path_points(&drawn.commands), rounded);
            }
            widths.insert(run.advance);
        }
    }
    // Both axes move the advances, so the comparison above can tell two locations apart.
    assert_eq!(widths.len(), 20);
}

#[test]
fn optical_size_follows_the_size_when_absent() {
    let fonts = fonts_of(SANS);
    let run = fonts.run("a", &style(33, 400)).unwrap();
    assert_eq!(run.instance.optical_size, 33 * 1024);
}

#[test]
fn kerning_tracking_and_advance() {
    let fonts = fonts_of(SANS);
    let plain = style(16, 400);
    let unkerned = TextStyle {
        features: vec![feature("kern", 0)],
        ..plain.clone()
    };
    let kerned = fonts.run("AVAV", &plain).unwrap();
    let apart = fonts.run("AVAV", &unkerned).unwrap();
    assert!(kerned.advance < apart.advance);

    // 1.5 scene units at 16 is 93.75 font units a cluster: rounded from the start each time.
    let tracked = TextStyle {
        tracking: 1536,
        ..plain.clone()
    };
    let wide = fonts.run("AVAV", &tracked).unwrap();
    let shifts: Vec<i32> = wide
        .glyphs
        .iter()
        .zip(&kerned.glyphs)
        .map(|(w, k)| w.x - k.x)
        .collect();
    assert_eq!(shifts, [0, 94, 188, 281]);
    assert!((wide.advance - kerned.advance - 4 * 1536).abs() <= 1);
    assert_eq!(wide.ascent, kerned.ascent);
    assert!(wide.ascent > 0 && wide.descent > 0);

    // An accent with no precomposed form keeps its place on its base.
    let mark = |run: &Run| run.glyphs[1].x - run.glyphs[0].x;
    let loose = fonts.run("q\u{301}", &tracked).unwrap();
    let close = fonts.run("q\u{301}", &plain).unwrap();
    assert_eq!(loose.glyphs.len(), 2);
    assert_eq!(mark(&loose), mark(&close));
}

#[test]
fn capitals_and_clusters() {
    let fonts = fonts_of(SANS);
    let upper = TextStyle {
        uppercase: true,
        ..style(16, 400)
    };
    let run = fonts.run("é straße", &upper).unwrap();
    assert_eq!(run.text, "É STRASSE");
    let clusters: Vec<usize> = run.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(clusters, [0, 2, 3, 4, 5, 6, 7, 8, 9]);
}

#[test]
fn typewriter_marks_are_set_as_a_compositor_sets_them() {
    let fonts = fonts_of(SANS);
    let plain = style(16, 400);
    let set = |line: &str| fonts.run(line, &plain).unwrap().text;
    assert_eq!(set("Ship's log"), "Ship\u{2019}s log");
    assert_eq!(set("\"quoted\""), "\u{201C}quoted\u{201D}");
    assert_eq!(set("'90s"), "\u{2019}90s");
    assert_eq!(set("wait..."), "wait\u{2026}");
    // Feet and inches, a range and a typed dash stay as written.
    for written in ["5' 10\"", "5-7", "a -- b"] {
        assert_eq!(set(written), written);
    }
    // In a role set in capitals too.
    let upper = TextStyle {
        uppercase: true,
        ..plain.clone()
    };
    let run = fonts.run("ship's \"log\"", &upper).unwrap();
    assert_eq!(run.text, "SHIP\u{2019}S \u{201C}LOG\u{201D}");
    // Words that follow a formula do not open with an apostrophe.
    let after = fonts.run_after("'s value", &plain, 'x').unwrap();
    assert_eq!(after.text, "\u{2019}s value");
    assert_eq!(set("'s value"), "\u{2019}s value");
    assert_eq!(set("'so' it is"), "\u{2018}so\u{2019} it is");
    assert_eq!(
        fonts.run_after("\" she said", &plain, 'x').unwrap().text,
        "\u{201D} she said"
    );
}

#[test]
fn a_missing_glyph_after_a_mark_is_named_by_its_byte_as_written() {
    let fonts = fonts_of(SANS);
    let missing = |line: &str| match fonts.run(line, &style(16, 400)) {
        Err(TextError::MissingGlyph { missing }) => missing,
        other => panic!("{line:?} gave {other:?}"),
    };
    // The apostrophe is one byte as written and three as set; the ellipsis three and three.
    assert_eq!(missing("it's \u{4e2d}"), [MissingChar::new(5, '\u{4e2d}')]);
    assert_eq!(
        missing("\"it's\"... \u{4e2d}"),
        [MissingChar::new(10, '\u{4e2d}')]
    );
}

#[test]
fn spaced_letters_are_not_joined() {
    let fonts = fonts_of(SANS);
    let tracked = |tracking: i32| TextStyle {
        tracking,
        ..style(16, 400)
    };
    let glyphs = |tracking: i32| {
        fonts
            .run("office", &tracked(tracking))
            .unwrap()
            .glyphs
            .len()
    };
    // The font joins f and i; a role that is tracked apart does not.
    assert_eq!(glyphs(0), 5);
    assert_eq!(glyphs(128), 6);
    // Letters set closer keep the ligature that keeps them from colliding.
    assert_eq!(glyphs(-256), 5);
}

#[test]
fn blank_lines_paint_nothing() {
    let fonts = fonts_of(SANS);
    for line in ["", "   "] {
        let run = fonts.run(line, &style(16, 400)).unwrap();
        let ink = run.ink;
        assert_eq!((ink.x0, ink.y0, ink.x1, ink.y1), (0, 0, 0, 0));
        assert_eq!(run.advance > 0, !line.is_empty());
    }
    let lines = fonts.shape_lines("one\n\ntwo", &style(16, 400)).unwrap();
    assert_eq!(lines.len(), 3);
}

#[test]
fn a_missing_glyph_is_named_by_its_byte() {
    let fonts = fonts_of(SANS);
    let plain = style(16, 400);
    let upper = TextStyle {
        uppercase: true,
        ..plain.clone()
    };
    let missing = |line: &str, style: &TextStyle| match fonts.run(line, style) {
        Err(TextError::MissingGlyph { missing }) => missing,
        other => panic!("{line:?} gave {other:?}"),
    };
    assert_eq!(missing("中", &plain), [MissingChar::new(0, '中')]);
    // Repeated missing characters are reported once, at their first byte.
    assert_eq!(missing("ab中cd中", &plain), [MissingChar::new(2, '中')]);
    assert_eq!(missing("é→中", &plain), [MissingChar::new(5, '中')]);
    // A mark the font lacks, on a letter it has.
    assert_eq!(
        missing("ax\u{1AB0}", &plain),
        [MissingChar::new(2, '\u{1AB0}')]
    );
    // Capitals move bytes; the offset is in the line given.
    assert_eq!(missing("ß\u{131}é中", &upper), [MissingChar::new(6, '中')]);
    // Right to left text is reported in logical reading order.
    assert_eq!(
        missing("ab שלום", &plain),
        [
            MissingChar::new(3, 'ש'),
            MissingChar::new(5, 'ל'),
            MissingChar::new(7, 'ו'),
            MissingChar::new(9, 'ם'),
        ]
    );
    // Multiple distinct missing characters across one line or several lines.
    assert_eq!(
        missing("Checked ✓ then Ω", &plain),
        [MissingChar::new(8, '✓'), MissingChar::new(17, 'Ω')]
    );
    assert_eq!(
        fonts.shape_lines("Checked ✓\nthen Ω and ✓", &plain),
        Err(TextError::MissingGlyph {
            missing: vec![MissingChar::new(8, '✓'), MissingChar::new(17, 'Ω')],
        })
    );
}

#[test]
fn errors_name_the_font_or_the_size() {
    let fonts = fonts_of(SANS);
    let other = TextStyle {
        font: FontId(3),
        ..style(16, 400)
    };
    assert_eq!(
        fonts.run("a", &other),
        Err(TextError::UnknownFont(FontId(3)))
    );
    assert_eq!(
        fonts_of(b"not a font").run("a", &style(16, 400)),
        Err(TextError::BadFont(FontId(0)))
    );
    for size in [0, -1024, i32::MAX] {
        let style = TextStyle {
            size,
            ..style(16, 400)
        };
        assert_eq!(fonts.run("W", &style), Err(TextError::TooLarge), "{size}");
    }
    let instance = fonts.run("a", &style(16, 400)).unwrap().instance;
    assert!(fonts.outline(instance, u16::MAX).is_none());
}

#[test]
fn the_same_input_gives_the_same_run() {
    let style = style(15, 550);
    let first = fonts_of(SANS).run("Deterministic AV fi", &style);
    let fonts = fonts_of(SANS);
    for _ in 0..3 {
        assert_eq!(fonts.run("Deterministic AV fi", &style), first);
    }
}

#[test]
fn damaged_fonts_are_refused_or_measured_but_never_panic() {
    let style = TextStyle {
        tracking: 100,
        ..style(16, 700)
    };
    let poke = |bytes: &[u8]| {
        let fonts = fonts_of(bytes);
        if let Ok(run) = fonts.run("AVfi é q\u{301} →", &style) {
            for glyph in &run.glyphs {
                let _ = fonts.outline(run.instance, glyph.id);
            }
        }
    };
    for length in (0..64).chain((64..SANS.len()).step_by(1999)) {
        poke(&SANS[..length]);
    }
    // A fixed xorshift sequence, so a failure can be run again. Half of the runs damage the
    // table directory and the tables near it, half anywhere.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    for round in 0..600 {
        let mut bytes = SANS.to_vec();
        let reach = if round % 2 == 0 { 4096 } else { bytes.len() };
        for _ in 0..=next(24) {
            let at = next(reach);
            bytes[at] = [0, 0xFF, 0x7F, 0x80, next(256) as u8][next(5)];
        }
        poke(&bytes);
    }
}

const INTER: &[u8] = include_bytes!("../../../kits/tympan/fonts/Inter-Variable.ttf");
const MONO: &[u8] = include_bytes!("../../../kits/tympan/fonts/JetBrainsMono-Variable.ttf");

#[test]
fn a_font_with_tabular_figures_sets_numbers_with_its_own() {
    let fonts = fonts_of(INTER);
    let mut tabular = style(14, 500);
    tabular.features = vec![feature("tnum", 1)];
    let own = fonts.run("1,015", &tabular).expect("shaped");
    assert_eq!(fonts.figures("1,015", &style(14, 500)), Ok(own));
}

#[test]
fn a_font_without_them_cells_every_digit_but_a_one_that_others_follow() {
    let fonts = fonts_of(SANS);
    let plain = |line: &str| fonts.run(line, &style(14, 500)).expect("shaped");
    let width = |line: &str| {
        fonts
            .figures(line, &style(14, 500))
            .expect("shaped")
            .advance
    };
    // A 1 before another digit is as narrow as the font makes it; the last has a full cell.
    // Each width is rounded up once, so a difference of two is out by a sub-unit at most.
    let one = width("115") - width("15");
    assert!(one.abs_diff(plain("115").advance - plain("15").advance) <= 1);
    // Set flush right, the last digits stand over each other: the middle of each is as far from
    // the end of its number, within a hundredth of a pixel.
    let from_end = |line: &str| {
        let run = fonts.figures(line, &style(14, 500)).expect("shaped");
        let last = run.glyphs.last().expect("a digit");
        let digit = plain(&line[line.len() - 1..]).advance;
        let x = i64::from(last.x) * i64::from(run.size) / i64::from(run.upem);
        i64::from(run.advance) - x - i64::from(digit / 2)
    };
    for other in ["25", "101", "7", "110"] {
        let apart = from_end("20").abs_diff(from_end(other));
        assert!(apart <= 16, "{other}: {apart}");
    }
}

const MATH_FONT: &[u8] = include_bytes!("../../../kits/tympan/fonts/NotoSansMath-subset.ttf");

fn multi_fonts() -> Fonts {
    Fonts::new(&[
        FontData {
            id: FontId(0),
            bytes: SANS.to_vec(),
        },
        FontData {
            id: FontId(1),
            bytes: MONO.to_vec(),
        },
        FontData {
            id: FontId(2),
            bytes: MATH_FONT.to_vec(),
        },
    ])
}

#[test]
fn fallback_splits_contiguous_runs_and_reports_only_unmatched_glyphs() {
    let fonts = multi_fonts();
    let with_fb = TextStyle {
        fallbacks: vec![FontId(1), FontId(2)],
        ..style(16, 400)
    };
    let line = fonts.shape("Rate ∇∅ = 42", &with_fb).expect("shaped");
    let runs: Vec<(FontId, &str)> = line
        .runs()
        .map(|r| (r.instance.font, r.text.as_str()))
        .collect();
    assert_eq!(
        runs,
        vec![
            (FontId(0), "Rate "),
            (FontId(2), "∇∅"),
            (FontId(0), " = 42"),
        ]
    );
    let total_advance: i32 = line.runs().map(|r| r.advance).sum();
    assert_eq!(line.advance, total_advance);
    for run in line.runs() {
        assert!(line.ascent >= run.ascent);
        assert!(line.descent >= run.descent);
    }

    // Characters missing from primary and every fallback still report T001 with exact offsets.
    let err = fonts
        .shape("Rate ∇∅ and 中", &with_fb)
        .expect_err("Han missing");
    assert_eq!(
        err,
        TextError::MissingGlyph {
            missing: vec![MissingChar::new("Rate ∇∅ and ".len(), '中')],
        }
    );
}

#[test]
fn inline_markup_shapes_code_bold_italic_escapes_and_fallbacks() {
    let fonts = multi_fonts();
    let rich = TextStyle {
        fallbacks: vec![FontId(2)],
        mono: Some(FontId(1)),
        italic: Some(FontId(1)),
        ..style(16, 400)
    };

    // Code spans shape in `mono` at 15/16 size, disabling smart quotes, uppercase, **, *, and $.
    let upper_rich = TextStyle {
        uppercase: true,
        ..rich.clone()
    };
    let code_line = fonts
        .shape("run `'a' **b** *c* $d` now", &upper_rich)
        .expect("code line");
    assert_eq!(code_line.em, 16 * 1024);
    let parts: Vec<(FontId, i32, &str)> = code_line
        .runs()
        .map(|r| (r.instance.font, r.size, r.text.as_str()))
        .collect();
    assert_eq!(
        parts,
        vec![
            (FontId(0), 16 * 1024, "RUN "),
            (FontId(1), 15 * 1024, "'a' **b** *c* $d"),
            (FontId(0), 16 * 1024, " NOW"),
        ]
    );

    // Code span falls back to primary font cleanly when `style.mono` is None.
    let no_mono = TextStyle {
        mono: None,
        ..rich.clone()
    };
    let fallback_code = fonts.shape("`a'b`", &no_mono).expect("fallback mono");
    let run = fallback_code.runs().next().expect("run");
    assert_eq!(run.instance.font, FontId(0));
    assert_eq!(run.size, 15 * 1024);
    assert_eq!(run.text, "a'b");

    // Bold raises weight (`<=500 -> 700`, `600 -> 750`, `700 -> 800`) and clamps to face axis.
    for (base, expected) in [(400, 700), (500, 700), (600, 750), (700, 800)] {
        let s = TextStyle {
            weight: base,
            ..rich.clone()
        };
        let line = fonts.shape("**bold**", &s).expect("bold");
        assert_eq!(line.runs().next().unwrap().instance.weight, expected);
    }
    // JetBrains Mono maxes at wght=800, so bold from 760 clamps to 800.
    let mono_bold = TextStyle {
        font: FontId(1),
        weight: 760,
        ..style(16, 760)
    };
    let clamped = fonts.shape("**bold**", &mono_bold).expect("clamped");
    assert_eq!(clamped.runs().next().unwrap().instance.weight, 800);

    // Italic shapes in `style.italic` when present, and refuses with NoItalicFont when absent.
    let italic_line = fonts.shape("see *word* here", &rich).expect("italic");
    let italic_fonts: Vec<(FontId, &str)> = italic_line
        .runs()
        .map(|r| (r.instance.font, r.text.as_str()))
        .collect();
    assert_eq!(
        italic_fonts,
        vec![
            (FontId(0), "see "),
            (FontId(1), "word"),
            (FontId(0), " here"),
        ]
    );
    let no_italic = TextStyle {
        italic: None,
        ..rich.clone()
    };
    assert_eq!(
        fonts.shape("see *word* here", &no_italic),
        Err(TextError::NoItalicFont { at: 4 })
    );

    // Non-flanking/unpaired `*` stays literal even without an italic font.
    for lit in ["0..*", "1..*", "2 * 3"] {
        let line = fonts.shape(lit, &no_italic).expect(lit);
        assert_eq!(line.runs().next().unwrap().text, lit);
    }

    // Escapes draw literal backtick and asterisk.
    let esc = fonts.shape(r"\`a\` \*b\*", &no_italic).expect("escapes");
    assert_eq!(esc.runs().next().unwrap().text, "`a` *b*");

    // Unpaired backtick produces UnpairedBacktick.
    assert_eq!(
        fonts.shape("run `oops", &rich),
        Err(TextError::UnpairedBacktick { at: 4 })
    );

    // Missing characters inside code/italic fall back through `style.fallbacks`.
    let code_fb = fonts.shape("`x + ∇` and *∅*", &rich).expect("markup fb");
    let fb_runs: Vec<(FontId, &str)> = code_fb
        .runs()
        .map(|r| (r.instance.font, r.text.as_str()))
        .collect();
    assert_eq!(
        fb_runs,
        vec![
            (FontId(1), "x + "),
            (FontId(2), "∇"),
            (FontId(0), " and "),
            (FontId(2), "∅"),
        ]
    );

    // Math beside code spans works seamlessly (`$` disabled inside code, enabled outside).
    let math_fonts = multi_fonts().with_math(Some(tympan_model::kit::MathFace {
        font: FontId(2),
        smallest: 9 * 1024,
    }));
    let mixed = math_fonts
        .shape("run `echo $a` and $x^2$", &rich)
        .expect("code beside math");
    assert!(
        mixed
            .runs()
            .any(|r| r.instance.font == FontId(1) && r.text == "echo $a")
    );
    assert!(mixed.runs().any(|r| r.instance.font == FontId(2)));

    // Explicit `\n` ends bold/italic spans; soft wrap (`breaks::wrap_to`) continues them.
    let explicit = fonts.shape_lines("**one\ntwo**", &rich).expect("explicit");
    assert_eq!(explicit[0].runs().next().unwrap().text, "**one");
    assert_eq!(explicit[1].runs().next().unwrap().text, "two**");
    let wrapped = tympan_model::breaks::wrap_to(
        "**alpha beta gamma delta**",
        false,
        100 * 1024,
        &mut |part| fonts.shape(part, &rich).ok().map(|l| l.advance),
    );
    assert!(wrapped.contains('\n'), "expected wrap: {wrapped}");
    let wrapped_lines = fonts.shape_lines(&wrapped, &rich).expect("wrapped lines");
    assert!(wrapped_lines.len() >= 2);
    for line in &wrapped_lines {
        for run in line.runs() {
            assert_eq!(run.instance.weight, 700, "each wrapped line stays bold");
            assert!(!run.text.contains('*'), "no literal stars: {}", run.text);
        }
    }
}
