//! PNG and snapped SVG of whole figures: the pixels across the rules, golden files, the snapped
//! scene against the snapped drawing, and the refusals.
//!
//! `TYMPAN_BLESS=1 cargo test -p tympan-engine --test png` rewrites the golden files.

use tympan_engine::{Bare, Options, Outcome, Want, run};
use tympan_export::{png, snapped_figure, snapped_scene};
use tympan_kernel::{CurveKind, CurvePiece, Point, Role, admit, check};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::kit::Rgb8;
use tympan_model::placed::Placed;
use tympan_model::scale::Scale;
use tympan_text::Fonts;

const BOXES: &str = include_str!("../../../examples/boxes.toml");
const PIPELINE: &str = include_str!("../../../examples/pipeline.toml");
const SYMBOLS: &str = include_str!("../../../examples/symbols.toml");

fn made(source: &str, theme: &str, want: Want) -> Outcome {
    let options = Options {
        theme,
        want,
        geometry: true,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

fn at(source: &str, width: u32) -> Outcome {
    made(
        source,
        "",
        Want::Png {
            width: Some(width),
            scale: Scale::ONE,
            upscale: true,
        },
    )
}

struct Image {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl Image {
    fn decode(bytes: &[u8]) -> Image {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        Image {
            width: info.width as usize,
            height: info.height as usize,
            data,
        }
    }

    fn at(&self, x: i64, y: i64) -> [u8; 3] {
        let at = (y as usize * self.width + x as usize) * 3;
        [self.data[at], self.data[at + 1], self.data[at + 2]]
    }
}

/// Where a length in scene units lands at `pixels` across `canvas` units: the RFC's rounding,
/// written out again so as not to take the exporter's word for it.
fn pixel(units: f64, pixels: f64, canvas: f64) -> i64 {
    (units * pixels / canvas + 0.5).floor() as i64
}

/// The pixels from `from` on are one colour for `thick`, and the two beside them differ from it.
fn solid(image: &Image, from: (i64, i64), step: (i64, i64), thick: i64, what: &str) {
    let get = |k: i64| image.at(from.0 + k * step.0, from.1 + k * step.1);
    let rule = get(0);
    for k in 1..thick {
        assert_eq!(get(k), rule, "{what}: {k} of {thick}");
    }
    let (before, after) = (get(-1), get(thick));
    assert_ne!(before, rule, "{what}: before");
    assert_ne!(after, rule, "{what}: after");
    // No partly covered row: what is beside the rule is the flat colour of the next pixel out.
    assert_eq!(before, get(-2), "{what}: blurred before");
    assert_eq!(after, get(thick + 1), "{what}: blurred after");
}

fn times(n: u32) -> Scale {
    Scale::parse(&n.to_string()).expect("a scale")
}

#[test]
fn the_rules_of_the_pipeline_are_whole_pixels_of_one_colour() {
    for width in [830, 1660, 533, 1333] {
        let outcome = at(PIPELINE, width);
        let image = Image::decode(outcome.artifact.as_deref().unwrap());
        assert_eq!(image.width, width as usize);
        let geometry: serde_json::Value =
            serde_json::from_slice(&tympan_engine::report::encode(&outcome.report)).unwrap();
        let canvas = geometry["canvas"]["width"].as_f64().unwrap();
        let p = f64::from(width);
        let number = |v: &serde_json::Value| v.as_f64().unwrap();
        // Kit v2.1: a box border is 1.5 units and a default route is 1.5 units.
        let border = pixel(1.5, p, canvas).max(1);
        let line = pixel(1.5, p, canvas).max(1);
        let (mut borders, mut legs) = (0, 0);
        for item in geometry["geometry"]["items"].as_array().unwrap() {
            if item["role"] != "box" {
                continue;
            }
            let r = &item["rect"];
            let (x, y) = (number(&r["x"]), number(&r["y"]));
            let (w, h) = (number(&r["width"]), number(&r["height"]));
            let (x0, y0) = (pixel(x, p, canvas), pixel(y, p, canvas));
            let (x1, y1) = (pixel(x + w, p, canvas), pixel(y + h, p, canvas));
            let what = format!("{width}: {}", item["id"]);
            // Between the rounded corner and the middle, where no route or text comes.
            let across = x0 + (x1 - x0) / 5;
            let down = y0 + (y1 - y0) / 4;
            solid(&image, (across, y0), (0, 1), border, &format!("{what} top"));
            solid(
                &image,
                (across, y1 - border),
                (0, 1),
                border,
                &format!("{what} bottom"),
            );
            solid(&image, (x0, down), (1, 0), border, &format!("{what} left"));
            solid(
                &image,
                (x1 - border, down),
                (1, 0),
                border,
                &format!("{what} right"),
            );
            borders += 4;
        }
        for route in geometry["geometry"]["routes"].as_array().unwrap() {
            let points = route["points"].as_array().unwrap();
            for pair in points.windows(2) {
                let (ax, ay) = (number(&pair[0][0]), number(&pair[0][1]));
                let (bx, by) = (number(&pair[1][0]), number(&pair[1][1]));
                let what = format!("{width}: {}", route["id"]);
                // The middle of the leg, clear of bends and the arrowhead.
                let low =
                    |centre: f64| (centre * p / canvas - line as f64 / 2.0 + 0.5).floor() as i64;
                if ay == by {
                    let x = pixel((ax + bx) / 2.0, p, canvas);
                    solid(&image, (x, low(ay)), (0, 1), line, &what);
                } else {
                    let y = pixel((ay + by) / 2.0, p, canvas);
                    solid(&image, (low(ax), y), (1, 0), line, &what);
                }
                legs += 1;
            }
        }
        assert_eq!((borders, legs), (20, 6), "{width}");
    }
}

fn golden(name: &str, bytes: &[u8]) {
    let path = format!("{}/tests/png_golden/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("TYMPAN_BLESS").is_some() {
        std::fs::write(&path, bytes).unwrap();
    }
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}.png changed");
}

#[test]
#[cfg_attr(
    not(all(target_os = "linux", target_arch = "x86_64")),
    ignore = "PNG bytes are promised on Linux x86_64 only"
)]
fn golden_files() {
    golden("pipeline-830", &at(PIPELINE, 830).artifact.unwrap());
    let symbols = made(
        SYMBOLS,
        "dark",
        Want::Png {
            width: Some(533),
            scale: Scale::ONE,
            upscale: true,
        },
    );
    golden("symbols-dark-533", &symbols.artifact.unwrap());
}

#[test]
fn a_scale_multiplies_the_width_and_the_report_gives_pixels() {
    let twice = made(
        PIPELINE,
        "",
        Want::Png {
            width: Some(415),
            scale: Scale::TWO,
            upscale: true,
        },
    );
    assert_eq!(twice.artifact, at(PIPELINE, 830).artifact);
    let size = twice.size.unwrap();
    assert_eq!((size.width.0 / 1024, size.height.0 / 1024), (830, 263));
    // With no width, one pixel to a scene unit.
    let natural = made(
        PIPELINE,
        "",
        Want::Png {
            width: None,
            scale: Scale::ONE,
            upscale: false,
        },
    );
    assert_eq!(natural.size.unwrap().width.0 / 1024, 672);
}

/// The pixels to a metre a PNG states, both ways the same.
fn density(outcome: &Outcome) -> u32 {
    let bytes = outcome.artifact.as_ref().unwrap();
    let reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let stated = reader.info().pixel_dims.unwrap();
    assert!(matches!(stated.unit, png::Unit::Meter));
    assert_eq!(stated.xppu, stated.yppu);
    stated.xppu
}

#[test]
fn a_png_states_the_density_that_shows_it_at_the_size_of_the_figure() {
    let scaled = |source: &str, scale| {
        made(
            source,
            "",
            Want::Png {
                width: None,
                scale: times(scale),
                upscale: false,
            },
        )
    };
    // One unit is a CSS pixel, 96 to the inch, whatever the scale: 3779.53 to the metre.
    assert_eq!(
        [1, 2, 3].map(|scale| density(&scaled(PIPELINE, scale))),
        [3780, 7559, 11339]
    );
    // A narrower image of the same figure is as much less dense: 529 of 672 pixels.
    assert_eq!(density(&at(PIPELINE, 529)), 2975);
    // A figure that says how wide it is placed is shown that wide: 672 pixels over 160 mm.
    let placed = format!("{PIPELINE}\n[figure.target]\nwidth_mm = 160\nmin_pt = 1\n");
    assert_eq!(density(&scaled(&placed, 1)), 4200);
    assert_eq!(density(&scaled(&placed, 2)), 8400);
}

#[test]
fn a_snapped_svg_is_in_pixels_and_has_its_own_ids() {
    let outcome = made(
        PIPELINE,
        "",
        Want::SnappedSvg {
            width: 830,
            upscale: true,
        },
    );
    let svg = String::from_utf8(outcome.artifact.unwrap()).unwrap();
    assert!(svg.contains("width=\"830\" height=\"263\""));
    let plain = String::from_utf8(made(PIPELINE, "", Want::Svg).artifact.unwrap()).unwrap();
    let prefix = |s: &str| s.split("id=\"").nth(1).unwrap()[..17].to_owned();
    assert_ne!(prefix(&svg), prefix(&plain));
}

fn placed(source: &str) -> (Placed, Fonts) {
    let figure = tympan_source::parse("f.toml", source.as_bytes()).unwrap();
    let kit = tympan_kit::builtin("light").unwrap();
    let fonts = Fonts::new(&kit.typography.fonts);
    let placed = tympan_layout::layout(&figure, &kit, &fonts).unwrap();
    (placed, fonts)
}

#[test]
fn every_line_pixel_lies_in_the_snapped_scene_and_the_scene_passes() {
    let (placed, fonts) = placed(PIPELINE);
    for pixels in (240..1700).step_by(97) {
        let drawing = snapped_figure(placed.scene(), placed.drawing(), pixels).unwrap();
        let scene = snapped_scene(placed.scene(), placed.drawing(), &drawing, pixels).unwrap();
        assert_eq!(scene.items.len(), placed.scene().items.len());
        let lines = Drawing {
            background: Rgb8 {
                r: 255,
                g: 255,
                b: 255,
            },
            ops: drawing
                .ops
                .iter()
                .filter(|op| matches!(op.kind, OpKind::Route { .. } | OpKind::Polygon { .. }))
                .cloned()
                .collect(),
            ..drawing.clone()
        };
        let image = Image::decode(&png(&lines, &fonts).unwrap());
        for y in 0..image.height as i64 {
            for x in 0..image.width as i64 {
                if image.at(x, y) == [255, 255, 255] {
                    continue;
                }
                let (cx, cy) = (x as i32 * 1024 + 512, y as i32 * 1024 + 512);
                let held = scene.items.iter().any(|item| {
                    matches!(item.role, Role::Segment | Role::Mark)
                        && item.rect.x0 < cx + 512
                        && cx - 512 < item.rect.x1
                        && item.rect.y0 < cy + 512
                        && cy - 512 < item.rect.y1
                });
                assert!(
                    held,
                    "{pixels}: ({x}, {y}) is painted outside every line item"
                );
            }
        }
        assert_eq!(check(&admit(scene).unwrap()), [], "{pixels}");
    }
}

#[test]
fn the_examples_pass_at_every_usual_width() {
    for source in [BOXES, PIPELINE, SYMBOLS] {
        let (placed, _) = placed(source);
        for pixels in (400..2000).step_by(13) {
            let drawing = snapped_figure(placed.scene(), placed.drawing(), pixels).unwrap();
            let scene = snapped_scene(placed.scene(), placed.drawing(), &drawing, pixels).unwrap();
            assert_eq!(check(&admit(scene).unwrap()), [], "{pixels}");
        }
    }
}

/// The pieces of the one curve of a drawing.
fn curve(drawing: &Drawing) -> Vec<CurvePiece> {
    let mut found = drawing.ops.iter().filter_map(|op| match &op.kind {
        OpKind::Curve { pieces, .. } => Some(pieces.clone()),
        _ => None,
    });
    found.next().expect("a curve")
}

/// The ends of a curve go where its boxes went on the grid, and the rest of it goes with them: a
/// level line stays level and on one row of pixels, and a bent one has no kink near its ends.
#[test]
fn a_curve_is_not_bent_by_the_grid() {
    let source = include_str!("fixtures/curve-level-when-snapped.toml");
    let bent = source.replace("from_port = \"e\"", "from_port = \"e:1/6\"");
    assert_ne!(source, bent);
    let (level, _) = placed(source);
    let (bent, _) = placed(&bent);
    for pixels in 300..700 {
        let on_grid = snapped_figure(level.scene(), level.drawing(), pixels).unwrap();
        let row = curve(&on_grid)[0].p0.y;
        for piece in curve(&on_grid) {
            let CurveKind::Cubic { c1, c2 } = piece.kind else {
                panic!("{piece:?}");
            };
            let rows = [piece.p0.y, c1.y, c2.y, piece.p3.y];
            assert_eq!(rows, [row; 4], "{pixels}");
        }
        // The middle of one row of pixels, or the edge between the two of a wider line.
        assert_eq!(row.rem_euclid(512), 0, "{pixels}");

        let on_grid = snapped_figure(bent.scene(), bent.drawing(), pixels).unwrap();
        for pair in curve(&on_grid).windows(2) {
            let (CurveKind::Cubic { c2, .. }, CurveKind::Cubic { c1, .. }) =
                (pair[0].kind, pair[1].kind)
            else {
                panic!("{pair:?}");
            };
            let at = pair[1].p0;
            assert_eq!(pair[0].p3, at);
            let step = |a: Point, b: Point| (f64::from(b.x - a.x), f64::from(b.y - a.y));
            let ((ax, ay), (bx, by)) = (step(c2, at), step(at, c1));
            // The tangent of the turn between the two: less than a degree.
            let kink = (ax * by - ay * bx).abs() / (ax * bx + ay * by);
            assert!((0.0..0.017).contains(&kink), "{kink} at {pixels}");
        }
    }
}

fn codes(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.findings().diagnostics.as_slice();
    found
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .map(|d| d.code().to_string())
        .collect()
}

#[test]
fn a_size_past_the_limits_is_x001_and_draws_nothing() {
    let outcome = at(PIPELINE, 20_000);
    assert_eq!(codes(&outcome), ["X001"]);
    assert!(!outcome.report.ok() && outcome.artifact.is_none() && outcome.size.is_none());
    let twice = made(
        PIPELINE,
        "",
        Want::Png {
            width: Some(10_000),
            scale: Scale::TWO,
            upscale: true,
        },
    );
    assert_eq!(codes(&twice), ["X001"]);
}

#[test]
fn a_size_too_small_to_hold_the_figure_is_x002_and_names_one_that_does() {
    let outcome = at(PIPELINE, 60);
    assert!(codes(&outcome).iter().all(|c| c == "X002"));
    assert!(outcome.artifact.is_none());
    let message = &outcome.report.findings().diagnostics[0].message;
    let passes = message
        .split("It passes ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!(at(PIPELINE, passes).artifact.is_some(), "{message}");
}

/// Forks and joins, so lines run close beside each other.
const BUSY: &str = r#"
[figure]
alt = "Orders fork and join through a kitchen."
areas = """
till   prep   .      pass
.      oven   plate  wash
"""
[box.till]
label = "Till"
[box.prep]
label = "Prep"
note = "cold bench"
[box.pass]
label = "Pass"
[box.oven]
label = "Oven"
symbol = "service"
[box.plate]
label = "Plating"
[box.wash]
label = "Wash up"
[[edge]]
from = "till"
to = "prep"
[[edge]]
from = "till"
to = "oven"
[[edge]]
from = "prep"
to = "plate"
[[edge]]
from = "oven"
to = "plate"
[[edge]]
from = "plate"
to = "pass"
[[edge]]
from = "pass"
to = "wash"
[[edge]]
from = "prep"
to = "pass"
"#;

#[test]
fn a_gap_that_snapping_closes_is_x002() {
    let parallel = r#"
[figure]
alt = "Two parallel lines through a kitchen."
areas = "prep pass"
[box.prep]
label = "Preparation station"
min_height = 60
[box.pass]
label = "Serving counter"
min_height = 60
[[edge]]
from = "prep"
to = "pass"
from_port = "e:-6"
to_port = "w:-6"
[[edge]]
from = "prep"
to = "pass"
style = "dashed"
from_port = "e:+6"
to_port = "w:+6"
"#;
    assert!(made(BUSY, "", Want::Svg).report.ok());
    assert!(made(parallel, "", Want::Svg).report.ok());
    let outcome = at(parallel, 80);
    assert!(!outcome.report.sound());
    assert!(
        outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.severity() == tympan_engine::Severity::Error)
            .all(|d| d.code() == tympan_engine::Code::X002)
    );
    let messages: Vec<&str> = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        messages.iter().any(|m| m.contains("makes a G007 finding")),
        "{messages:?}"
    );
}

const TICKET: &str = include_str!("../../../gallery/tympan/03-museum-ticket.toml");

const GALLERY: [&str; 10] = [
    include_str!("../../../gallery/tympan/01-bakery-bread.toml"),
    include_str!("../../../gallery/tympan/02-library-return.toml"),
    TICKET,
    include_str!("../../../gallery/tympan/04-parcel-lockers.toml"),
    include_str!("../../../gallery/tympan/05-school-timetable.toml"),
    include_str!("../../../gallery/tympan/06-greenhouse.toml"),
    include_str!("../../../gallery/tympan/07-book-loan-states.toml"),
    include_str!("../../../gallery/tympan/08-bike-hub.toml"),
    include_str!("../../../gallery/tympan/09-seed-library.toml"),
    include_str!("../../../gallery/tympan/10-ferry-terminal.toml"),
];

#[test]
fn check_and_png_clamp_the_ticket_to_its_own_width_before_scaling() {
    for want in [Want::ReportOnly, Want::Plan] {
        let outcome = made(TICKET, "", want);
        assert!(outcome.report.ok());
        assert_eq!(outcome.report.content.judged[0].width_px, 485);
    }
    for (asked, scale, upscale, shown, clamped_from) in [
        (830, 1, false, 485, Some(830)),
        (830, 2, false, 485, Some(830)),
        (830, 2, true, 830, None),
        (485, 2, false, 485, None),
        (450, 2, false, 450, None),
        (u32::MAX, 2, false, 485, Some(u32::MAX)),
    ] {
        let width = Some(asked);
        let check = made(
            TICKET,
            "",
            Want::Check {
                width,
                scale: times(scale),
                upscale,
                plan: false,
            },
        );
        let png = made(
            TICKET,
            "",
            Want::Png {
                width,
                scale: times(scale),
                upscale,
            },
        );
        assert!(
            check
                .report
                .findings()
                .diagnostics
                .iter()
                .all(|d| d.code().is_reading_rule()),
            "{:?}",
            check.report.findings().diagnostics.as_slice()
        );
        assert!(
            png.report
                .findings()
                .diagnostics
                .iter()
                .all(|d| d.code().is_reading_rule()),
            "{:?}",
            png.report.findings().diagnostics.as_slice()
        );
        assert_eq!(
            check.report.content.judged.as_slice(),
            png.report.content.judged.as_slice()
        );
        let grid = &png.report.content.judged[0];
        assert_eq!(
            (grid.width_px, grid.scale, grid.ok),
            (shown, times(scale), true)
        );
        assert_eq!(png.clamped_from, clamped_from);
        let image = Image::decode(png.artifact.as_deref().unwrap());
        assert_eq!(image.width, (shown * scale) as usize);
    }
}

#[test]
fn gif_and_snapped_svg_and_files_without_paper_use_the_same_width() {
    let width = 830;
    for (upscale, shown, clamped_from) in [(false, 485, Some(830)), (true, 830, None)] {
        for want in [
            Want::Gif {
                width: Some(width),
                scale: Scale::ONE,
                upscale,
            },
            Want::SnappedSvg { width, upscale },
            Want::Bare(Bare::Png {
                width: Some(width),
                scale: Scale::ONE,
                upscale,
            }),
            Want::Bare(Bare::SnappedSvg { width, upscale }),
        ] {
            let outcome = made(TICKET, "", want);
            assert!(outcome.artifact.is_some(), "{want:?}");
            assert_eq!(outcome.size.unwrap().width.0, shown * 1024, "{want:?}");
            assert_eq!(outcome.clamped_from, clamped_from, "{want:?}");
        }
    }
}

#[test]
fn the_gallery_passes_at_the_usual_widths() {
    for (n, source) in GALLERY.iter().enumerate() {
        for width in [830, 1245, 1660] {
            let outcome = at(source, width);
            let found = outcome.report.findings().diagnostics.as_slice();
            assert!(outcome.artifact.is_some(), "{n} at {width}: {found:?}");
        }
    }
}

/// The width an X002 message names.
fn named_width(message: &str) -> u32 {
    let rest = message.split("It passes ").nth(1);
    let number = rest.and_then(|rest| rest.split(' ').next());
    number
        .unwrap_or_else(|| panic!("no width in: {message}"))
        .parse()
        .unwrap()
}

#[test]
fn every_x002_names_a_width_that_works() {
    let sources = GALLERY.iter().chain([&BOXES, &PIPELINE, &SYMBOLS]);
    for (n, source) in sources.enumerate() {
        let mut refused = 0;
        for width in [1, 40, 96, 222] {
            let outcome = at(source, width);
            if outcome.artifact.is_some() {
                continue;
            }
            refused += 1;
            // Warnings of taste come with the refusal and name no width.
            let found = outcome.report.findings().diagnostics.iter();
            let x002: Vec<_> = found.filter(|d| d.code().to_string() == "X002").collect();
            assert!(!x002.is_empty(), "{n} at {width}");
            for diagnostic in x002 {
                let passes = named_width(&diagnostic.message);
                assert!(
                    at(source, passes).artifact.is_some(),
                    "{n} at {width}: {}",
                    diagnostic.message
                );
            }
        }
        assert!(refused > 0, "{n}");
    }
}

#[test]
fn at_a_scale_the_width_named_is_one_that_can_be_asked_for() {
    let twice = |width| {
        made(
            PIPELINE,
            "",
            Want::Png {
                width: Some(width),
                scale: times(3),
                upscale: true,
            },
        )
    };
    let outcome = twice(20);
    let message = &outcome.report.findings().diagnostics[0].message;
    let pixels = named_width(message);
    assert_eq!(pixels % 3, 0, "{message}");
    assert!(message.contains(&format!("(--width {} --scale 3)", pixels / 3)));
    assert!(twice(pixels / 3).artifact.is_some(), "{message}");
}

/// Two edges into one port side share their last stretch; a box points back at itself.
const TRUNK: &str = r#"
[figure]
alt = "Two counters send to one kitchen along one line, and a till retries."
areas = """
bar    .  kitchen
till   .  .
"""
[box.bar]
label = "Bar"
[box.till]
label = "Till"
[box.kitchen]
label = "Kitchen"
[[edge]]
from = "bar"
to = "kitchen"
trunk = "orders"
to_port = "w"
[[edge]]
from = "till"
to = "kitchen"
trunk = "orders"
to_port = "w"
[[edge]]
from = "till"
to = "till"
label = "retry"
"#;

#[test]
fn a_shared_line_is_one_set_of_pixels_at_every_width() {
    let (placed, _) = placed(TRUNK);
    let mut passed = 0;
    for pixels in 300..1700 {
        let drawing = snapped_figure(placed.scene(), placed.drawing(), pixels).unwrap();
        let ends: Vec<(i32, i32, i32)> = drawing
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Route { points, width, .. } => points.last().map(|p| (p.x, p.y, *width)),
                _ => None,
            })
            .collect();
        assert_eq!(ends[0], ends[1], "{pixels}");
        let scene = snapped_scene(placed.scene(), placed.drawing(), &drawing, pixels).unwrap();
        passed += i32::from(check(&admit(scene).unwrap()).is_empty());
    }
    assert_eq!(passed, 1400);
}

#[test]
fn a_scale_of_one_and_a_half_is_fitted_to_its_own_pixels() {
    let at = |width, scale| {
        made(
            PIPELINE,
            "",
            Want::Png {
                width,
                scale,
                upscale: false,
            },
        )
    };
    let half_more = Scale::parse("1.5").expect("a scale");
    let png = at(None, half_more);
    assert!(png.report.ok());
    let natural = png.report.content.judged[0].width_px;
    let image = Image::decode(png.artifact.as_deref().expect("a PNG"));
    assert_eq!(u64::try_from(image.width), Ok(half_more.pixels(natural)));
    // Shown at the figure's own width: half as dense again as at 1.
    assert_eq!(density(&png), 5669);
    let report = serde_json::to_string(&png.report).expect("a report");
    assert!(report.contains("\"scale\":1.5"), "{report}");
    // A width that is not reached by upscaling stays the canvas's own.
    assert_eq!(
        at(Some(u32::MAX), half_more).report.content.judged[0].width_px,
        natural
    );
}
