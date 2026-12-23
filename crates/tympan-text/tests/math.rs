//! A formula is set by the font's constants, and everything it paints lies inside the
//! rectangle it reports.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tympan_model::kit::{FontData, FontId};
use tympan_text::Fonts;
use tympan_text::math::{Formula, MathError, MathStyle};

const MATH: &[u8] = include_bytes!("../../../kits/tympan/fonts/NotoSansMath-subset.ttf");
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

fn style(font: usize) -> MathStyle {
    MathStyle {
        font: FontId(font),
        size: EM,
        smallest: 0,
        bold: false,
    }
}

fn set(source: &str) -> Formula {
    fonts().formula(source, &style(0)).expect(source)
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

const FORMULAS: [&str; 23] = [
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
    "\\max_i x_{\\mathrm{max}} \\le \\operatorname{rank}(A)",
    "\\forall x \\in \\mathbb{R} \\setminus \\{0\\},\\ldots",
    "\\mathcal{L}(\\theta) \\propto \\hbar\\ell\\nabla^2",
    "\\mathbf{v} = \\text{per day} \\iff \\neg p",
    "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
    "\\sqrt[3]{x+y}",
    "\\displaystyle \\sum_{i=1}^{n} x_i = \\int_0^1 f\\,dx",
    "\\displaystyle \\lim_{n \\to \\infty} \\prod\\limits_{k} a_k",
    "\\left\\{ \\frac{\\dfrac{a}{b}}{\\dfrac{c}{\\dfrac{d}{e}}} \\right\\}",
    "\\sqrt{\\dfrac{\\dfrac{a}{b}}{\\dfrac{c}{\\dfrac{d}{e}}}}",
    "\\hat{i} + \\vec{AB} + \\overline{z+1} + \\bar{X}_i^2",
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
fn the_font_has_every_name_in_every_alphabet() {
    let latin = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let greek = "\\alpha\\beta\\gamma\\delta\\epsilon\\varepsilon\\zeta\\eta\\theta\\vartheta\\iota\\kappa\\lambda\\mu\\nu\\xi\\pi\\rho\\varrho\\sigma\\varsigma\\tau\\upsilon\\phi\\varphi\\chi\\psi\\omega\\Gamma\\Delta\\Theta\\Lambda\\Xi\\Pi\\Sigma\\Upsilon\\Phi\\Psi\\Omega\\partial";
    let signs = "\\pm\\mp\\times\\cdot\\div\\circ\\le\\ge\\ne\\approx\\equiv\\sim\\simeq\\cong\\propto\\ll\\gg\\to\\leftarrow\\leftrightarrow\\Rightarrow\\Leftarrow\\iff\\mapsto\\in\\notin\\ni\\subset\\subseteq\\supset\\supseteq\\cup\\cap\\setminus\\emptyset\\forall\\exists\\neg\\wedge\\vee\\oplus\\otimes\\perp\\parallel\\angle\\infty\\nabla\\degree\\prime\\ldots\\cdots\\hbar\\ell";
    set(r"\sum\prod\int\oint\hat a\tilde a\bar a\dot a\ddot a\vec a\sqrt a");
    set(r"\left\langle\lfloor\lceil\vert\Vert\|\rceil\rfloor\right\rangle");
    for alphabet in ["mathrm", "mathit", "mathbf", "mathbb", "mathcal", "text"] {
        set(&format!("\\{alphabet}{{{latin}}}"));
    }
    for (source, bold) in [
        (latin, false),
        (latin, true),
        (greek, false),
        (greek, true),
        (signs, false),
        ("\\mathcal{L}\\sin\\text{a}", true),
    ] {
        let style = MathStyle { bold, ..style(0) };
        for level in [source.to_owned(), format!("x^{{{source}}}")] {
            fonts().formula(&level, &style).expect(&level);
        }
    }
}

#[test]
fn a_bold_label_takes_heavier_forms_at_full_size() {
    let of = |source: &str, bold: bool| {
        fonts()
            .formula(source, &MathStyle { bold, ..style(0) })
            .expect(source)
    };
    let source = "m = \\frac{1}{2}";
    let (plain, bold) = (of(source, false), of(source, true));
    assert_eq!(plain.glyphs.len(), bold.glyphs.len());
    for (p, b) in plain.glyphs.iter().zip(&bold.glyphs) {
        assert_eq!(p.size, b.size);
    }
    let m = |f: &Formula| f.glyphs[0].glyph;
    let equals = |f: &Formula| f.glyphs[1].glyph;
    assert!(m(&plain) != m(&bold) && equals(&plain) != equals(&bold));
    let thick = |f: &Formula| f.rules[0].y1 - f.rules[0].y0;
    assert!(thick(&bold) > thick(&plain));
    assert_eq!(
        of("\\mathbf{v}", true).glyphs,
        of("\\mathbf{v}", false).glyphs
    );
}

#[test]
fn heavier_forms_at_full_size_never_touch_in_an_upright_run() {
    let bold = MathStyle {
        bold: true,
        ..style(0)
    };
    // Where the ink of one glyph starts and ends.
    let span = |g: &tympan_text::math::Set| {
        points(g.glyph, g.size)
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), (x, _)| {
                (low.min(g.x as f32 + x), high.max(g.x as f32 + x))
            })
    };
    let all: Vec<char> = ('a'..='z').chain('A'..='Z').chain('0'..='9').collect();
    let mut met = Vec::new();
    for first in &all {
        let pairs: String = all.iter().flat_map(|second| [*first, *second]).collect();
        let source = format!("\\text{{{pairs}}}");
        let heavy = fonts().formula(&source, &bold).expect("a word");
        let plain = set(&source);
        let gaps = |f: &Formula| {
            f.glyphs
                .windows(2)
                .map(|pair| span(&pair[1]).0 - span(&pair[0]).1)
                .collect::<Vec<_>>()
        };
        for (at, (heavy, plain)) in gaps(&heavy).into_iter().zip(gaps(&plain)).enumerate() {
            // Where the plain glyphs keep apart, so do the heavy ones.
            if heavy <= 0.0 && plain > 0.0 {
                met.push((pairs.get(at..at + 2).map(str::to_owned), heavy, plain));
            }
        }
    }
    assert!(met.is_empty(), "{} pairs meet: {:?}", met.len(), met);
    // A word is set closer than the script forms were spaced for.
    let wide =
        |source: &str, bold: &MathStyle| fonts().formula(source, bold).expect(source).advance;
    assert!(wide("\\log", &bold) < wide("x^{\\log}", &bold) * 100 / 60);
}

#[test]
fn a_sign_without_a_heavier_form_keeps_every_sign_of_its_formula_regular() {
    let of = |source: &str, bold: bool| {
        fonts()
            .formula(source, &MathStyle { bold, ..style(0) })
            .expect(source)
            .glyphs
    };
    let glyphs = |source: &str, bold| of(source, bold).iter().map(|g| g.glyph).collect::<Vec<_>>();
    // `a = b`: the sign is the second glyph.
    assert!(glyphs("a = b", true)[1] != glyphs("a = b", false)[1]);
    for source in [
        "a = \\sqrt{b}",
        "a = \\sum b",
        "a = \\hat{b}",
        "a = \\left(b\\right)",
        "a = b \\approx c",
        "a = \\frac{b \\approx c}{2}",
        "a = x^{\\approx}",
    ] {
        assert_eq!(
            glyphs(source, true)[1],
            glyphs(source, false)[1],
            "{source}"
        );
        assert!(
            glyphs(source, true)[0] != glyphs(source, false)[0],
            "{source}"
        );
    }
}

#[test]
fn a_leaning_letter_keeps_clear_of_the_next() {
    for source in ["VV", "ff", "fd", "V)", "T.", "f,"] {
        let formula = set(source);
        let [first, second] = formula.glyphs[..] else {
            panic!("{source}: {:?}", formula.glyphs);
        };
        let edge = |g: tympan_text::math::Set, keep: fn(f32, f32) -> f32, start: f32| {
            points(g.glyph, g.size)
                .iter()
                .fold(start, |edge, (x, _)| keep(edge, g.x as f32 + x))
        };
        let gap = edge(second, f32::min, f32::MAX) - edge(first, f32::max, f32::MIN);
        assert!(gap > 0.0, "{source}: overlap by {}", -gap);
    }
}

/// The height of a glyph's ink.
fn reach(g: &tympan_text::math::Set) -> f32 {
    let (low, high) = points(g.glyph, g.size)
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), (_, y)| {
            (low.min(*y), high.max(*y))
        });
    high - low
}

#[test]
fn delimiters_and_roots_grow_to_hold_what_is_in_them() {
    // One letter, a fraction, and a stack of them past every drawn variant.
    let bodies = [
        r"x",
        r"\dfrac{a}{b}",
        r"\dfrac{\dfrac{a}{b}}{\dfrac{c}{\dfrac{d}{\dfrac{e}{f}}}}",
    ];
    for body in bodies {
        let inner = set(body);
        let inside = (inner.ascent + inner.descent) as f32;
        for (open, close) in [
            ("(", ")"),
            ("[", "]"),
            (r"\{", r"\}"),
            ("|", "|"),
            (r"\langle", r"\rangle"),
            (r"\lfloor", r"\rceil"),
        ] {
            let formula = set(&format!(r"\left{open} {body} \right{close}"));
            let span = (formula.ascent + formula.descent) as f32;
            assert!(span >= inside * 0.85, "{open} {body}: {span} of {inside}");
        }
        let root = set(&format!(r"\sqrt{{{body}}}"));
        let Some(rule) = root.rules.last() else {
            panic!("no rule over {body}");
        };
        assert!(rule.y0 < -inner.ascent, "the rule is above {body}");
        assert!(
            root.descent >= inner.descent,
            "the sign reaches under {body}"
        );
    }
    // A delimiter written `.` is none.
    assert_eq!(set(r"\left. x \right|").glyphs.len(), 2);
}

#[test]
fn limits_go_over_and_under_in_display_style_or_when_asked() {
    // Whether the superscript starts before the operator ends, so over it rather than beside.
    let over = |source: &str| {
        let formula = set(source);
        let Some(last) = formula.glyphs.last() else {
            panic!("{source}");
        };
        assert!(last.y < 0, "{source}: the superscript is up");
        let operator = set(source.trim_end_matches("^n").trim_end_matches("\\nolimits"));
        last.x < operator.advance.saturating_sub(100)
    };
    for stacked in [
        r"\displaystyle \sum^n",
        r"\sum\limits^n",
        r"\displaystyle \lim^n",
        r"\int\limits^n",
    ] {
        assert!(over(stacked), "{stacked}");
    }
    for beside in [
        r"\sum^n",
        r"\displaystyle \sum\nolimits^n",
        r"\displaystyle \int^n",
        r"\displaystyle \log^n",
    ] {
        assert!(!over(beside), "{beside}");
    }
    let tall = |source: &str| reach(&set(source).glyphs[0]);
    assert!(tall(r"\displaystyle \sum") > tall(r"\sum") * 1.3);
    // `\dfrac` and `\tfrac` choose for themselves.
    assert_eq!(set(r"\dfrac12").glyphs[0].size, EM);
    assert_eq!(set(r"\displaystyle \tfrac12").glyphs[0].size, 600);
}

#[test]
fn an_accent_sits_over_its_letter_and_takes_its_dot() {
    let glyphs = |source: &str| set(source).glyphs;
    assert!(glyphs(r"\hat{i}")[0].glyph != glyphs("i")[0].glyph);
    assert_eq!(glyphs(r"\hat{x}")[0].glyph, glyphs("x")[0].glyph);
    for source in [r"\hat{x}", r"\hat{A}", r"\bar{f}", r"\vec{v}"] {
        let formula = set(source);
        let [letter, mark] = formula.glyphs[..] else {
            panic!("{source}");
        };
        let low = |g: tympan_text::math::Set| {
            points(g.glyph, g.size)
                .iter()
                .fold(f32::MAX, |low, (_, y)| {
                    low.min(g.y.saturating_neg() as f32 + y)
                })
        };
        let top = points(letter.glyph, letter.size)
            .iter()
            .fold(f32::MIN, |top, (_, y)| top.max(*y));
        assert!(low(mark) > top, "{source}: the mark meets the letter");
    }
}

/// The width of the first inked stretch of a glyph along a scan line `up` of the way up it,
/// or, `across`, the height of the first along an upright line that far across it. In font
/// units.
fn stem(glyph: u16, across: bool, up: f32) -> f32 {
    // The curves of these strokes are far from the scan line, so their points serve as a
    // polygon.
    let font = FontRef::new(MATH).expect("the font");
    let mut edges = Edges::default();
    font.outline_glyphs()
        .get(GlyphId::from(glyph))
        .expect("the glyph")
        .draw(
            DrawSettings::unhinted(Size::new(1000.0), LocationRef::default()),
            &mut edges,
        )
        .expect("an outline");
    let turned = |(x, y): (f32, f32)| if across { (y, x) } else { (x, y) };
    let edges: Vec<_> = edges
        .all
        .iter()
        .map(|&(a, b)| (turned(a), turned(b)))
        .collect();
    let low = edges.iter().map(|e| e.0.1).fold(f32::MAX, f32::min);
    let high = edges.iter().map(|e| e.0.1).fold(f32::MIN, f32::max);
    let at = low + (high - low) * up;
    let mut crossings: Vec<(f32, i32)> = edges
        .iter()
        .filter(|(a, b)| (a.1 <= at) != (b.1 <= at))
        .map(|&(a, b)| {
            let x = a.0 + (at - a.1) / (b.1 - a.1) * (b.0 - a.0);
            (x, if b.1 > a.1 { 1 } else { -1 })
        })
        .collect();
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut winding, mut from) = (0, 0.0);
    for (x, turn) in crossings {
        if winding == 0 {
            from = x;
        }
        winding += turn;
        if winding == 0 {
            return x - from;
        }
    }
    panic!("glyph {glyph} has no ink {up} of the way");
}

/// The sides of an outline as straight lines, curves cut into sixteen.
#[derive(Default)]
struct Edges {
    at: (f32, f32),
    start: (f32, f32),
    all: Vec<((f32, f32), (f32, f32))>,
}

impl Edges {
    fn to(&mut self, p: (f32, f32)) {
        self.all.push((self.at, p));
        self.at = p;
    }
}

impl OutlinePen for Edges {
    fn move_to(&mut self, x: f32, y: f32) {
        (self.at, self.start) = ((x, y), (x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to((x, y));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let p = self.at;
        for i in 1..=16 {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            self.to((
                u * u * p.0 + 2.0 * u * t * a + t * t * x,
                u * u * p.1 + 2.0 * u * t * b + t * t * y,
            ));
        }
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        panic!("the font is TrueType");
    }
    fn close(&mut self) {
        let start = self.start;
        self.to(start);
    }
}

/// On paper, a script's stem is at most 85 hundredths of that of the same character on the
/// line (all of it where the label is no larger than the smallest script), and not under three
/// fifths ([math RFC, "Script weight"]). The kit's notes are 14 units,
/// its boxes 17 and its titles 26, with 9 the smallest script.
#[test]
fn a_script_is_never_heavier_on_paper_than_its_base() {
    // Each character with the way its stem is scanned.
    let characters = [
        ("k", false, 0.2),
        ("l", false, 0.5),
        ("x", false, 0.3),
        ("P", false, 0.3),
        ("1", false, 0.4),
        ("0", false, 0.5),
        ("-", true, 0.5),
        ("+", true, 0.2),
        ("=", true, 0.2),
        ("(", false, 0.5),
    ];
    for bold in [false, true] {
        for size in [9, 11, 14, 17, 26, 48] {
            let style = MathStyle {
                size: size * 1024,
                smallest: 9 * 1024,
                bold,
                ..style(0)
            };
            for (character, across, up) in characters {
                let at = |source: &str, n: usize| {
                    let formula = fonts().formula(source, &style).expect("a character");
                    let set = formula.glyphs[n];
                    stem(set.glyph, across, up) * set.size as f32
                };
                for script in [format!("a_{character}"), format!("a^{character}")] {
                    let ratio = at(&script, 1) / at(character, 0);
                    // At 9 units the label is no larger than the smallest script.
                    let most = if size > 9 { 0.851 } else { 1.001 };
                    assert!(
                        (0.59..=most).contains(&ratio),
                        "{script} at {size}, bold {bold}: {ratio}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_subscript_sits_as_low_after_a_word_as_after_a_letter() {
    let low = |source: &str| set(source).glyphs.last().map(|g| g.y);
    for word in [
        "\\log_2",
        "\\max_2",
        "\\mathrm{kg}_2",
        "\\operatorname{rank}_2",
    ] {
        assert_eq!(low(word), low("x_2"), "{word}");
    }
    assert!(low("\\frac{a}{b}_2") > low("x_2"), "a fraction drops it");
}

#[test]
fn scripts_do_not_shrink_past_the_smallest_size() {
    let sizes = |source: &str, smallest: i32| {
        let formula = fonts()
            .formula(
                source,
                &MathStyle {
                    smallest,
                    ..style(0)
                },
            )
            .expect(source);
        formula.glyphs.iter().map(|g| g.size).collect::<Vec<_>>()
    };
    assert_eq!(sizes("x^{a^b}", 700), [1000, 700, 700]);
    assert_eq!(sizes("x^a", 2000), [1000, 1000], "nor past the label's own");
}

#[test]
fn what_cannot_be_set_is_named() {
    let error = |source: &str, font: usize| fonts().formula(source, &style(font)).unwrap_err();
    assert_eq!(error("a\u{4e2d}", 0), MathError::MissingGlyph('\u{4e2d}'));
    assert_eq!(error("x", 1), MathError::NoMathTable);
    assert!(matches!(error("\\no", 0), MathError::Refused(_)));
}

fn bold_glyphs(source: &str) -> Vec<u16> {
    let style = MathStyle {
        size: 26 * 1024,
        bold: true,
        ..style(0)
    };
    let formula = fonts().formula(source, &style).expect(source);
    formula.glyphs.iter().map(|g| g.glyph).collect()
}

/// In a bold label a letter keeps its weight under an accent, whose dot or hat is light.
#[test]
fn a_bold_letter_keeps_its_weight_under_an_accent() {
    for letter in ["T", "k", "v", "e"] {
        for accent in ["dot", "hat", "bar", "vec"] {
            let under = bold_glyphs(&format!("\\{accent}{{{letter}}}"));
            assert_eq!(under[0], bold_glyphs(letter)[0], "\\{accent}{{{letter}}}");
        }
    }
    // A dotless i under its accent is as heavy as the i it stands for would be.
    let dotless = bold_glyphs("\\hat{i}")[0];
    let light = MathStyle {
        size: 26 * 1024,
        ..style(0)
    };
    let light = fonts().formula("\\hat{i}", &light).expect("light");
    assert_ne!(dotless, light.glyphs[0].glyph);
}

/// A unit beside a sign that has no heavier form keeps the weight of its letters and digits.
#[test]
fn a_bold_unit_keeps_its_weight_beside_a_light_sign() {
    for (with, alone) in [
        ("60\\,^\\circ\\mathrm{C}", ["60", "\\mathrm{C}"]),
        ("5\\,\\mu\\mathrm{s}+\\dot{T}", ["5", "\\mathrm{s}"]),
    ] {
        let found = bold_glyphs(with);
        for part in alone {
            for glyph in bold_glyphs(part) {
                assert!(found.contains(&glyph), "{part} in {with}");
            }
        }
    }
}
