//! Generated kits with odd values: what a kit does between its numbers and the checked scene
//! (line heights, tracking, padding, strokes, sizes at the ends of what is valid) is only tested.
//! A few hundred kits, each drawing generated figures and the charts of the corpus; every one
//! that says `ok` goes through the overlap detector, and a share of them through the pixel audit.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tympan_engine::{KitFiles, Want};
use tympan_text::Fonts;

use crate::pixels::{alone, at_width, in_the_svg, of_a_chart};
use crate::support::overlap::{Subject, detect, detect_snapped_in, render_in};
use crate::support::{Rng, generate, parallel, passing, setting};

/// A kit that extends the built-in one; its other files are the built-in kit's.
struct Odd(String);

impl KitFiles for Odd {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "kit.toml").then(|| self.0.clone().into_bytes())
    }
}

/// A length from `low` to `high` units in eighths, the ends more often than the middle.
fn length(rng: &mut Rng, low: u32, high: u32) -> f64 {
    let (low, high) = (low as usize * 8, high as usize * 8);
    let at = match rng.below(8) {
        0 => low,
        1 => high,
        _ => low + rng.below(high - low + 1),
    };
    at as f64 / 8.0
}

fn text(rng: &mut Rng, out: &mut String, role: &str, font: &str) {
    let size = length(rng, 4, 48);
    let line = (size * (7 + rng.below(12)) as f64 / 10.0 * 8.0)
        .round()
        .max(1.0)
        / 8.0;
    let tracking = length(rng, 0, 8) - 2.0;
    let _ = write!(
        out,
        "\n[text.{role}]\nfont = \"{font}\"\nsize = {size}\nweight = {}\ntracking = {tracking}\n\
         line_height = {line}\nuppercase = {}\n",
        100 + 100 * rng.below(9),
        rng.chance(20),
    );
}

fn kit(seed: u64) -> String {
    let rng = &mut Rng(seed);
    let mut out = String::from("kit = 1\nname = \"odd\"\nextends = \"tympan\"\n");
    for role in ["title", "box", "note", "group", "edge"] {
        if rng.chance(60) {
            let font = *rng.pick(&["sans", "display"]);
            text(rng, &mut out, role, font);
        }
    }
    for style in ["plain", "container"] {
        if rng.chance(70) {
            let (radius, stroke) = (length(rng, 0, 40), length(rng, 0, 12));
            let (mut down, mut across) = (length(rng, 0, 32), length(rng, 0, 32));
            // The least a corner asks, as the kit reader has it (K009); often exactly that.
            let round = (radius - stroke).max(0.0);
            let least = (round * (1.0 - 0.5_f64.sqrt())).ceil();
            let short = |side: f64| (round - side).max(0.0);
            if rng.chance(30) || short(down).hypot(short(across)) > round {
                (down, across) = (down.max(least), across.max(least));
                if rng.chance(50) {
                    (down, across) = (least, least);
                }
            }
            // Every plain box of a figure may take an outline, which asks for its room.
            let mut shape = String::new();
            if style == "plain" && rng.chance(40) {
                let name = *rng.pick(&["diamond", "pill", "oval", "circle", "person", "cloud"]);
                if name == "person" {
                    down = down.max(40.0);
                }
                shape = format!("shape = \"{name}\"\n");
            }
            let _ = write!(
                out,
                "\n[box.{style}]\n{shape}radius = {radius}\nstroke = {stroke}\npadding = [{down}, {across}]\n\
                 heading_gap = {}\n",
                length(rng, 0, 24),
            );
        }
    }
    for style in ["default", "dashed", "dotted", "thick"] {
        if rng.chance(if style == "default" { 80 } else { 30 }) {
            let _ = write!(
                out,
                "\n[edge.{style}]\nstroke = {}\ncorner = {}\nhead = \"{}\"\nhead_length = {}\n\
                 head_width = {}\nlabel_gap = {}\nlabel_margin = {}\n",
                length(rng, 1, 12),
                length(rng, 0, 40),
                rng.pick(&["arrow", "arrow", "none"]),
                1 + rng.below(12),
                1 + rng.below(12),
                length(rng, 0, 24),
                length(rng, 0, 24),
            );
        }
    }
    if rng.chance(70) {
        let _ = write!(
            out,
            "\n[spacing]\ncolumn_gap = {}\nrow_gap = {}\nclearance = {}\nlane_pitch = {}\n\
             margin = {}\ntitle_gap = {}\n",
            length(rng, 0, 80),
            length(rng, 0, 80),
            length(rng, 0, 32),
            length(rng, 1, 40),
            length(rng, 0, 48),
            length(rng, 0, 48),
        );
    }
    if rng.chance(50) {
        out.push_str("\n[table]\n");
        for (key, low, high) in [("head", 10, 30), ("row", 8, 24)] {
            let _ = writeln!(out, "{key} = {}", 2 * (low + rng.below(high - low)));
        }
        let _ = writeln!(out, "inset = {}", rng.below(16));
        for (key, low, high) in [
            ("padding", 0, 30),
            ("column_gap", 0, 40),
            ("key_gap", 0, 40),
            ("head_size", 6, 24),
            ("name_size", 6, 24),
            ("type_size", 6, 24),
            ("key_size", 6, 24),
        ] {
            if rng.chance(60) {
                let _ = writeln!(out, "{key} = {}", length(rng, low, high));
            }
        }
    }
    out
}

/// The charts of the corpus that carry their data.
fn charts() -> Vec<(String, Vec<u8>)> {
    let mut all = passing();
    all.retain(|(_, source)| {
        tympan_source::parse("figure.toml", source).is_ok_and(|f| f.charts().standalone().is_some())
    });
    assert!(all.len() >= 2, "only {} charts", all.len());
    all
}

#[derive(Default)]
struct Looked {
    faults: Vec<String>,
    drawn: usize,
    painted: usize,
    valid: bool,
}

fn look(seed: u64, n: usize, charts: &[(String, Vec<u8>)]) -> Looked {
    let mut looked = Looked::default();
    let odd = Odd(kit(Rng(seed ^ n as u64).word()));
    let Ok(resolved) = tympan_kit::resolve(&odd, "light") else {
        return looked;
    };
    looked.valid = true;
    let fonts = Fonts::new(&resolved.typography.fonts);
    let mut figures: Vec<(String, Vec<u8>)> = (0..4)
        .map(|i| {
            let number = (n * 4 + i) as u64;
            let source = generate::numbered(seed, number).into_bytes();
            (format!("kit {seed}/{n}, figure {number}"), source)
        })
        .collect();
    let source = generate::tabled(seed, n as u64).into_bytes();
    figures.push((format!("kit {seed}/{n}, tables {n}"), source));
    let (name, source) = &charts[n % charts.len()];
    figures.push((format!("kit {seed}/{n}, {name}"), source.clone()));
    for (at, (name, source)) in figures.iter().enumerate() {
        let drawn = render_in(source, Want::Svg, Some(&odd));
        let Some(file) = drawn.artifact else {
            assert!(!drawn.report.ok(), "{name}: ok without a file");
            continue;
        };
        // The detector places the figure again, in the theme it asks for.
        let Some(subject) = Subject::in_kit(source, &odd) else {
            looked.faults.push(format!("{name}: ok, and not placed"));
            continue;
        };
        if subject.figure.style.theme.is_some() {
            continue;
        }
        looked.drawn += 1;
        if !String::from_utf8_lossy(source).contains("[[allow]]") {
            let found = detect(&subject, &file);
            looked
                .faults
                .extend(found.into_iter().map(|f| format!("{name}: {f}")));
        }
        // Painting is slow: of each kit, one generated figure and its chart. A canvas too wide
        // to paint at the audit's four pixels to a unit is left to the detector.
        let drawing = subject.placed.drawing();
        let wide = drawing.width.max(drawing.height) > 3500 * 1024;
        if (at != n % 4 && at != 4) || wide {
            continue;
        }
        looked.painted += 1;
        alone(name, &subject, &fonts, &mut looked.faults);
        of_a_chart(name, &subject, &fonts, &mut looked.faults);
        let (drawing, scene) = (subject.placed.drawing(), subject.placed.scene());
        in_the_svg(name, drawing, scene, &file, &mut looked.faults);
        let width = 200 + Rng(n as u64).below(1400) as u32;
        for width in [None, Some(width)] {
            at_width(
                name,
                source,
                Some(&odd),
                &subject,
                &fonts,
                width,
                &mut looked.faults,
            );
        }
        let snapped = detect_snapped_in(source, width, &odd).unwrap_or_default();
        looked
            .faults
            .extend(snapped.into_iter().map(|f| format!("{name}: {f}")));
    }
    if !looked.faults.is_empty()
        && let Some(keep) = std::env::var_os("AUDIT_KEEP")
    {
        let dir = std::path::Path::new(&keep).join(n.to_string());
        std::fs::create_dir_all(&dir).expect("a directory");
        std::fs::write(dir.join("kit.toml"), &odd.0).expect("a kept kit");
        for (name, source) in &figures {
            let number = name.rsplit([' ', '/']).next().unwrap_or(name);
            std::fs::write(dir.join(format!("{number}.toml")), source).expect("a kept figure");
        }
    }
    looked
}

#[test]
fn odd_kits_that_say_ok_draw_what_was_checked() {
    let seed = setting("AUDIT_SEED", 28);
    let count = setting("AUDIT_KITS", 240) as usize;
    let charts = charts();
    let looked = parallel(count, |n| look(seed, n, &charts));
    let valid = looked.iter().filter(|l| l.valid).count();
    let drawn: usize = looked.iter().map(|l| l.drawn).sum();
    let painted: usize = looked.iter().map(|l| l.painted).sum();
    let mut kinds: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    for fault in looked.iter().flat_map(|l| &l.faults) {
        let kind = fault.split(": ").nth(1).unwrap_or(fault);
        kinds.entry(kind).or_default().push(fault);
    }
    println!("{valid} of {count} kits valid, {drawn} figures ok, {painted} painted");
    let report: String = kinds
        .iter()
        .map(|(kind, faults)| {
            let some: Vec<&str> = faults.iter().take(4).map(|f| f.as_str()).collect();
            format!(
                "{kind}: {} findings, such as\n  {}\n",
                faults.len(),
                some.join("\n  ")
            )
        })
        .collect();
    assert!(kinds.is_empty(), "seed {seed}\n{report}");
    assert!(valid * 2 > count, "only {valid} of {count} kits are valid");
    assert!(
        drawn * 3 > count,
        "only {drawn} figures pass: the test has gone blind"
    );
}

/// Figures a generated kit drew with a finding, cut to the least that shows it: the issue, what
/// the kit says on top of the built-in one, and the figure.
const FIXED: &[(u32, &str, &str)] = &[
    // With no gap under a heading, a symbol ended on the line its container's box began.
    (
        288,
        "[box.container]\nheading_gap = 0\n",
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Depot\"\nsymbol = \"store\"\nareas = \"b\"\n\
         [box.b]\nlabel = \"Bay\"\n",
    ),
    // Lines less than a unit apart closed up when each baseline went to the grid.
    (
        301,
        "[text.box]\nsize = 4.375\nline_height = 3.5\n",
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"f\u{30c}\\nOrchard\\nJar\"\n",
    ),
    // A head wider than its box covered the run that led round to it.
    (
        305,
        "[edge.default]\nstroke = 7\ncorner = 0\nhead_width = 12\n[spacing]\nmargin = 24\n",
        "[figure]\nareas = \"\"\"\nb0 b1\n. .\n. .\n\"\"\"\n[box.b0]\nlabel = \"a\"\n\
         [box.b1]\nlabel = \"Internationalisation\"\n[[edge]]\nfrom = \"b1\"\nto = \"b0\"\n\
         lane = \"left\"\nfrom_port = \"s:3/4\"\n",
    ),
];

#[test]
fn the_fixed_bugs_of_odd_kits_stay_fixed() {
    for (issue, lines, source) in FIXED {
        let kit = "kit = 1\nname = \"odd\"\nextends = \"tympan\"\n";
        let odd = Odd(format!("{kit}{lines}"));
        let source = source.as_bytes();
        let file = render_in(source, Want::Svg, Some(&odd))
            .artifact
            .expect("a file");
        let subject = Subject::in_kit(source, &odd).expect("an ok figure");
        let found = detect(&subject, &file);
        assert!(found.is_empty(), "#{issue} shows again: {found:?}");
    }
}

/// A kit of a directory of the kit reader's fixtures.
struct Fixture(&'static str);

impl KitFiles for Fixture {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let fixtures = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/tympan-kit/tests/fixtures"
        );
        std::fs::read(format!("{fixtures}/{}/{path}", self.0)).ok()
    }
}

/// Symbols with round ends and corners, on leaf boxes and on a container, at several widths:
/// what they paint is inside what was checked, in the SVG, in the PNG and snapped.
#[test]
fn round_ends_of_a_symbol_are_inside_what_was_checked() {
    let source = br#"[figure]
alt = "A seedling, a kite and a bell."
areas = "a b"
[box.a]
label = "Shed"
symbol = "sprout"
areas = "kite"
[box.kite]
label = "Kite"
symbol = "kite"
[box.b]
label = "Bell"
symbol = "bell"
"#;
    let kit = Fixture("round-ends");
    let subject = Subject::in_kit(source, &kit).expect("placed");
    let fonts = Fonts::new(
        &tympan_kit::resolve(&kit, "light")
            .expect("a kit")
            .typography
            .fonts,
    );
    let drawn = render_in(source, Want::Svg, Some(&kit));
    assert!(drawn.report.ok(), "{:?}", drawn.report);
    let file = drawn.artifact.expect("drawn");
    let mut faults = detect(&subject, &file);
    alone("round", &subject, &fonts, &mut faults);
    let (drawing, scene) = (subject.placed.drawing(), subject.placed.scene());
    in_the_svg("round", drawing, scene, &file, &mut faults);
    for width in [None, Some(137), Some(400), Some(1900)] {
        let painted = at_width(
            "round",
            source,
            Some(&kit),
            &subject,
            &fonts,
            width,
            &mut faults,
        );
        assert!(painted.is_some() || width == Some(137), "{width:?}");
        if let Some(width) = width {
            faults.extend(detect_snapped_in(source, width, &kit).unwrap_or_default());
        }
    }
    assert!(faults.is_empty(), "{faults:?}");
}
