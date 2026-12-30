//! Fitted heights ([type RFC, "Fitted heights"]): small letters end on a row of pixels, no
//! layout depends on it, and only words are fitted.
//!
//! [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights

mod picture_support;

use picture_support::{Image, canvas, colours, made, region, share};
use tympan_kernel::Role;
use tympan_model::drawing::OpKind;
use tympan_model::kit::{Kit, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::text::{Line, Measure, Part, TextError};
use tympan_text::Fonts;

const FERRY: &str = include_str!("../../../gallery/tympan/10-ferry-terminal.toml");

/// Single-line labels without a descender, with the height of their lowercase in units (Inter
/// x-height is 0.545 of em): an edge label of 12 units (6.54) and a box label of 14 (7.63).
const LABELS: [(&str, f64); 2] = [("bookings>alerts.label", 6.54), ("kiosk.label", 7.63)];

/// The ink of each row of pixels of a label, from the first that has any to the last.
fn rows(image: &Image, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> Vec<f64> {
    let (ground, text) = colours(image, (x0, y0, x1, y1));
    let row = |y| (x0..x1).map(|x| share(image.at(x, y), ground, text)).sum();
    let all: Vec<f64> = (y0..y1).map(row).collect();
    let inked = |ink: &f64| *ink > 0.02;
    let first = all.iter().position(inked).expect("ink");
    let last = all.iter().rposition(inked).expect("ink");
    all[first..=last].to_vec()
}

/// Letters with a flat top and nothing over it, in the three cuts of a figure: the title in the
/// second face of the kit, a box label and an edge label in the first.
const FLAT: &str = r#"
[figure]
title = "zu vx wuz"
areas = "a b"

[box.a]
label = "zuvxw"

[box.b]
label = "wuxz"

[[edge]]
from = "a"
to = "b"
label = "zu vx wuz"
"#;

/// The top of flat letters is on the edge of a row of pixels at every size: their first row
/// holds as much ink as the next. Before heights were fitted it held 13% to 90% of it.
#[test]
fn flat_letters_fill_their_top_row_at_every_size() {
    let natural = canvas(&made(FLAT, "light", None, 1));
    let widths = [0.7, 1.0, 1.25, 1.5, 2.0, 2.42].map(|k| (natural * k).round() as u32);
    for theme in ["light", "dark"] {
        for width in widths {
            let outcome = made(FLAT, theme, Some(width), 1);
            let image = Image::of(&outcome);
            for id in ["figure.title", "a.label", "b.label", "a>b.label"] {
                let rows = rows(&image, region(&outcome, &image, id));
                assert!(
                    rows[0] >= 0.95 * rows[1],
                    "{id}, {theme}, {width}: {rows:.1?}"
                );
            }
        }
    }
}

/// The same of ordinary labels at the sizes where a row of pixels is much of a letter. At twice
/// the size the round tops of `o` and `e` curve away within the first row, and a label with
/// many of them has a lighter one with its flat letters on the edge.
#[test]
fn the_top_row_of_the_lowercase_is_as_full_as_the_row_under_it() {
    for theme in ["light", "dark"] {
        for width in [None, Some(830)] {
            let outcome = made(FERRY, theme, width, 1);
            let image = Image::of(&outcome);
            let per_unit = image.width as f64 / canvas(&outcome);
            for (id, lowercase) in LABELS {
                let mut rows = rows(&image, region(&outcome, &image, id));
                // Trim sub-pixel round-letter bottom overshoot below the baseline (e.g. Inter's
                // o/e/s/u overshoot sums to ~0.5 px across a word while the baseline row is >15).
                let peak = rows.iter().copied().fold(0.0_f64, f64::max);
                while rows.last().is_some_and(|&r| r < 0.10 * peak) {
                    rows.pop();
                }
                // The last row of ink stands on the baseline, so nothing is under it.
                let baseline = rows[rows.len() - 1];
                assert!(baseline > 0.5 * rows[rows.len() - 2], "{id}: {rows:.1?}");
                let high = (lowercase * per_unit).round() as usize;
                let (top, under) = (rows[rows.len() - high], rows[rows.len() - high + 1]);
                assert!(
                    top >= 0.85 * under,
                    "{id}, {theme}, {width:?}: {top:.1} over {under:.1} of {rows:.1?}"
                );
            }
        }
    }
}

/// The fonts, saying of every line that it is painted as the font has it.
struct Unfitted<'a>(&'a Fonts);

fn plain(mut line: Line) -> Line {
    // Strip vertical pixel-height fitting while preserving fit-independent horizontal ink bounds.
    line.ink.y0 = line.unfitted.y0;
    line.ink.y1 = line.unfitted.y1;
    for part in &mut line.parts {
        if let Part::Run { run, .. } = part {
            run.ink.y0 = run.unfitted.y0;
            run.ink.y1 = run.unfitted.y1;
            run.heights = None;
        }
    }
    line
}

impl Measure for Unfitted<'_> {
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        self.0.shape(line, style).map(plain)
    }

    fn shape_figures(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        self.0.shape_figures(line, style).map(plain)
    }
}

fn place(source: &str, kit: &Kit, fonts: &dyn Measure) -> Option<Placed> {
    let figure = tympan_source::parse("f.toml", source.as_bytes()).ok()?;
    match figure.charts().standalone() {
        Some(chart) => tympan_chart::place(&figure, chart, kit, fonts).ok(),
        None => tympan_layout::layout(&figure, kit, fonts).ok(),
    }
}

/// The figures of the gallery and the examples, with their paths.
fn corpus() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    for dir in [
        "gallery/tympan",
        "gallery/showcase",
        "examples",
        "examples/math",
    ] {
        for entry in std::fs::read_dir(root.join(dir)).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.extension().is_some_and(|e| e == "toml") {
                let source = std::fs::read_to_string(&path).expect("a figure");
                found.push((path.display().to_string(), source));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn where_things_stand_does_not_depend_on_the_fit() {
    let kit = tympan_kit::builtin("light").expect("the built-in kit");
    let (mut figures, mut moved) = (0, 0);
    for (name, source) in corpus() {
        let math = tympan_source::parse("f.toml", source.as_bytes())
            .is_ok_and(|figure| figure.settings.math);
        let fonts =
            Fonts::new(&kit.typography.fonts).with_math(kit.typography.math.filter(|_| math));
        let (Some(fitted), Some(plain)) = (
            place(&source, &kit, &fonts),
            place(&source, &kit, &Unfitted(&fonts)),
        ) else {
            continue;
        };
        figures += 1;
        let (a, b) = (fitted.scene(), plain.scene());
        assert_eq!(a.canvas, b.canvas, "{name}");
        assert_eq!(a.items.len(), b.items.len(), "{name}");
        for (a, b) in a.items.iter().zip(&b.items) {
            if a.role != Role::Label {
                assert_eq!(a, b, "{name}");
                continue;
            }
            assert_eq!((a.rect.x0, a.rect.x1), (b.rect.x0, b.rect.x1), "{name}");
            for (a, b) in [(a.rect.y0, b.rect.y0), (a.rect.y1, b.rect.y1)] {
                assert!((a - b).abs() <= 513, "{name}: {a} for {b}");
                moved += usize::from(a != b);
            }
        }
        let (a, b) = (fitted.drawing(), plain.drawing());
        assert_eq!(a.ops.len(), b.ops.len(), "{name}");
        for (a, b) in a.ops.iter().zip(&b.ops) {
            match (&a.kind, &b.kind) {
                (
                    OpKind::Glyphs { line, origin, .. },
                    OpKind::Glyphs {
                        line: other,
                        origin: at,
                        ..
                    },
                ) => {
                    assert_eq!(origin, at, "{name}");
                    assert_eq!(line.advance, other.advance, "{name}");
                }
                (a, b) => assert_eq!(a, b, "{name}"),
            }
        }
    }
    assert!(figures >= 25, "only {figures} figures were compared");
    assert!(moved > 100, "the fit moved only {moved} edges of ink");
}

#[test]
fn a_formula_is_not_fitted_and_the_words_beside_it_are() {
    let kit = tympan_kit::builtin("light").expect("the built-in kit");
    let fonts = Fonts::new(&kit.typography.fonts).with_math(kit.typography.math);
    let line = fonts
        .shape("area $x^2$ now", &kit.typography.text.label)
        .expect("set");
    let math = kit.typography.math.expect("a math font").font;
    let mut seen = (0, 0);
    for run in line.runs() {
        let formula = run.instance.font == math;
        assert_eq!(run.fit().is_none(), formula, "{:?}", run.text);
        if formula {
            seen.0 += 1;
        } else {
            seen.1 += 1;
        }
    }
    assert_eq!(seen, (2, 2));
}
