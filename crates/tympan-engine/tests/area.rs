//! Area charts from source to report and drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_chart::stroke;
use tympan_engine::{Options, Want, run};
use tympan_kernel::Rect;
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;
use tympan_model::placed::Placed;
use tympan_model::scale::Scale;

const EXAMPLE: &str = include_str!("../../../examples/area.toml");

/// An area chart of `v` over `t`, with `keys` on the chart.
fn figure(keys: &str, values: &str) -> String {
    let count = values.split(',').count();
    let t: Vec<String> = (1..=count).map(|n| n.to_string()).collect();
    format!(
        "[figure]\ntitle = \"Snow\"\nalt = \"Snow.\"\n\n[chart.c]\nkind = \"area\"\nx = \"t\"\n\
         {keys}\n[chart.c.data]\nt = [{}]\nv = [{values}]\n",
        t.join(", ")
    )
}

const ONE: &str = "series = [{ column = \"v\" }]";

fn report(source: &str, want: Want) -> (bool, String) {
    let options = Options {
        theme: "",
        want,
        geometry: false,
    };
    let outcome = run("area.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    assert_eq!(outcome.artifact.is_some(), outcome.report.ok());
    (outcome.report.ok(), json)
}

fn placed(source: &str, theme: &str) -> Placed {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin(theme).expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = figure.charts().standalone().expect("a chart");
    tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed")
}

/// The areas of a drawing, each with its two edges.
fn areas(placed: &Placed) -> Vec<(Vec<Point>, Vec<Point>)> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Area { upper, lower, .. } => Some((upper.clone(), lower.clone())),
        _ => None,
    })
    .collect()
}

/// The runs of the data line.
fn lines(placed: &Placed) -> Vec<Vec<Point>> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Line { points, width, .. } if *width > 1024 => Some(points.clone()),
        _ => None,
    })
    .collect()
}

/// `TYMPAN_BLESS=1 cargo test -p tympan-engine --test area` rewrites them.
fn golden(name: &str, theme: &str, want: Want) {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    let bytes = run("area.toml", EXAMPLE.as_bytes(), None, &options)
        .artifact
        .expect("the example passes");
    let path = format!("{}/tests/chart_golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("TYMPAN_BLESS").is_some() {
        std::fs::write(&path, &bytes).expect("written");
    }
    let kept = std::fs::read(&path).expect("a golden");
    assert!(kept == bytes, "{name} changed");
}

#[test]
fn golden_svg_in_both_themes() {
    golden("area-light.svg", "light", Want::Svg);
    golden("area-dark.svg", "dark", Want::Svg);
}

#[test]
#[cfg_attr(
    not(all(target_os = "linux", target_arch = "x86_64")),
    ignore = "PNG bytes are promised on Linux x86_64 only"
)]
fn golden_png_in_both_themes() {
    let png = Want::Png {
        width: None,
        scale: Scale::ONE,
        upscale: true,
    };
    golden("area-light.png", "light", png);
    golden("area-dark.png", "dark", png);
}

#[test]
fn an_area_is_filled_from_its_line_to_zero_with_a_gap_where_a_value_is_missing() {
    // An isolated value has no width to fill; it keeps its dot.
    let placed = placed(&figure(ONE, "4, 6, 5, nan, 7, nan, 8, 9"), "light");
    let (areas, lines) = (areas(&placed), lines(&placed));
    assert_eq!(areas.len(), 2);
    let axis = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
        OpKind::Rule { from, to, .. } if from.y == to.y => Some(from.y),
        _ => None,
    });
    let zero = axis.max().expect("an axis");
    for ((upper, lower), line) in areas.iter().zip(&lines) {
        assert_eq!(upper, line, "the fill ends where the line is");
        let (first, last) = (line[0], line[line.len() - 1]);
        let foot = |x| Point { x, y: zero };
        assert_eq!(lower, &[foot(first.x), foot(last.x)]);
    }
}

#[test]
fn an_area_that_would_leave_zero_out_is_refused_with_a_fix_that_was_tried() {
    let (ok, json) = report(
        &figure(&format!("y = {{ from = 3 }}\n{ONE}"), "4, 6, 5"),
        Want::Svg,
    );
    assert!(!ok && json.contains("\"code\": \"G015\""), "{json}");
    assert!(json.contains("Set chart.c.y.from to 0"), "{json}");
    let (ok, json) = report(
        &figure(&format!("y = {{ scale = \"log\" }}\n{ONE}"), "4, 6, 5"),
        Want::Svg,
    );
    assert!(!ok && json.contains("\"code\": \"G015\""), "{json}");
    // Values under zero hang from it; a wholly negative chart still shows it.
    for values in ["4, -6, 5", "-4, -6, -5", "0, 0, 0"] {
        let (ok, json) = report(&figure(ONE, values), Want::Svg);
        assert!(ok, "{values}: {json}");
    }
}

#[test]
fn an_area_past_a_stated_end_is_refused_and_never_cut() {
    let source = figure(&format!("y = {{ to = 5 }}\n{ONE}"), "4, 6, 5");
    let (ok, json) = report(&source, Want::Svg);
    assert!(!ok && json.contains("\"code\": \"G014\""), "{json}");
    assert!(json.contains("Widen chart.c.y.to to 6"), "{json}");
}

#[test]
fn what_would_be_hidden_by_a_fill_is_refused() {
    let two = figure("series = [{ column = \"v\" }, { column = \"t\" }]", "4, 6");
    let band = figure(&format!("{ONE}\nbands = [{{ y = [1, 2] }}]"), "4, 6");
    let span = figure(&format!("{ONE}\nbands = [{{ x = [1, 2] }}]"), "4, 6");
    for (source, said) in [
        (two, "areas of several series hide one another"),
        (band, "would hide a band"),
        (span, "would hide a band"),
    ] {
        let (ok, json) = report(&source, Want::Svg);
        assert!(!ok && json.contains("\"code\": \"S013\""), "{json}");
        assert!(json.contains(said), "{json}");
    }
}

/// The upright side of a fill at a gap has no line on it: only the outline handed to the kernel
/// tells of it.
#[test]
fn the_kernel_finds_a_label_on_the_bare_side_of_a_fill() {
    let source = figure(ONE, "8, 8, 8, nan, 8, 8, 8");
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let placed = placed(&source, "light");
    let (upper, lower) = areas(&placed)[0].clone();
    let side = lower[1];
    let middle = i32::midpoint(upper[2].y, side.y) + 7 * 1024;
    let mut scene = placed.scene().clone();
    let label = scene.items.get_mut(1).expect("a label");
    label.rect = Rect {
        x0: side.x - 9000,
        x1: side.x + 9000,
        y0: middle - 2000,
        y1: middle + 2000,
    };
    label.slot = label.rect;
    let found = tympan_engine::judge(&figure, &scene, placed.items());
    let said = "is less than 1 unit from c.series[0]";
    assert!(found.iter().any(|d| d.message.contains(said)), "{found:?}");
}

#[test]
fn text_on_a_fill_reads_in_every_hue_and_theme() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        for name in kit.palette.colors.keys() {
            let keys = format!(
                "series = [{{ column = \"v\", color = \"{0}\", end_label = false }}]\nlines = \
                 [{{ y = 2, label = \"Low\", color = \"{0}\" }}]\nmarks = [{{ x = 3, label = \
                 \"Here\", note = \"quiet\", label_offset = [0, 70] }}]",
                name.as_str()
            );
            let options = Options {
                theme,
                want: Want::ReportOnly,
                geometry: false,
            };
            let source = figure(&keys, "9, 9, 9, 9, 9");
            let outcome = run("a.toml", source.as_bytes(), None, &options);
            let found = outcome.report.findings().diagnostics.as_slice();
            assert!(
                !found.iter().any(|d| d.code() == tympan_engine::Code::W002),
                "{theme} {name:?}: {found:?}"
            );
        }
    }
}

/// Points of a picture, in its pixels.
type Edge = Vec<(f64, f64)>;

/// The height of an edge at `x`, or `None` beside it.
fn height(edge: &[(f64, f64)], x: f64) -> Option<f64> {
    edge.windows(2).find_map(|pair| {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        (ax <= x && x <= bx).then(|| ay + (by - ay) * (x - ax) / (bx - ax))
    })
}

/// Whether a point is between the two edges of an area: nothing of the checker's own test.
fn between((upper, lower): &(Edge, Edge), (x, y): (f64, f64)) -> bool {
    let (Some(a), Some(b)) = (height(upper, x), height(lower, x)) else {
        return false;
    };
    a.min(b) < y && y < a.max(b)
}

/// The pixel audit: every pixel that no line or label is near has the fill's colour inside the
/// area the data gives, and the paper's outside it.
#[test]
fn every_pixel_away_from_the_lines_is_fill_inside_and_paper_outside() {
    let below = figure(ONE, "4, -6, 5, nan, 3, 3");
    for (source, width) in [(EXAMPLE, 830), (EXAMPLE, 613), (&below, 1001)] {
        let placed = placed(source, "light");
        let drawing = placed.drawing();
        let scale = f64::from(width) / f64::from(drawing.width);
        let at = |v: i32| f64::from(v) * scale;
        let mut fill = None;
        let mut outlines = Vec::new();
        for op in &drawing.ops {
            if let OpKind::Area {
                upper,
                lower,
                fill: own,
                ..
            } = &op.kind
            {
                fill = Some([own.r, own.g, own.b]);
                let edge = |points: &[Point]| points.iter().map(|p| (at(p.x), at(p.y))).collect();
                outlines.push((edge(upper), edge(lower)));
            }
        }
        let fill = fill.expect("an area");
        let options = Options {
            theme: "light",
            want: Want::Png {
                width: Some(width),
                scale: Scale::ONE,
                upscale: true,
            },
            geometry: false,
        };
        let outcome = run("a.toml", source.as_bytes(), None, &options);
        let bytes = outcome.artifact.expect("a PNG");
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        let strokes = stroke::strokes(drawing);
        let (mut inside, mut outside) = (0_u32, 0_u32);
        for (n, pixel) in data.chunks(3).enumerate() {
            let (px, py) = (n as u32 % info.width, n as u32 / info.width);
            // Three pixels round this one, in the drawing's units.
            let near = |v: u32, by: f64| ((f64::from(v) + by) / scale) as i32;
            let round = Rect {
                x0: near(px, -2.0),
                y0: near(py, -2.0),
                x1: near(px, 3.0),
                y1: near(py, 3.0),
            };
            let labelled = placed.scene().items.iter().skip(1).any(|item| {
                let r = item.rect;
                r.x0 < round.x1 && round.x0 < r.x1 && r.y0 < round.y1 && round.y0 < r.y1
            });
            if labelled || strokes.iter().any(|&s| stroke::meets(s, round)) {
                continue;
            }
            let centre = (f64::from(px) + 0.5, f64::from(py) + 0.5);
            if outlines.iter().any(|o| between(o, centre)) {
                assert_eq!(pixel, fill, "inside at {px}, {py} of {width}");
                inside += 1;
            } else {
                assert_eq!(pixel, [255, 255, 255], "outside at {px}, {py} of {width}");
                outside += 1;
            }
        }
        assert!(inside > 20_000 && outside > 50_000, "{inside} {outside}");
    }
}
