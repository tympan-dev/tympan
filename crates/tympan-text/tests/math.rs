//! A formula is set by the font's constants, and everything it paints lies inside the
//! rectangle it reports.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tympan_model::kit::{FontData, FontId};
use tympan_text::Fonts;
use tympan_text::math::{Formula, MathError};

const MATH: &[u8] = include_bytes!("fonts/NotoSansMath-subset.ttf");
const SANS: &[u8] = include_bytes!("fonts/DMSans-Variable.ttf");
/// One em of 1000 font units is 1000 sub-units, so the numbers read as the font's own.
const EM: i32 = 1000;

fn fonts() -> Fonts {
    Fonts::new(&[
        FontData {
            id: FontId(0),
            bytes: MATH.to_vec(),
        },
        FontData {
            id: FontId(1),
            bytes: SANS.to_vec(),
        },
    ])
}

fn set(source: &str) -> Formula {
    fonts().formula(source, FontId(0), EM).expect(source)
}

/// The extremes of one glyph's points, y upwards, taken with skrifa alone.
#[derive(Default)]
struct Points(Vec<(f32, f32)>);

impl OutlinePen for Points {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.extend([(a, b), (x, y)]);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.extend([(a, b), (c, d), (x, y)]);
    }
    fn close(&mut self) {}
}

fn points(glyph: u16, size: i32) -> Vec<(f32, f32)> {
    let font = FontRef::new(MATH).expect("the font");
    let mut points = Points::default();
    let scale = Size::new(size as f32);
    font.outline_glyphs()
        .get(GlyphId::from(glyph))
        .expect("the glyph")
        .draw(
            DrawSettings::unhinted(scale, LocationRef::default()),
            &mut points,
        )
        .expect("an outline");
    points.0
}

const FORMULAS: [&str; 12] = [
    "x^2 + y^2 = r^2",
    "e^{-kt}",
    "T_\\infty + \\Delta T\\,e^{-kt}",
    "\\frac{1}{2}",
    "v = \\frac{\\Delta x}{\\Delta t}",
    "a_i^2 + b_{i+1}^{n-1}",
    "f(x) = \\sin x + \\log_2 n",
    "\\mathrm{m\\,s^{-1}}",
    "x_{y_z}^{a^b}",
    "\\frac{\\frac{a}{b}}{c^2_j}",
    "f' + W^2 + P_1",
    "\\sigma_v \\approx 0.5 \\pm 0.1",
];

#[test]
fn the_ink_holds_every_glyph_and_rule() {
    for source in FORMULAS {
        let formula = set(source);
        let ink = formula.ink;
        for g in &formula.glyphs {
            for (x, y) in points(g.glyph, g.size) {
                let (x, y) = (g.x as f32 + x, g.y as f32 - y);
                // Skrifa scales in floating point, to within a hundredth of a unit.
                assert!(
                    x >= ink.x0 as f32 - 0.01
                        && x <= ink.x1 as f32 + 0.01
                        && y >= ink.y0 as f32 - 0.01
                        && y <= ink.y1 as f32 + 0.01,
                    "{source}: ({x}, {y}) outside {ink:?}"
                );
            }
        }
        for rule in &formula.rules {
            assert!(
                rule.x0 >= ink.x0 && rule.x1 <= ink.x1 && rule.y0 >= ink.y0 && rule.y1 <= ink.y1,
                "{source}: {rule:?} outside {ink:?}"
            );
        }
        assert_eq!(formula.ascent, (-ink.y0).max(0), "{source}");
        assert_eq!(formula.descent, ink.y1.max(0), "{source}");
    }
}

#[test]
fn a_script_is_smaller_and_off_the_baseline_by_the_fonts_shifts() {
    let formula = set("x^2_1");
    let [x, two, one] = formula.glyphs[..] else {
        panic!("{:?}", formula.glyphs);
    };
    assert_eq!((x.size, two.size, one.size), (1000, 600, 600));
    assert!(
        two.y < 0 && one.y > 0,
        "raised and lowered: {two:?} {one:?}"
    );
    assert!(
        two.x >= one.x,
        "the italic correction moves only the superscript"
    );
    let nested = set("x^{a^b}");
    assert_eq!(nested.glyphs.last().map(|g| g.size), Some(500));
}

#[test]
fn a_fraction_bar_sits_on_the_axis_between_its_parts() {
    let formula = set("\\frac{1}{2}");
    let ([one, two], [bar]) = (&formula.glyphs[..], &formula.rules[..]) else {
        panic!("{formula:?}");
    };
    let middle = -(bar.y0 + bar.y1) / 2;
    assert!((270..=290).contains(&middle), "the axis is 278: {middle}");
    assert!(one.y < bar.y0, "the numerator's baseline is above the bar");
    let top_of_two = points(two.glyph, two.size)
        .iter()
        .fold(0.0_f32, |top, (_, y)| top.max(*y));
    assert!(
        two.y as f32 - top_of_two > bar.y1 as f32,
        "a gap below the bar"
    );
    assert!(bar.x0 > 0 && bar.x1 < formula.advance);
}

#[test]
fn a_relation_is_spaced_wider_than_a_binary_sign_and_neither_in_a_script() {
    let gap = |source: &str| set(source).advance;
    let bare = gap("a{+}b");
    assert_eq!(gap("a+b") - bare, 2 * (EM * 4 / 18));
    assert_eq!(gap("a=b") - gap("a{=}b"), 2 * (EM * 5 / 18));
    assert_eq!(gap("x^{a+b}"), gap("x^{a{+}b}"));
    assert_eq!(gap("-a"), gap("{-}a"), "a sign at the start is not spaced");
}

#[test]
fn what_cannot_be_set_is_named() {
    let error = |source: &str, font: usize| fonts().formula(source, FontId(font), EM).unwrap_err();
    assert_eq!(error("a\u{4e2d}", 0), MathError::MissingGlyph('\u{4e2d}'));
    assert_eq!(error("x", 1), MathError::NoMathTable);
    assert!(matches!(error("\\no", 0), MathError::Parse(_)));
}
