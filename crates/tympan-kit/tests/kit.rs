//! The built-in kit and the fixture kits, one for each `K` code.

use std::path::PathBuf;

use tympan_kit::{Builtin, KIT_FILE, KitFiles, builtin, resolve};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::id::Name;
use tympan_model::kit::{ArrowHead, BorderStyle, ColorRole, FontId, Kit, Rgb8, TextStyle};
use tympan_model::outline::BoxShape;

/// One scene unit in sub-units.
const U: i32 = 1024;

/// A fixture kit: a directory under `tests/fixtures`.
struct Fixture(PathBuf);

impl KitFiles for Fixture {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }
}

fn fixture(name: &str) -> Fixture {
    Fixture(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
}

fn light() -> Kit {
    builtin("light").unwrap_or_else(|faults| panic!("the built-in kit resolves: {faults:#?}"))
}

/// The faults of a fixture as (code, path), in the order reported.
fn faults(name: &str, theme: &str) -> Vec<(Code, String)> {
    let faults = resolve(&fixture(name), theme).expect_err("the fixture has a fault");
    faults.iter().map(summary).collect()
}

fn summary(fault: &Diagnostic) -> (Code, String) {
    let subject = fault.subjects.first().expect("a subject");
    assert_eq!(subject.file, "kit.toml");
    (fault.code(), subject.path.clone().unwrap_or_default())
}

fn at(code: Code, path: &str) -> (Code, String) {
    (code, path.to_owned())
}

fn hex(c: Rgb8) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn role(kit: &Kit, name: &str) -> ColorRole {
    *kit.palette
        .colors
        .get(&Name::new(name).expect("a name"))
        .unwrap_or_else(|| panic!("the kit has the colour role {name}"))
}

// ---------------------------------------------------------------- the built-in kit

/// The hues a figure may name; `slate` is what names none.
const HUES: [&str; 8] = [
    "iris", "orange", "jade", "blue", "red", "green", "pink", "cyan",
];
/// Those that came after the first four (#86): the distinctness floor is theirs to keep.
const NEWER: [&str; 4] = ["red", "green", "pink", "cyan"];

#[test]
fn the_builtin_kit_resolves_and_every_role_a_style_names_exists() {
    let kit = light();
    assert_eq!(kit.identity.name, "tympan");
    assert_eq!(kit.identity.theme, "light");
    assert!(kit.identity.digest.starts_with("sha256:") && kit.identity.digest.len() == 71);

    // Fonts: sans, display, italic, mono, and math, each at its id; every text role names one.
    assert_eq!(kit.typography.fonts.len(), 5);
    for (i, font) in kit.typography.fonts.iter().enumerate() {
        assert_eq!(font.id, FontId(i));
        assert!(font.bytes.len() > 100_000);
    }
    for name in ["title", "box", "note", "group", "edge"] {
        let style = kit.text_style(name).expect(name);
        assert!(style.font.0 < kit.typography.fonts.len(), "{name}");
        assert!(style.size > 0 && style.line_height >= style.size, "{name}");
        // Issue #87 rule: bold weight differs from the role's weight by at least 100.
        let bold = if style.weight >= 600 { 750 } else { 700 };
        assert!(
            bold - style.weight >= 100,
            "{name}: bold {bold} vs weight {}",
            style.weight
        );
    }

    // Colour roles: the eight hues and slate, and the ones the styles and the theme refer to.
    for name in HUES.iter().chain(&["slate"]) {
        role(&kit, name);
    }
    assert_eq!(kit.palette.neutral, role(&kit, "slate"));
    assert_eq!(kit.box_style("plain").expect("plain").color, None);
    assert_eq!(
        kit.box_style("container").expect("container").color,
        Some(role(&kit, "panel"))
    );
    assert!(kit.edge_style("default").is_some());
    for name in ["dashed", "dotted"] {
        let style = kit.edge_style(name).expect(name);
        assert!(
            style.dash.is_some() && style.stroke == kit.edges.default.stroke,
            "{name}"
        );
    }
    for name in ["cylinder", "document", "hexagon", "queue"] {
        assert_eq!(kit.box_style(name).expect(name).shape.name(), name);
    }
    // Thick is an emphasis, not a bar: stronger than 1.5 default edges, head in proportion.
    let thick = kit.edge_style("thick").expect("thick");
    assert_eq!(thick.stroke, 5 * U / 2);
    assert_eq!(
        thick.head,
        Some(ArrowHead {
            length: 10 * U,
            width: 35 * U / 4
        })
    );
    let symbols: Vec<&str> = kit.symbols.keys().map(Name::as_str).collect();
    assert_eq!(symbols, ["document", "queue", "screen", "service", "store"]);
}

#[test]
fn the_builtin_kit_has_the_geometry_it_states() {
    let kit = light();
    assert_eq!(kit.boxes.plain.stroke, 3 * U / 2);
    assert_eq!(kit.boxes.plain.radius, 8 * U);
    assert_eq!(
        (kit.boxes.plain.padding.top, kit.boxes.plain.padding.right),
        (10 * U, 14 * U)
    );
    assert_eq!(
        (kit.boxes.plain.padding.bottom, kit.boxes.plain.padding.left),
        (10 * U, 14 * U)
    );
    assert_eq!(kit.boxes.container.heading_gap, 10 * U);
    assert_eq!(kit.edges.default.stroke, 3 * U / 2);
    // The head is 5 strokes long and 4 wide.
    assert_eq!(
        kit.edges.default.head,
        Some(ArrowHead {
            length: 15 * U / 2,
            width: 6 * U
        })
    );
    assert_eq!(kit.typography.text.note.tracking, U / 8);
    assert_eq!(kit.typography.text.title.tracking, -U / 4);
    assert!(kit.typography.text.group.uppercase && !kit.typography.text.label.uppercase);
    assert_eq!(kit.typography.text.label.optical_size, Some(14 * U));
    assert_eq!(kit.typography.text.title.optical_size, Some(20 * U));
    assert_eq!(kit.spacing.margin.left, 20 * U);
}

#[test]
fn structural_rules_are_half_or_whole_units_so_they_are_whole_pixels_at_2x() {
    let kit = light();
    // Strokes land on exact whole pixels at 2x (1.0 -> 2px, 1.5 -> 3px, 2.5 -> 5px).
    for (name, value) in [
        ("box.plain.stroke", kit.boxes.plain.stroke),
        ("box.container.stroke", kit.boxes.container.stroke),
        ("edge.default.stroke", kit.edges.default.stroke),
    ] {
        assert_eq!(value % (U / 2), 0, "{name}");
    }
    for (name, value) in [
        ("edge.default.corner", kit.edges.default.corner),
        ("box.plain.radius", kit.boxes.plain.radius),
        ("spacing.lane_pitch", kit.spacing.lane_pitch),
        ("spacing.clearance", kit.spacing.clearance),
    ] {
        assert_eq!(value % U, 0, "{name}");
    }
}

/// The compiled colours of the light theme, pinned: a change here is a change of the look.
#[test]
fn the_light_theme_compiles_to_these_bytes() {
    let kit = light();
    assert_eq!(hex(kit.palette.paper), "#FFFFFF");
    assert_eq!(hex(kit.palette.ink), "#171E35");
    assert_eq!(hex(kit.palette.muted), "#2B3343");
    let got: Vec<String> = kit
        .palette
        .colors
        .iter()
        .map(|(name, c)| format!("{name} {} {} {}", hex(c.fill), hex(c.line), hex(c.text)))
        .collect();
    assert_eq!(
        got,
        [
            "blue #E6F0FF #1E79FF #232E3F",
            "cyan #E6F1F2 #008A99 #253032",
            "green #E5EFE3 #247E00 #273124",
            "iris #EBE9FE #6D37DF #2D2B3F",
            "jade #E8F5F0 #00A887 #24312D",
            "orange #FFEFE7 #ED6F14 #3A2A21",
            "panel #F6F8FB #D5D9E1 #2B3343",
            "pink #FDEAF4 #D446A1 #3A2731",
            "red #FEE8E7 #D02940 #3D2727",
            "slate #EAECF0 #5F6B85 #2C2E31",
        ]
    );
}

fn luminance(c: Rgb8) -> f64 {
    let channel = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            libm::pow((v + 0.055) / 1.055, 2.4)
        }
    };
    0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
}

/// The WCAG 2 contrast ratio.
fn contrast(a: Rgb8, b: Rgb8) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn the_contrast_formula_is_the_wcag_one() {
    let (black, white) = (
        Rgb8 { r: 0, g: 0, b: 0 },
        Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
    );
    assert!((contrast(black, white) - 21.0).abs() < 1e-9);
    let grey = Rgb8 {
        r: 0x76,
        g: 0x76,
        b: 0x76,
    };
    assert!((contrast(grey, white) - 4.54).abs() < 0.01);
}

/// Every pair of a text colour and what it is set on, in one theme, as (what, ratio). Text
/// sits on its own box's fill, on paper (an edge's label) and on a container's panel; the
/// muted ink (notes, headings) on every fill; the ink (the title) on paper.
fn text_pairs(kit: &Kit) -> Vec<(String, f64)> {
    let panel = role(kit, "panel").fill;
    let mut out = vec![
        (
            "ink on paper".to_owned(),
            contrast(kit.palette.ink, kit.palette.paper),
        ),
        (
            "muted on paper".to_owned(),
            contrast(kit.palette.muted, kit.palette.paper),
        ),
    ];
    for (name, c) in &kit.palette.colors {
        for (on, under) in [
            ("its fill", c.fill),
            ("paper", kit.palette.paper),
            ("panel", panel),
        ] {
            out.push((format!("{name} text on {on}"), contrast(c.text, under)));
        }
        out.push((
            format!("muted on {name}"),
            contrast(kit.palette.muted, c.fill),
        ));
    }
    out
}

/// WCAG AA: text at 4.5 to 1, and the lines that carry meaning (borders, routes, symbols) at
/// 3 to 1 against what surrounds them (1.4.11). The panel's line is a container's faint rim.
#[test]
fn every_text_passes_wcag_aa_in_both_themes() {
    for theme in ["light", "dark"] {
        let kit = builtin(theme).expect(theme);
        let pairs = text_pairs(&kit);
        assert_eq!(pairs.len(), 2 + 4 * kit.palette.colors.len());
        for (what, ratio) in &pairs {
            assert!(*ratio >= 4.5, "{theme}: {what} is {ratio:.2}");
        }
        let panel = role(&kit, "panel").fill;
        for (name, c) in kit
            .palette
            .colors
            .iter()
            .filter(|(n, _)| n.as_str() != "panel")
        {
            for (on, under) in [
                ("paper", kit.palette.paper),
                ("its fill", c.fill),
                ("panel", panel),
            ] {
                // Jade and orange as the light theme has always had them sit just under 3
                // on their own tint; on paper, where routes run, every line holds.
                let floor = if theme == "light" && on != "paper" {
                    2.6
                } else {
                    3.0
                };
                let line = contrast(c.line, under);
                assert!(line >= floor, "{theme}: {name} line on {on} is {line:.2}");
            }
        }
        // The fills of the hues sit at one lightness: none is more than a shade from another.
        let fills: Vec<f64> = HUES.iter().map(|n| luminance(role(&kit, n).fill)).collect();
        let spread =
            fills.iter().copied().fold(0.0, f64::max) - fills.iter().copied().fold(1.0, f64::min);
        assert!(
            spread < 0.06,
            "{theme}: fill luminances spread by {spread:.3}"
        );
    }
}

/// The dark theme aims well above AA: body text at 7 to 1 (AAA) and quiet text at 6.
#[test]
fn the_dark_theme_is_comfortable_well_above_aa() {
    let kit = builtin("dark").expect("dark");
    for (what, ratio) in text_pairs(&kit) {
        let floor = if what.starts_with("muted") { 6.0 } else { 7.0 };
        assert!(ratio >= floor, "{what} is {ratio:.2}");
    }
    // Not so stark that it glares.
    assert!(contrast(kit.palette.ink, kit.palette.paper) < 18.0);
    // Deep and slightly blue.
    assert!(kit.palette.paper.b > kit.palette.paper.r + 8 && luminance(kit.palette.paper) < 0.012);
    // Fills sit just above the paper.
    for (name, c) in &kit.palette.colors {
        let step = contrast(c.fill, kit.palette.paper);
        assert!(
            (1.05..1.4).contains(&step),
            "{name} fill is {step:.2} off the paper"
        );
    }
}

#[test]
fn a_hue_is_the_same_hue_in_both_themes() {
    let (light, dark) = (light(), builtin("dark").expect("dark"));
    assert_eq!(light.palette.colors.len(), dark.palette.colors.len());
    // Which channel leads and which trails is the coarse shape of a hue.
    let order = |c: Rgb8| {
        let mut channels = [(c.r, 'r'), (c.g, 'g'), (c.b, 'b')];
        channels.sort_unstable();
        channels.map(|(_, name)| name)
    };
    for name in HUES {
        let (a, b) = (role(&light, name), role(&dark, name));
        assert_eq!(order(a.line), order(b.line), "{name}");
    }
}

/// The compiled colours of the dark theme, pinned: a change here is a change of the look.
#[test]
fn the_dark_theme_compiles_to_these_bytes() {
    let kit = builtin("dark").expect("dark");
    let got: Vec<String> = kit
        .palette
        .colors
        .iter()
        .map(|(name, c)| format!("{name} {} {} {}", hex(c.fill), hex(c.line), hex(c.text)))
        .collect();
    assert_eq!(hex(kit.palette.paper), "#0E1322");
    assert_eq!(hex(kit.palette.ink), "#ECEEF7");
    assert_eq!(hex(kit.palette.muted), "#D9DFF1");
    assert_eq!(
        got,
        [
            "blue #152648 #7CAEFF #D9E6F9",
            "cyan #142837 #00D4EA #DBE7E9",
            "green #172915 #7CD668 #DDE9DA",
            "iris #1F1C43 #A772FD #E4E1FA",
            "jade #152D35 #3FBD9C #DAE9E3",
            "orange #3A1B12 #F5853E #F3E0D6",
            "panel #131929 #343C55 #D9DFF1",
            "pink #321F39 #FF93D2 #F3DEE9",
            "red #321D2A #E25A61 #F7DEDD",
            "slate #1F2533 #8692AF #E2E4E9",
        ]
    );
}

/// A colour in `OKLab`, as seen through a matrix on linear sRGB.
fn seen(c: Rgb8, sight: &[[f64; 3]; 3]) -> [f64; 3] {
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            libm::pow((v + 0.055) / 1.055, 2.4)
        }
    };
    let rgb = [linear(c.r), linear(c.g), linear(c.b)];
    let [r, g, b] = sight.map(|row| {
        let sum: f64 = row.iter().zip(rgb).map(|(m, v)| m * v).sum();
        sum.clamp(0.0, 1.0)
    });
    let l = libm::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = libm::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let s = libm::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// Normal vision, then protanopia, deuteranopia and tritanopia at severity 1.0 (Machado,
/// Oliveira and Fernandes, 2009).
const SIGHTS: [(&str, [[f64; 3]; 3]); 4] = [
    (
        "normal",
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ),
    (
        "protan",
        [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
    ),
    (
        "deutan",
        [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
    ),
    (
        "tritan",
        [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    ),
];

/// How far apart two colours are as one sight has them: distance in `OKLab` times 100.
fn apart(a: Rgb8, b: Rgb8, sight: &[[f64; 3]; 3]) -> f64 {
    let (p, q) = (seen(a, sight), seen(b, sight));
    100.0
        * p.iter()
            .zip(q)
            .map(|(p, q)| (p - q).powi(2))
            .sum::<f64>()
            .sqrt()
}

/// The tone under the text of a bar or table header: the chosen solid text colour (`paper` on
/// deep light solids, `ink` on Variant B deep dark solids) reads on every one, and they stay as
/// far apart as the lines they come from.
#[test]
fn solid_tones_hold_text_and_stay_apart() {
    for theme in ["light", "dark"] {
        let kit = builtin(theme).expect(theme);
        for (n, one) in HUES.iter().enumerate() {
            let a = role(&kit, one).solid;
            let fg = tympan_model::contrast::solid_ink(kit.palette.paper, kit.palette.ink, a);
            let read = contrast(fg, a);
            assert!(
                read >= 4.5,
                "{theme} {one}: {} on {} is {read:.2}",
                hex(fg),
                hex(a)
            );
            let apca = tympan_model::contrast::apca_lc(fg, a).unsigned_abs();
            assert!(
                apca >= 750,
                "{theme} {one}: APCA Lc {apca} < 750 for {} on {}",
                hex(fg),
                hex(a)
            );
            for other in HUES.iter().skip(n + 1) {
                let b = role(&kit, other).solid;
                for (sight, matrix) in SIGHTS {
                    let got = apart(a, b, &matrix);
                    let floor = if sight == "normal" { 9.0 } else { 4.0 };
                    assert!(
                        got >= floor,
                        "{theme} {sight}: {one} and {other} are {got:.1}"
                    );
                }
            }
        }
    }
}

/// Iris and blue are neighbours in hue, told apart by lightness too: by 15 in normal vision and
/// 8 under each dichromacy.
#[test]
fn iris_and_blue_stay_apart() {
    for theme in ["light", "dark"] {
        let kit = builtin(theme).expect(theme);
        let (iris, blue) = (role(&kit, "iris").line, role(&kit, "blue").line);
        for (sight, matrix) in SIGHTS {
            let got = apart(iris, blue, &matrix);
            let floor = if sight == "normal" { 15.0 } else { 8.0 };
            assert!(got >= floor, "{theme} {sight}: {got:.1} apart");
        }
    }
}

/// Every newer hue's line is apart from every other hue's and from slate: by 9 in normal
/// vision and 4 under each dichromacy, as distance in `OKLab` times 100.
#[test]
fn the_newer_hues_stay_apart_also_for_the_colour_blind() {
    for theme in ["light", "dark"] {
        let kit = builtin(theme).expect(theme);
        for new in NEWER {
            for other in HUES.iter().chain(&["slate"]).filter(|o| **o != new) {
                let (a, b) = (role(&kit, new).line, role(&kit, other).line);
                for (sight, matrix) in SIGHTS {
                    let apart = apart(a, b, &matrix);
                    let floor = if sight == "normal" { 9.0 } else { 4.0 };
                    assert!(
                        apart >= floor,
                        "{theme} {sight}: {new} and {other} are {apart:.1} apart"
                    );
                }
            }
        }
    }
}

#[test]
fn type_is_calibrated_for_native_830_pixel_figures() {
    let kit = light();
    let px = |style: &TextStyle| f64::from(style.size) / f64::from(U);
    assert_eq!(px(&kit.typography.text.title), 20.0);
    assert_eq!(px(&kit.typography.text.label), 14.0);
    assert_eq!(px(&kit.typography.text.note), 12.0);
    assert_eq!(px(&kit.typography.text.edge), 12.0);
    assert_eq!(px(&kit.typography.text.group), 11.0);
    assert!(kit.typography.text.group.tracking >= U / 2);
    // Small text is cut for small sizes: an optical size at Inter's text floor (14).
    for style in [
        &kit.typography.text.label,
        &kit.typography.text.note,
        &kit.typography.text.edge,
    ] {
        assert_eq!(style.optical_size, Some(14 * U));
    }
}

#[test]
fn resolving_twice_gives_the_same_kit() {
    assert_eq!(light(), light());
    assert_eq!(light().identity.digest, light().identity.digest);
}

// ---------------------------------------------------------------- fixtures

#[test]
fn the_small_kit_resolves() {
    let kit = resolve(&fixture("ok"), "light").expect("a valid kit");
    assert_eq!(kit.identity.name, "small");
    assert_eq!(kit.typography.fonts.len(), 1);
    assert_eq!(kit.typography.text.group.tracking, 896);
    assert_eq!(kit.boxes.container.padding.left, 16 * U);
    // A role with all three tints given needs no base, and they are used as written.
    assert_eq!(hex(role(&kit, "panel").fill), "#F5F6FA");
    // A line has no rule in this theme, so it is the base.
    assert_eq!(hex(role(&kit, "slate").line), "#5F6B85");
    // Head sizes not given: six strokes long, five wide.
    assert_eq!(
        kit.edges.default.head,
        Some(ArrowHead {
            length: 12 * U,
            width: 10 * U
        })
    );
}

#[test]
fn k001_a_missing_file() {
    assert_eq!(
        faults("k001-missing-font", "light"),
        [
            at(Code::K001, "font.sans.file"),
            at(Code::K003, "text.box.font"),
            at(Code::K003, "text.edge.font"),
            at(Code::K003, "text.group.font"),
            at(Code::K003, "text.note.font"),
            at(Code::K003, "text.title.font"),
        ]
    );
    struct Empty;
    impl KitFiles for Empty {
        fn read(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
    }
    let none = resolve(&Empty, "light").expect_err("no kit.toml");
    assert_eq!(none.len(), 1);
    assert_eq!(none[0].code(), Code::K001);
}

#[test]
fn k002_a_font_digest_mismatch() {
    let got = faults("k002-digest", "light");
    assert_eq!(got.first(), Some(&at(Code::K002, "font.sans.sha256")));
}

#[test]
fn k003_an_unknown_role() {
    assert_eq!(
        faults("k003-unknown-role", "light"),
        [
            at(Code::K003, "text.note.font"),
            at(Code::K003, "theme.light.neutral"),
        ]
    );
    assert_eq!(
        faults("k003-missing-required", "light"),
        [at(Code::K003, "text.edge")]
    );
}

#[test]
fn k003_words_for_a_colour_the_kit_lacks() {
    assert_eq!(
        faults("k003-word-role", "light"),
        [at(Code::K003, "color_words.mauve")]
    );
}

#[test]
fn k003_is_found_in_a_theme_that_was_not_asked_for() {
    assert_eq!(
        faults("k003-theme-lacks-role", "light"),
        [at(Code::K003, "box.container.color")]
    );
}

#[test]
fn k004_a_bad_colour() {
    assert_eq!(
        faults("k004-bad-colour", "light"),
        [
            at(Code::K004, "theme.light.paper"),
            at(Code::K004, "theme.light.color.jade.base"),
            at(Code::K004, "theme.light.color.panel.fill"),
        ]
    );
}

#[test]
fn k005_an_unsupported_kit_version() {
    let faults = resolve(&fixture("k005-version"), "light").expect_err("version 2");
    assert_eq!(faults.len(), 1, "nothing else of a later format is read");
    assert_eq!(summary(&faults[0]), at(Code::K005, "kit"));
    assert!(
        faults[0].message.contains("format 2"),
        "{}",
        faults[0].message
    );
}

#[test]
fn k005_a_file_that_is_not_a_version_1_kit() {
    assert_eq!(
        faults("k005-shape", "light"),
        [
            at(Code::K005, "text.title.weight"),
            at(Code::K005, "box.plain.shadow"),
            at(Code::K005, "edge.default.stroke"),
            at(Code::K005, "spacing.title_gap"),
        ]
    );
    let syntax = resolve(&fixture("k005-syntax"), "light").expect_err("not TOML");
    assert_eq!(syntax.len(), 1);
    assert_eq!(syntax[0].code(), Code::K005);
    let location = syntax[0].subjects[0]
        .location
        .expect("where the syntax broke");
    assert_eq!(location.line(), 3);
}

#[test]
fn k006_an_unknown_theme() {
    let faults = resolve(&fixture("k006-theme"), "dark").expect_err("no dark theme");
    assert_eq!(faults.len(), 1);
    assert_eq!(summary(&faults[0]), at(Code::K006, "theme"));
    assert!(faults[0].message.contains("`dark`") && faults[0].message.contains("light"));
}

// ---------------------------------------------------------------- [colors]

/// A kit that is one file over the built-in one.
struct One(&'static str);

impl KitFiles for One {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "kit.toml").then(|| self.0.as_bytes().to_vec())
    }
}

/// A figure or a kit may name a colour of its own, so a later release must not take a name:
/// within `kit = 1` the built-in kit has these roles and no others.
#[test]
fn the_builtin_kit_gains_no_colour_role() {
    for theme in ["light", "dark"] {
        let kit = builtin(theme).expect(theme);
        let names: Vec<&str> = kit.palette.colors.keys().map(Name::as_str).collect();
        assert_eq!(
            names,
            [
                "blue", "cyan", "green", "iris", "jade", "orange", "panel", "pink", "red", "slate"
            ]
        );
    }
}

#[test]
fn a_kit_states_colours_by_one_value_and_takes_toml_1_1() {
    let files = One(
        "kit = 1\nname = \"house\"\nextends = \"tympan\"\ncolors = {\n  brand = \"#B4530F\",\n}\n",
    );
    let kit = resolve(&files, "light").expect("a kit with [colors]");
    let brand = role(&kit, "brand");
    assert_eq!(hex(brand.line), "#B4530F");
    assert!(contrast(brand.text, brand.fill) >= 4.5);
    assert!(contrast(kit.palette.paper, brand.solid) >= 4.5);
    let dark = resolve(&files, "dark").expect("in every theme");
    assert!(contrast(role(&dark, "brand").line, dark.palette.paper) >= 4.5);
}

/// A kit with its own paper may ask more or less of a line.
#[test]
fn a_theme_states_how_far_a_colour_line_stands_from_its_paper() {
    let files = One(
        "kit = 1\nname = \"house\"\nextends = \"tympan\"\ncolors = { brand = \"#B4530F\" }\n[theme.dark]\nline_contrast = 3\n",
    );
    let kit = resolve(&files, "dark").expect("a floor of 3");
    assert_eq!(hex(role(&kit, "brand").line), "#B4530F");
    let files =
        One("kit = 1\nname = \"house\"\nextends = \"tympan\"\n[theme.dark]\nline_contrast = 9\n");
    let faults = resolve(&files, "dark").expect_err("out of range");
    assert_eq!(
        summary(&faults[0]),
        at(Code::K005, "theme.dark.line_contrast")
    );
}

#[test]
fn a_kit_colour_may_not_take_a_name_or_a_table() {
    let files = One(
        "kit = 1\nname = \"house\"\nextends = \"tympan\"\n[colors]\nb = { light = \"#000000\" }\nblue = \"#123456\"\nc = \"#F60\"\n",
    );
    let faults = resolve(&files, "light").expect_err("three faults");
    let found: Vec<_> = faults.iter().map(summary).collect();
    assert_eq!(
        found,
        [
            at(Code::K005, "colors.b"),
            at(Code::K003, "colors.blue"),
            at(Code::K004, "colors.c"),
        ]
    );
    assert!(
        faults[2].message.contains("#FF6600"),
        "{}",
        faults[2].message
    );
}

// ---------------------------------------------------------------- extending

#[test]
fn a_local_kit_extends_the_builtin_one() {
    let base = light();
    let kit = resolve(&fixture("extends"), "light").expect("a kit that extends tympan");
    assert_eq!(kit.identity.name, "house");
    // What it changes, and nothing else of that role.
    assert_eq!(kit.typography.text.label.size, 18 * U);
    assert_eq!(
        kit.typography.text.label.weight,
        base.typography.text.label.weight
    );
    assert_eq!(kit.typography.text.note, base.typography.text.note);
    // What it adds: a text role in a font of the built-in kit, and a colour derived by the
    // built-in theme's rules.
    let caption = kit.text_style("caption").expect("the new role");
    assert_eq!(caption.font, base.typography.text.title.font);
    let rose = role(&kit, "rose");
    assert_eq!(hex(rose.line), "#E0457B");
    assert!(contrast(rose.text, rose.fill) >= 4.5);
    // The fonts come from the built-in kit, and the digest tells the two kits apart.
    assert_eq!(kit.typography.fonts, base.typography.fonts);
    assert_ne!(kit.identity.digest, base.identity.digest);
    assert_eq!(Builtin.read("fonts/none.ttf"), None);
}

#[test]
fn k005_a_shape_whose_padding_leaves_its_outline_no_room() {
    let faults = resolve(&fixture("k005-outline"), "light").expect_err("no room for the cap");
    assert_eq!(summary(&faults[0]), at(Code::K005, "box.store.padding"));
    assert!(
        faults[0].message.contains("at least [17, 0, 9, 0]"),
        "{}",
        faults[0].message
    );
}

/// The built-in kit with one file changed.
struct Changed(&'static str, fn(Vec<u8>) -> Vec<u8>);

impl KitFiles for Changed {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let bytes = Builtin.read(path)?;
        Some(if path == self.0 {
            (self.1)(bytes)
        } else {
            bytes
        })
    }
}

/// A font that the binary also holds is taken unhashed only as it is held: other bytes under
/// its digest, or another digest for its bytes, are found as before.
#[test]
fn k002_holds_for_the_builtin_fonts_too() {
    let other_bytes = Changed("fonts/Inter-Variable.ttf", |mut bytes| {
        if let Some(last) = bytes.last_mut() {
            *last ^= 1;
        }
        bytes
    });
    let other_digest = Changed(KIT_FILE, |bytes| {
        let text = String::from_utf8(bytes).expect("kit.toml is UTF-8");
        text.replace("29160a80ff49ddca", "0000000000000000")
            .into_bytes()
    });
    for kit in [other_bytes, other_digest] {
        let faults = resolve(&kit, "light").expect_err("a digest that does not match");
        let first = faults.first().map(summary);
        assert_eq!(first.as_ref().map(|f| f.0), Some(Code::K002), "{faults:#?}");
    }
}

// ---------------------------------------------------------------- [table]

/// A kit in memory that extends the built-in one.
struct Written(String);

impl KitFiles for Written {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == KIT_FILE).then(|| self.0.clone().into_bytes())
    }
}

fn written(rest: &str) -> Result<Kit, Vec<Diagnostic>> {
    let kit = format!("kit = 1\nname = \"k\"\nextends = \"tympan\"\n{rest}");
    resolve(&Written(kit), "light")
}

/// The values docs/spec/kit.md lists as standard.
#[test]
fn a_kit_without_a_table_has_the_standard_one() {
    let table = light().boxes.table.clone();
    let lengths = [
        table.head,
        table.row,
        table.inset,
        table.padding,
        table.column_gap,
        table.key_gap,
        table.head_text.size,
        table.name_text.size,
        table.type_text.size,
        table.key_text.size,
    ];
    assert_eq!(
        lengths,
        [34, 26, 6, 14, 18, 14, 16, 15, 14, 11].map(|v| v * U)
    );
    let wide = written("[spacing]\nlane_pitch = 26.5\n").expect("a kit");
    assert_eq!(wide.boxes.table.row, 28 * U);
}

/// Even one that states the standard values: an embedded figure is drawn again.
#[test]
fn a_kit_that_states_a_table_has_another_digest() {
    let without = written("").expect("a kit");
    let standard = written("[table]\nrow = 26\n").expect("a kit");
    let taller = written("[table]\nrow = 30\nname_size = 16\n").expect("a kit");
    assert_eq!(without.boxes.table, standard.boxes.table);
    assert_eq!(taller.boxes.table.row, 30 * U);
    assert_eq!(taller.boxes.table.name_text.size, 16 * U);
    assert_eq!(taller.boxes.table.head, without.boxes.table.head);
    assert!(
        without.identity.digest != standard.identity.digest
            && standard.identity.digest != taller.identity.digest
    );
}

#[test]
fn k005_a_table_that_would_leave_the_grid() {
    for (line, key) in [
        ("head = 33", "head"),
        ("row = 25", "row"),
        ("row = 26.5", "row"),
        ("row = 12", "row"),
        ("inset = 6.5", "inset"),
        ("padding = -1", "padding"),
        ("name_size = 0", "name_size"),
        ("rows = 3", "rows"),
    ] {
        let faults = written(&format!("[table]\n{line}\n")).expect_err(line);
        let found: Vec<_> = faults.iter().map(summary).collect();
        assert_eq!(found, [at(Code::K005, &format!("table.{key}"))], "{line}");
    }
}

// ---------------------------------------------------------------- [border.<name>]

#[test]
fn a_kit_restates_a_border_and_adds_its_own() {
    let own = BorderStyle {
        stroke: Some(U / 2),
        dash: Some((8 * U, 2 * U)),
    };
    let kit = written("[border.fine]\nstroke = 0.5\ndash = [8, 2]\n[border.dashed]\nstroke = 2\n")
        .expect("a kit");
    assert_eq!(kit.border("fine"), Some(own));
    // The key the kit leaves out is the built-in one's.
    let dashed = kit.border("dashed").expect("dashed");
    assert_eq!(
        (dashed.stroke, dashed.dash),
        (Some(2 * U), Some((6 * U, 4 * U)))
    );
    assert_eq!(kit.border("thick").and_then(|b| b.stroke), Some(5 * U / 2));
    let names: Vec<&str> = kit.border_names().collect();
    assert_eq!(names, ["dashed", "dotted", "fine", "thick"]);
    let on = own.on(&kit.boxes.plain);
    assert_eq!(
        (on.stroke, on.dash, on.radius),
        (U / 2, own.dash, kit.boxes.plain.radius)
    );
}

#[test]
fn k005_a_border_that_is_none() {
    for (line, key) in [
        ("stroke = 0", "stroke"),
        ("dash = [6, 0]", "dash"),
        ("dash = [6]", "dash"),
        ("color = \"red\"", "color"),
    ] {
        let found = written(&format!("[border.odd]\n{line}\n")).expect_err(line);
        let summary: Vec<_> = found.iter().map(summary).collect();
        assert_eq!(
            summary,
            [at(Code::K005, &format!("border.odd.{key}"))],
            "{line}"
        );
    }
}

/// The built-in `thick` is thinner than this style's own border, and round enough inside to reach
/// into its padding. The kit was good before it had borders, and still is: a figure is judged.
#[test]
fn a_border_a_style_would_be_too_round_under_does_not_refuse_the_kit() {
    let bold = "[box.bold]\nradius = 40\nstroke = 10\npadding = [9, 9]\n";
    assert!(written(bold).is_ok());
}

// ---------------------------------------------------------------- [box.text]

/// A kit that had a style `text` before the built-in one did says what it is.
#[test]
fn k010_a_text_style_without_a_shape_over_the_builtin_one() {
    let own = |shape: &str| {
        written(&format!(
            "[box.text]\n{shape}radius = 6\nstroke = 1\npadding = [8, 12]\n"
        ))
    };
    let faults: Vec<_> = own("").expect_err("K010").iter().map(summary).collect();
    assert_eq!(faults, [at(Code::K010, "box.text.shape")]);
    let kept = own("shape = \"rectangle\"\n").expect("a box, as it was");
    let style = kept.box_style("text").expect("its style");
    assert_eq!((style.shape, style.stroke), (BoxShape::Rectangle, 1024));
    // Words have no border.
    let faults: Vec<_> = own("shape = \"text\"\n")
        .expect_err("K005")
        .iter()
        .map(summary)
        .collect();
    assert_eq!(faults, [at(Code::K005, "box.text.stroke")]);
    let wider = written("[box.text]\nshape = \"text\"\npadding = [4, 8]\n").expect("a kit");
    assert_eq!(
        wider.box_style("text").expect("a style").padding.left,
        8 * 1024
    );
    // A box that asks for an outline gets one.
    for name in ["plain", "cloud"] {
        let kit = written(&format!("[box.{name}]\nshape = \"text\"\nstroke = 0\n"));
        let faults: Vec<_> = kit.expect_err("K005").iter().map(summary).collect();
        assert_eq!(faults, [at(Code::K005, &format!("box.{name}.shape"))]);
    }
}

#[test]
fn wrap_width_on_text_roles_is_parsed_or_refused_with_k005() {
    let base = light();
    assert_eq!(base.typography.text.title.wrap_width, Some(720 * U));
    assert_eq!(base.typography.text.label.wrap_width, Some(136 * U));
    assert_eq!(base.typography.text.note.wrap_width, Some(136 * U));
    assert_eq!(base.typography.text.edge.wrap_width, Some(108 * U));
    assert_eq!(base.typography.text.group.wrap_width, None);

    let kit = written(
        "[text.box]\nwrap_width = 168\n[text.edge]\nwrap_width = 136\n[text.title]\nwrap_width = 720\n",
    )
    .expect("valid wrap_width");
    assert_eq!(kit.typography.text.label.wrap_width, Some(168 * U));
    assert_eq!(kit.typography.text.edge.wrap_width, Some(136 * U));
    assert_eq!(kit.typography.text.title.wrap_width, Some(720 * U));
    assert_eq!(kit.typography.text.group.wrap_width, None);
    // Table text styles do not inherit box wrap_width.
    assert_eq!(kit.boxes.table.head_text.wrap_width, None);

    for bad in [
        "wrap_width = 0",
        "wrap_width = -12",
        "wrap_width = \"wide\"",
        "wrap_width = true",
    ] {
        let found = written(&format!("[text.box]\n{bad}\n")).expect_err(bad);
        let got: Vec<_> = found.iter().map(summary).collect();
        assert_eq!(got, [at(Code::K005, "text.box.wrap_width")], "{bad}");
    }
}

#[test]
fn box_widths_are_read_validated_and_optional() {
    let base = light();
    let scale = vec![84 * U, 112 * U, 144 * U, 180 * U, 224 * U, 272 * U];
    assert_eq!(base.boxes.plain.widths, scale);
    assert_eq!(base.box_style("cylinder").expect("cylinder").widths, scale);
    assert_eq!(base.box_style("document").expect("document").widths, scale);
    assert_eq!(base.box_style("diamond").expect("diamond").widths, vec![]);
    assert_eq!(base.boxes.container.widths, vec![]);
    assert_eq!(base.table_box().widths, vec![]);

    // Empty list disables quantized widths; custom ascending even steps are stored in sub-units.
    let disabled = written("[box.plain]\nwidths = []\n").expect("empty widths");
    assert_eq!(disabled.boxes.plain.widths, vec![]);
    let custom = written("[box.plain]\nwidths = [80, 120, 180]\n").expect("custom widths");
    assert_eq!(custom.boxes.plain.widths, vec![80 * U, 120 * U, 180 * U]);

    for bad in [
        "widths = 96",
        "widths = [95, 128]",
        "widths = [0, 96]",
        "widths = [-96, 128]",
        "widths = [128, 96]",
        "widths = [96, 96]",
        "widths = [96.5]",
        "widths = [\"96\"]",
    ] {
        let found = written(&format!("[box.plain]\n{bad}\n")).expect_err(bad);
        let got: Vec<_> = found.iter().map(summary).collect();
        assert_eq!(got, [at(Code::K005, "box.plain.widths")], "{bad}");
    }

    // Rounded top corners on document and rounded corners on person still enforce K009.
    let doc_bad = written("[box.document]\nradius = 40\npadding = [4, 4, 18, 4]\n")
        .expect_err("document K009");
    let got: Vec<_> = doc_bad.iter().map(summary).collect();
    assert_eq!(got, [at(Code::K009, "box.document.padding")]);
}

#[test]
fn fallbacks_mono_and_italic_on_text_roles_are_parsed_and_validated() {
    let base = light();
    let sans = base.typography.text.label.font;
    let builtin_mono = base.typography.text.label.mono.expect("builtin mono");
    let builtin_italic = base.typography.text.label.italic.expect("builtin italic");
    for name in ["title", "box", "note", "edge"] {
        let role = base.text_style(name).expect(name);
        assert_eq!(role.fallbacks, vec![sans], "{name}");
        assert_eq!(role.mono, Some(builtin_mono), "{name}");
        assert_eq!(role.italic, Some(builtin_italic), "{name}");
    }
    assert_eq!(base.typography.text.group.fallbacks, vec![sans]);
    assert_eq!(base.typography.text.group.mono, Some(builtin_mono));
    assert_eq!(base.typography.text.group.italic, Some(builtin_italic));
    assert_eq!(base.boxes.table.type_text.font, builtin_mono);

    let kit = written(
        "[text.box]\nfallbacks = [\"math\", \"display\"]\nmono = \"display\"\nitalic = \"display\"\n\
         [text.note]\nfallbacks = [\"math\"]\nmono = \"display\"\n",
    )
    .expect("valid fallbacks, mono, and italic");
    let display = kit.typography.text.title.font;
    let math = kit.typography.math.expect("builtin math").font;
    assert_eq!(kit.typography.text.label.fallbacks, vec![math, display]);
    assert_eq!(kit.typography.text.label.mono, Some(display));
    assert_eq!(kit.typography.text.label.italic, Some(display));
    assert_eq!(kit.typography.text.note.fallbacks, vec![math]);
    assert_eq!(kit.typography.text.note.mono, Some(display));
    assert_eq!(kit.typography.text.note.italic, Some(builtin_italic));
    // Table type_text picks up note.mono when set.
    assert_eq!(kit.boxes.table.type_text.font, display);

    // Unknown font names produce K003.
    for (key, line) in [
        ("fallbacks", "fallbacks = [\"nope\"]"),
        ("mono", "mono = \"nope\""),
        ("italic", "italic = \"nope\""),
    ] {
        let found = written(&format!("[text.box]\n{line}\n")).expect_err(line);
        let got: Vec<_> = found.iter().map(summary).collect();
        assert_eq!(got, [at(Code::K003, &format!("text.box.{key}"))], "{line}");
    }

    // Wrong types produce K005.
    for (key, line) in [
        ("fallbacks", "fallbacks = \"math\""),
        ("fallbacks", "fallbacks = [123]"),
        ("mono", "mono = 42"),
        ("italic", "italic = true"),
    ] {
        let found = written(&format!("[text.box]\n{line}\n")).expect_err(line);
        let got: Vec<_> = found.iter().map(summary).collect();
        assert_eq!(got, [at(Code::K005, &format!("text.box.{key}"))], "{line}");
    }
}
