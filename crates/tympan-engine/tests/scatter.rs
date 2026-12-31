//! Scatter charts from source to report and drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_chart::stroke;
use tympan_engine::{Before, Options, Want, run, run_against, run_with};
use tympan_kernel::Rect;
use tympan_model::chart::DataFiles;
use tympan_model::diag::Code;
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::Rgb8;
use tympan_model::placed::Placed;
use tympan_model::scale::Scale;

const EXAMPLE: &str = include_str!("../../../examples/scatter.toml");
const ISLANDS: &str = include_str!("../../../gallery/showcase/islands.toml");
const ISLANDS_DATA: &str = include_str!("../../../gallery/showcase/islands.csv");
const UNIT: i32 = 1024;

/// A scatter chart of `v` over `t` with `keys` on the chart.
fn figure(keys: &str, t: &str, v: &str) -> String {
    format!(
        "[figure]\ntitle = \"Shells\"\nalt = \"Shells.\"\n\n[chart.c]\nkind = \"scatter\"\n{keys}\n\
         [chart.c.data]\nt = [{t}]\nv = [{v}]\n"
    )
}

const ONE: &str = "x = \"t\"\nseries = [{ column = \"v\" }]";

struct Beside(&'static str);

impl DataFiles for Beside {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        Some(self.0.as_bytes().to_vec())
    }
}

fn report(source: &str, theme: &str) -> (bool, String) {
    let options = Options {
        theme,
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("scatter.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    assert_eq!(outcome.artifact.is_some(), outcome.report.ok());
    (outcome.report.ok(), json)
}

fn refused(source: &str, code: Code, said: &str) {
    let (ok, json) = report(source, "");
    assert!(!ok && json.contains(&format!("\"{code}\"")), "{json}");
    assert!(json.contains(said), "{json}");
}

fn placed(source: &str, theme: &str) -> Placed {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin(theme).expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = figure.charts().standalone().expect("a chart");
    tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed")
}

/// The points of the data as drawn, with their colours: not the paper round them, nor the keys.
fn points(placed: &Placed) -> Vec<(Point, i32, Rgb8)> {
    let paper = placed.drawing().background;
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Dot {
            centre,
            radius,
            color,
            group,
        } if *group > 0 && *color != paper => Some((*centre, *radius, *color)),
        _ => None,
    })
    .collect()
}

fn rect(placed: &Placed, part: ChartPart) -> Rect {
    let count = placed.scene().items.len();
    let n = (0..count)
        .find(|&n| matches!(placed.items().get(n), Some(ItemRef::Chart(_, p)) if *p == part))
        .expect("the label");
    placed.scene().items[n].rect
}

/// Columns of points `step` apart that fill `[0, 100)` by `[0, 60)`.
fn lattice(step: usize) -> (String, String) {
    let at = (0..100).step_by(step);
    let all: Vec<(usize, usize)> = at
        .flat_map(|x| (0..60).step_by(step).map(move |y| (x, y)))
        .collect();
    let list = |of: fn(&(usize, usize)) -> usize| {
        let all: Vec<String> = all.iter().map(|p| of(p).to_string()).collect();
        all.join(", ")
    };
    (list(|p| p.0), list(|p| p.1))
}

/// `TYMPAN_BLESS=1 cargo test -p tympan-engine --test scatter` rewrites them.
fn golden(name: &str, theme: &str, want: Want) {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    let bytes = run("scatter.toml", EXAMPLE.as_bytes(), None, &options)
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
    golden("scatter-light.svg", "light", Want::Svg);
    golden("scatter-dark.svg", "dark", Want::Svg);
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
    golden("scatter-light.png", "light", png);
    golden("scatter-dark.png", "dark", png);
}

#[test]
fn a_chart_from_a_file_is_drawn_and_reported_and_the_same_each_time() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let draw = || {
        let data = Beside(ISLANDS_DATA);
        run_with("islands.toml", ISLANDS.as_bytes(), None, &data, &options)
    };
    let (a, b) = (draw(), draw());
    let json = String::from_utf8(tympan_engine::report::encode(&a.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    assert!(a.report.ok(), "{json}");
    assert!(json.contains("\"kind\": \"scatter\""), "{json}");
    assert!(json.contains("\"drawn\": 48"), "{json}");
    assert!(a.artifact.is_some() && a.artifact == b.artifact);
}

#[test]
fn every_value_is_a_point_in_any_order_and_nothing_joins_them() {
    let source = figure(ONE, "9, 1, 5, 5, 3, 7", "2, 8, 4, nan, 6, 3");
    let placed = placed(&source, "light");
    let points = points(&placed);
    assert_eq!(points.len(), 5, "a missing value is no point");
    // A higher x is further right, whatever the row.
    assert!(points[0].0.x > points[1].0.x);
    let lines = placed.drawing().ops.iter();
    assert!(
        !lines
            .into_iter()
            .any(|op| matches!(op.kind, OpKind::Line { .. }))
    );
    // Neither axis has to hold zero, and both end at round numbers past the data.
    let (ok, json) = report(&figure(ONE, "41, 47, 44", "203, 209, 207"), "");
    assert!(ok, "{json}");
}

#[test]
fn a_log_x_axis_is_in_proportion_and_refuses_zero_and_below() {
    let keys = "x = { column = \"t\", scale = \"log\" }\nseries = [{ column = \"v\" }]";
    let points = points(&placed(
        &figure(keys, "1000, 1, 100, 10", "1, 2, 3, 4"),
        "light",
    ));
    let mut x: Vec<i32> = points.iter().map(|p| p.0.x).collect();
    x.sort_unstable();
    let steps: Vec<i32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(steps.iter().all(|s| (s - steps[0]).abs() <= 2), "{steps:?}");
    refused(
        &figure(keys, "10, 0, 5", "1, 2, 3"),
        Code::G014,
        "t in row 2 is 0, and a log scale has no place",
    );
    refused(&figure(keys, "10, 3, -5", "1, 2, 3"), Code::G014, "is -5");
    refused(
        &figure(keys, "\"2026-01-01\", \"2026-01-02\"", "1, 2"),
        Code::S013,
        "x.scale is for an x of numbers",
    );
}

#[test]
fn times_come_in_any_order_too() {
    let t = "\"2026-03-04\", \"2026-01-02\", \"2026-02-11\"";
    let points = points(&placed(&figure(ONE, t, "1, 2, 3"), "light"));
    let x: Vec<i32> = points.iter().map(|p| p.0.x).collect();
    assert!(x[1] < x[2] && x[2] < x[0], "{x:?}");
}

/// Three rows with names, two of which are alike, and one mark.
fn named(mark: &str) -> String {
    let keys = format!("{ONE}\nnames = \"who\"\nmarks = [{mark}]");
    let base = figure(&keys, "1, 2, 2, 4", "5, 6, 7, 9");
    format!("{base}who = [\"Ada\", \"Bo\", \"Bo\", \"\"]\n")
}

#[test]
fn a_mark_finds_its_point_by_name() {
    let (ok, json) = report(&named("{ name = \"Ada\", label = \"{name}, {y}\" }"), "");
    assert!(ok, "{json}");
    let drawn = |label: &str| {
        let source = named(&format!("{{ name = \"Ada\", label = \"{label}\" }}"));
        placed(&source, "light").drawing().clone()
    };
    assert_eq!(drawn("{name}, {y}"), drawn("Ada, 5"));
    let no_row = named("{ name = \"Ado\", label = \"{name}\" }");
    refused(
        &no_row,
        Code::S021,
        "has no row of that name; did you mean `Ada`?",
    );
    let twice = named("{ name = \"Bo\", label = \"{name}\" }");
    refused(&twice, Code::S021, "rows 2 and 3 of");
    let twice = named("{ x = 2, label = \"{name}\" }");
    refused(&twice, Code::S021, "find the point by its `name`");
    let nameless = named("{ x = 4, label = \"{name}\" }");
    refused(&nameless, Code::S021, "row 4 of");
    let both = named("{ x = 4, name = \"Ada\", label = \"a\" }");
    refused(&both, Code::S013, "not both");
    // Without a column of names there is nothing for either to mean.
    for mark in [
        "{ name = \"Ada\", label = \"a\" }",
        "{ x = 1, label = \"{name}\" }",
    ] {
        let source = named(mark).replace("names = \"who\"\n", "");
        refused(&source, Code::S013, "Give it `names`");
    }
    // A line has neither.
    let line = named("{ x = 1, label = \"a\" }").replace("\"scatter\"", "\"line\"");
    refused(&line, Code::S003, "Unknown key `names`");
}

/// No label comes within a unit of a point, whichever way the theme is.
fn clear_of_points(source: &str) {
    for theme in ["light", "dark"] {
        let placed = placed(source, theme);
        let labels = placed.scene().items.iter().skip(1);
        for item in labels.filter(|i| i.role == tympan_kernel::Role::Label) {
            for (at, radius, _) in points(&placed) {
                let dot = tympan_kernel::Stroke {
                    a: at,
                    b: at,
                    half: radius,
                    parent: None,
                    group: 0,
                };
                assert!(!stroke::meets(dot, item.rect), "a label on a point");
            }
        }
    }
}

#[test]
fn a_mark_in_the_middle_of_a_crowd_is_named_outside_it() {
    // A dense block in the middle of a wide plot.
    let (t, v) = lattice(4);
    let keys =
        format!("{ONE}\nmarks = [{{ name = \"r200\", label = \"The one\" }}]\nnames = \"n\"");
    let count = t.split(',').count();
    let names: Vec<String> = (0..count + 2).map(|n| format!("\"r{n}\"")).collect();
    let source = format!(
        "{}n = [{}]\n",
        figure(&keys, &format!("{t}, -100, 200"), &format!("{v}, 0, 100")),
        names.join(", ")
    );
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
    clear_of_points(&source);
    let placed = placed(&source, "light");
    let label = rect(&placed, ChartPart::Mark(0));
    let own = points(&placed).last().expect("the mark is drawn last").0;
    let away = |v: i32, low: i32, high: i32| (low - v).max(v - high).max(0);
    let far = away(own.x, label.x0, label.x1).max(away(own.y, label.y0, label.y1));
    assert!(far > 20 * UNIT, "the name left the crowd");
    let leader = placed.drawing().ops.iter();
    assert!(
        leader
            .into_iter()
            .any(|op| matches!(op.kind, OpKind::Line { .. }))
    );
}

#[test]
fn a_label_with_no_place_clear_of_the_points_is_refused() {
    let (t, v) = lattice(2);
    let keys = format!(
        "{ONE}\nsize = [420, 300]\ny = {{ from = 0, to = 60 }}\nnames = \"n\"\n\
         marks = [{{ name = \"r700\", label = \"A name of some length\" }}]"
    );
    let count = t.split(',').count();
    let names: Vec<String> = (0..count).map(|n| format!("\"r{n}\"")).collect();
    let source = format!("{}n = [{}]\n", figure(&keys, &t, &v), names.join(", "));
    refused(&source, Code::G013, "larger `size`");
}

#[test]
fn points_that_others_hide_are_counted() {
    // Two at one place, two a hair apart, and two that only touch.
    let source = figure(ONE, "10, 10, 50, 50.01, 90, 91", "10, 10, 50, 50, 90, 90");
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
    assert!(json.contains("\"W009\""), "{json}");
    assert!(json.contains("2 of 6 points lie under others"), "{json}");
    let (_, json) = report(&figure(ONE, "10, 50, 90", "10, 50, 90"), "");
    assert!(!json.contains("\"code\": \"W009\""), "{json}");
}

#[test]
fn a_point_marked_twice_hides_nothing() {
    let mark = "{ x = 10, label = \"a\" }, { x = 10, label = \"b\" }";
    let source = figure(&format!("{ONE}\nmarks = [{mark}]"), "10, 50", "10, 50");
    let (ok, json) = report(&source, "");
    assert!(ok && !json.contains("\"code\": \"W009\""), "{json}");
}

#[test]
fn more_points_than_can_be_seen_are_refused() {
    let list = |of: fn(usize) -> usize| {
        let all: Vec<String> = (0..20_001).map(|n| of(n).to_string()).collect();
        all.join(",")
    };
    let source = figure(ONE, &list(|n| n % 997), &list(|n| n % 991));
    refused(&source, Code::S016, "20001 points; at most 20000");
}

/// Two series with the rows of one after those of the other: each covers the other as often.
#[test]
fn no_series_buries_another() {
    let nan = |n: usize| vec!["nan"; n].join(", ");
    let run = |from: usize| {
        let all: Vec<String> = (from..from + 40).map(|n| (n % 5).to_string()).collect();
        all.join(", ")
    };
    let keys = "x = \"t\"\nseries = [{ column = \"v\" }, { column = \"w\" }]";
    let t = format!("{}, {}", run(0), run(0));
    let base = figure(keys, &t, &format!("{}, {}", run(0), nan(40)));
    let source = format!("{base}w = [{}, {}]\n", nan(40), run(0));
    let colors: Vec<Rgb8> = points(&placed(&source, "light"))
        .iter()
        .map(|p| p.2)
        .collect();
    assert_eq!(colors.len(), 80);
    assert!(colors.windows(2).all(|w| w[0] != w[1]), "they take turns");
}

/// Two series from rows of a series' number, an x and a y, with `keys` beside them.
fn two(rows: &[(usize, i32, i32)], keys: &str) -> String {
    let column = |of: &dyn Fn(&(usize, i32, i32)) -> String| {
        let all: Vec<String> = rows.iter().map(of).collect();
        all.join(", ")
    };
    let of_series = |n: usize| {
        column(&move |r| {
            if r.0 == n {
                r.2.to_string()
            } else {
                "nan".to_owned()
            }
        })
    };
    let keys = format!("x = \"t\"\nseries = [{{ column = \"v\" }}, {{ column = \"w\" }}]\n{keys}");
    let base = figure(&keys, &column(&|r| r.1.to_string()), &of_series(0));
    format!("{base}w = [{}]\n", of_series(1))
}

/// Rows of two series that overlap, one after another by turns: 60 of the first, 30 of the second.
fn overlapping() -> Vec<(usize, i32, i32)> {
    let row = |n: i32| (usize::from(n % 3 == 2), n * 37 % 41, n * 23 % 29);
    (0..90).map(row).collect()
}

#[test]
fn the_order_of_rows_across_series_changes_no_byte() {
    let mixed = overlapping();
    let mut sorted = mixed.clone();
    sorted.sort_by_key(|r| r.0);
    let mut turned = mixed.clone();
    turned.sort_by_key(|r| std::cmp::Reverse(r.0));
    assert!(mixed != sorted && mixed != turned);
    for theme in ["light", "dark"] {
        let draw = |rows: &[(usize, i32, i32)]| {
            let options = Options {
                theme,
                // The ids in an SVG are of the source's own digest; a PNG has none.
                want: Want::Png {
                    width: None,
                    scale: Scale::TWO,
                    upscale: false,
                },
                geometry: false,
            };
            let outcome = run("c.toml", two(rows, "").as_bytes(), None, &options);
            assert!(outcome.report.ok(), "{:?}", outcome.report);
            outcome.artifact.expect("a drawing")
        };
        let first = draw(&mixed);
        assert!(first == draw(&sorted), "{theme}: sorted by series");
        assert!(first == draw(&turned), "{theme}: the last series first");
    }
}

#[test]
fn a_marked_point_is_painted_over_all_others() {
    // The first row of the first series, in the middle of both, would be painted first.
    let mut rows = vec![(0, 200, 200)];
    for n in 0..40 {
        rows.push((
            usize::try_from(n % 2).expect("0 or 1"),
            190 + n % 7 * 3,
            191 + n % 5 * 4,
        ));
    }
    rows.extend([(0, 0, 0), (1, 400, 400)]);
    let mark = "marks = [{ x = 200, series = \"v\", label = \"Mine\" }]";
    let plain = points(&placed(&two(&rows, ""), "light"));
    let marked = points(&placed(&two(&rows, mark), "light"));
    let (last, others) = marked.split_last().expect("points");
    assert_eq!((plain.len(), marked.len()), (rows.len(), rows.len()));
    assert_eq!(last.0, plain[0].0, "the marked point is the last painted");
    assert!(others.iter().all(|p| p.0 != last.0 && p.1 < last.1));
}

#[test]
fn a_point_hidden_by_another_series_is_counted() {
    let apart = [(0, 10, 10), (1, 50, 50), (0, 90, 90)];
    let (ok, json) = report(&two(&apart, ""), "");
    assert!(ok && !json.contains("\"code\": \"W009\""), "{json}");
    // Each series alone hides nothing; the two share two places.
    let shared = [
        (0, 10, 10),
        (1, 10, 10),
        (0, 50, 50),
        (1, 50, 50),
        (1, 90, 90),
    ];
    let (ok, json) = report(&two(&shared, ""), "");
    assert!(ok, "{json}");
    assert!(json.contains("2 of 5 points lie under others"), "{json}");
}

/// A cloud of `count` points, the same first ones whatever the count.
fn cloud(count: u64) -> String {
    let mut seed = 7_u64;
    let mut next = || {
        // The middle of three draws lies near the middle.
        let mut three = [0; 3];
        for v in &mut three {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            *v = (seed >> 40) % 1000;
        }
        three.sort_unstable();
        three[1]
    };
    let all: Vec<(u64, u64)> = (0..count).map(|_| (next(), next())).collect();
    let list = |of: fn(&(u64, u64)) -> u64| {
        let all: Vec<String> = all.iter().map(|p| of(p).to_string()).collect();
        all.join(", ")
    };
    figure(ONE, &list(|p| p.0), &list(|p| p.1))
}

#[test]
fn a_few_points_more_never_make_another_chart() {
    let look = |count: u64| {
        let placed = placed(&cloud(count), "light");
        let paper = placed.drawing().background;
        let radius = points(&placed)[0].1;
        let rings = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
            OpKind::Dot {
                radius: r, color, ..
            } if *color == paper => Some(r - radius),
            _ => None,
        });
        (radius, rings.max().unwrap_or(0))
    };
    let (few, many) = (look(80), look(3000));
    assert_eq!(few, (4608, 1024));
    assert_eq!(many.0, 2560);
    let many = look(20_000);
    assert!(
        many.1 < 512 && many.1 < few.1,
        "a crowd has less paper between: {many:?}"
    );
    let mut before = look(400);
    for count in (420..=800).step_by(20) {
        let now = look(count);
        let far = (now.0 - before.0).abs().max((now.1 - before.1).abs());
        assert!(far <= 128, "{count}: {before:?} to {now:?}");
        before = now;
    }
}

#[test]
fn a_crowd_is_deeper_where_more_lie_and_a_lone_point_keeps_its_hue() {
    let kit = tympan_kit::builtin("light").expect("a kit");
    let blue = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "blue");
    let blue = blue.expect("blue").1.line;
    let drawn = points(&placed(&cloud(3000), "light"));
    let left = drawn.iter().min_by_key(|p| p.0.x).expect("a point");
    assert_eq!(left.2, blue);
    let tones: std::collections::BTreeSet<[u8; 3]> =
        drawn.iter().map(|p| [p.2.r, p.2.g, p.2.b]).collect();
    assert_eq!(tones.len(), 3);
}

/// Each tone of a crowd is told from the next, in every hue a series takes and both themes.
#[test]
fn the_tones_of_a_crowd_are_apart_in_every_hue_and_theme() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        for (name, role) in &kit.palette.colors {
            for pair in tympan_chart::tones(*role, kit.palette.ink).windows(2) {
                let apart = tympan_chart::distance_to_the_eye(pair[0], pair[1]);
                assert!(apart >= 70, "{theme} {name}: {apart}");
            }
        }
    }
}

/// The paper round a point near the foot of the plot would cut the line of the axis.
#[test]
fn the_axis_line_stays_whole() {
    let keys = format!("{ONE}\ny = {{ from = 0 }}");
    let source = figure(&keys, "1, 2, 3, 4", "0, 1, 50, 100");
    let placed = placed(&source, "light");
    let paper = placed.drawing().background;
    let axis = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
        OpKind::Rule { from, to, .. } if from.y == to.y => Some(from.y),
        _ => None,
    });
    let axis = axis.max().expect("an axis");
    let mut rings = 0;
    for op in &placed.drawing().ops {
        if let OpKind::Dot {
            centre,
            radius,
            color,
            ..
        } = &op.kind
            && *color == paper
        {
            rings += 1;
            assert!(centre.y + radius < axis, "paper over the axis");
        }
    }
    assert_eq!(rings, 2, "the points clear of the axis keep theirs");
}

#[test]
fn a_diff_tells_rows_with_one_x_apart() {
    let before = figure(ONE, "3, 1, 3", "5, 6, 7");
    let after = figure(ONE, "3, 1, 3", "5, 6, 9");
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let old = Before {
        name: "old.toml",
        source: Ok(before.as_bytes()),
    };
    let report = run_against("c.toml", after.as_bytes(), old, None, &options).report;
    let json = String::from_utf8(tympan_engine::report::encode(&report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    assert!(json.contains("\"changed\": 1"), "{json}");
    assert!(json.contains("\"before\": \"7\""), "{json}");
    assert!(json.contains("\"after\": \"9\""), "{json}");
}
