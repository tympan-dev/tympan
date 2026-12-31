//! Bar charts from source to report and drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Want, run};
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::Rgb8;

fn figure(body: &str, data: &str) -> String {
    format!(
        "[figure]\ntitle = \"Repairs\"\nalt = \"Repairs.\"\n\n[chart.c]\nkind = \"bar\"\nx = \
         \"k\"\n{body}\n[chart.c.data]\n{data}\n"
    )
}

fn report(source: &str) -> (bool, String) {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("bars.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    (outcome.report.ok(), json)
}

/// The filled shapes of the chart, in drawing order, each with its colour.
fn fills(source: &str) -> Vec<(Rect, Rgb8)> {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let chart = figure.charts().standalone().expect("a chart");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Polygon { points, fill } => {
                let [Point { x: x0, y: y0 }, _, Point { x: x1, y: y1 }, _] = points[..] else {
                    return None;
                };
                Some((Rect { x0, y0, x1, y1 }, *fill))
            }
            _ => None,
        })
        .collect()
}

const THREE: &str = "series = [{ column = \"a\" }, { column = \"b\" }, { column = \"c\" }]\n";

#[test]
fn a_pile_reaches_the_height_of_its_total_however_it_is_cut() {
    // Both categories add to 100; one in three parts, one whole.
    let source = figure(
        &format!("stack = true\n{THREE}"),
        "k = [\"cut\", \"whole\"]\na = [33.3, 100]\nb = [33.3, 0]\nc = [33.4, 0]",
    );
    let shapes = fills(&source);
    let top = |cut: bool| {
        let middle = shapes.iter().map(|s| s.0.x0).min().expect("bars");
        shapes
            .iter()
            .filter(|s| (s.0.x0 == middle) == cut)
            .map(|s| s.0.y0)
            .min()
            .expect("a pile")
    };
    assert_eq!(top(true), top(false), "{shapes:?}");
    // A hairline of paper, two units, parts each piece from the one under it.
    let pile: Vec<Rect> = shapes.iter().take(5).map(|s| s.0).collect();
    let cut: Vec<&Rect> = pile.iter().filter(|r| r.x0 == pile[0].x0).collect();
    for pair in cut.windows(2) {
        assert_eq!(pair[0].y0 - pair[1].y1, 2 * 1024, "{pile:?}");
    }
}

#[test]
fn bars_are_vivid_until_a_value_is_written_inside_one() {
    let kit = tympan_kit::builtin("light").expect("a kit");
    let jade = *kit
        .palette
        .colors
        .get(&tympan_model::id::Name::new("jade").expect("a name"))
        .expect("jade");
    let one = "series = [{ column = \"a\", color = \"jade\" }]";
    let outside = figure(one, "k = [\"p\", \"q\"]\na = [3, 5]");
    assert!(fills(&outside).iter().all(|s| s.1 == jade.line));
    let inside = figure(
        &format!("stack = true\n{one}"),
        "k = [\"p\", \"q\"]\na = [3, 5]",
    );
    assert!(fills(&inside).iter().all(|s| s.1 == jade.solid));
}

#[test]
fn an_axis_that_leaves_zero_out_is_refused_for_bars() {
    let one = "series = [{ column = \"a\" }]\ny = { from = 10 }";
    let (ok, json) = report(&figure(one, "k = [\"p\", \"q\"]\na = [30, 50]"));
    assert!(!ok && json.contains("\"code\": \"G015\""), "{json}");
}

#[test]
fn too_many_names_to_stand_are_refused_once_and_offered_lying_down() {
    let names: Vec<String> = (1..=40).map(|n| format!("\"Item {n}\"")).collect();
    let values: Vec<String> = (1..=40).map(|n| n.to_string()).collect();
    let data = format!("k = [{}]\na = [{}]", names.join(", "), values.join(", "));
    let (ok, json) = report(&figure("series = [{ column = \"a\" }]", &data));
    assert!(!ok, "{json}");
    assert_eq!(json.matches("\"code\": ").count(), 1, "{json}");
    assert!(json.contains("Set chart.c.horizontal to true"), "{json}");
    let (ok, json) = report(&figure(
        "horizontal = true\nseries = [{ column = \"a\" }]",
        &data,
    ));
    assert!(ok, "{json}");
}

#[test]
fn awkward_data_draws_clean_standing_and_lying() {
    let two = "series = [{ column = \"a\" }, { column = \"b\" }]";
    let cases = [
        "k = [\"only\"]\na = [42]\nb = [7]",
        "k = [\"p\", \"q\", \"r\"]\na = [-5, -12, -7]\nb = [-1, -2, -3]",
        "k = [\"p\", \"q\", \"r\"]\na = [0, 0, 0]\nb = [0, 0, 0]",
        "k = [\"p\", \"q\"]\na = [1000000, 3]\nb = [2, 0.5]",
        "k = [\"p\", \"q\", \"r\"]\na = [30, nan, 50]\nb = [-8, 12, nan]",
    ];
    for data in cases {
        for extra in [
            "",
            "stack = true\n",
            "horizontal = true\n",
            "values = false\n",
        ] {
            let (ok, json) = report(&figure(&format!("{extra}{two}"), data));
            assert!(ok, "{extra}{data}\n{json}");
            // A million has no room on a narrow bar of a pair: that is said (W015), and
            // nothing else is.
            let expected = json.contains("\"W015\"") && data.contains("1000000");
            assert!(
                expected || !json.contains("\"severity\": \"warning\""),
                "{extra}{data}\n{json}"
            );
        }
    }
}

#[test]
fn hues_given_alike_to_bars_are_a_warning() {
    let alike =
        "series = [{ column = \"a\", color = \"blue\" }, { column = \"b\", color = \"blue\" }]";
    let (_, json) = report(&figure(alike, "k = [\"p\", \"q\"]\na = [3, 5]\nb = [4, 2]"));
    assert!(json.contains("\"code\": \"W008\""), "{json}");
}

const EXAMPLE: &str = include_str!("../../../examples/bars.toml");

/// `TYMPAN_BLESS=1 cargo test -p tympan-engine --test bars` rewrites them.
#[test]
fn golden_svg_in_both_themes() {
    for theme in ["light", "dark"] {
        let options = Options {
            theme,
            want: Want::Svg,
            geometry: false,
        };
        let outcome = run("bars.toml", EXAMPLE.as_bytes(), None, &options);
        let bytes = outcome.artifact.expect("the example passes");
        let path = format!(
            "{}/tests/chart_golden/bars-{theme}.svg",
            env!("CARGO_MANIFEST_DIR")
        );
        if std::env::var_os("TYMPAN_BLESS").is_some() {
            std::fs::write(&path, &bytes).expect("written");
        }
        assert_eq!(std::fs::read(&path).expect("a golden"), bytes, "{theme}");
    }
}

/// Where the baselines of the labels stand whose ids `wanted` takes, in drawing order.
fn baselines(source: &str, wanted: impl Fn(&str) -> bool) -> Vec<i32> {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let chart = figure.charts().standalone().expect("a chart");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    let items = placed.items();
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Glyphs { origin, .. } => {
                let what = items.get(op.item)?.to_string();
                wanted(&what).then_some(origin.y)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn text_that_stands_side_by_side_shares_a_baseline() {
    let data = "k = [\"p\", \"q\", \"r\", \"s\"]\na = [1200, 900, 900, 40]\nb = [900, 1200, 900, \
                30]\nc = [900, 900, 900, 20]";
    let series = "series = [{ column = \"a\", label = \"Ferries\" }, { column = \"b\", label = \
                  \"Night buses\" }, { column = \"c\", label = \"Trams\" }]\n";
    for extra in ["horizontal = true\nstack = true\n", "stack = true\n", ""] {
        let source = figure(&format!("{extra}{series}"), data);
        // A key names these: descenders in one name only move none.
        let names = baselines(&source, |id| {
            id.contains(".series[") && id.ends_with(".label")
        });
        if extra.is_empty() || extra.starts_with("horizontal") {
            assert_eq!(names.len(), 3, "{extra}");
            assert!(names.iter().all(|&y| y == names[0]), "{extra}{names:?}");
        }
    }
    // Over bars of one height, a number with a separator sits level with one without.
    let grouped = figure(
        "series = [{ column = \"a\" }]",
        "k = [\"p\", \"q\"]\na = [12000, 12000]",
    );
    let values = baselines(&grouped, |id| id.contains(".value["));
    assert_eq!(values.len(), 2);
    assert_eq!(values[0], values[1]);
}

#[test]
fn zero_is_written_without_the_decimals_of_the_others() {
    let source = figure(
        "series = [{ column = \"a\" }]",
        "k = [\"p\", \"q\"]\na = [0.001, 0]",
    );
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = figure.charts().standalone().expect("a chart");
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    let glyphs: Vec<usize> = placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Glyphs { line, .. } => {
                let what = placed.items().get(op.item)?.to_string();
                what.contains(".value[")
                    .then_some(line.runs().map(|run| run.glyphs.len()).sum::<usize>())
            }
            _ => None,
        })
        .collect();
    assert_eq!(glyphs, [5, 1]);
}

/// Where the two series names of a chart of two branches stand: the foot and the sides of each.
fn names(hill: &str) -> Vec<Rect> {
    let source = figure(
        "series = [{ column = \"harbour\", label = \"Harbour\" }, { column = \"hill\", label = \
         \"Hill\" }]\n",
        &format!("k = [\"Q1\", \"Q2\"]\nharbour = [520, 610]\nhill = [{hill}, 360]"),
    );
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let chart = figure.charts().standalone().expect("a chart");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    (0..placed.scene().items.len())
        .filter(|&n| {
            placed
                .items()
                .get(n)
                .map(ToString::to_string)
                .is_some_and(|id| id.starts_with("c.series") && id.ends_with("].label"))
        })
        .filter_map(|n| placed.scene().items.get(n).map(|item| item.rect))
        .collect()
}

#[test]
fn neighbouring_names_stand_apart_or_go_to_a_line_of_keys() {
    // Bars of clearly different height: each name at the height of its own bar.
    let [a, b] = names("330")[..] else {
        panic!("two names");
    };
    assert!(a.y1 < b.y0, "{a:?} {b:?}");
    // Bars nearly level: the names would read as one, so they are keys, over the plot and
    // side by side from the left.
    let [a, b] = names("505")[..] else {
        panic!("two names");
    };
    assert!(a.x1 < b.x0 && b.x0 - a.x1 >= 14 * 1024, "{a:?} {b:?}");
    let [c, _] = names("330")[..] else {
        panic!("two names");
    };
    assert!(a.y1 < c.y0, "{a:?} {c:?}");
}

#[test]
fn values_with_no_room_are_named_and_a_tried_fix_is_offered() {
    let months: Vec<String> = (1..=12).map(|m| format!("\"m{m:02}\"")).collect();
    let many = ["98765"; 12].join(", ");
    let source = format!(
        "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nkind = \"bar\"\nx = \"m\"\nvalues = \
         true\nseries = [{{ column = \"a\" }}, {{ column = \"b\" }}]\n[chart.c.data]\nm = [{}]\na \
         = [{many}]\nb = [{many}]\n",
        months.join(", ")
    );
    let outcome = tympan_engine::run(
        "c.toml",
        source.as_bytes(),
        None,
        &tympan_engine::Options {
            theme: "",
            want: tympan_engine::Want::ReportOnly,
            geometry: false,
        },
    );
    assert!(outcome.report.ok(), "a warning does not fail a run");
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert!(
        json.contains("\"W015\"") && json.contains("a of m01"),
        "{json}"
    );
    assert!(json.contains("Set chart.c.horizontal to true"), "{json}");
}

/// The gridlines lie over a band whether or not a title is drawn before it (#449).
#[test]
fn a_title_does_not_put_the_gridlines_under_a_band() {
    let days: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
    let days = days.join(", ");
    let series =
        "series = [{ column = \"n\", label = \"Rye\" }, { column = \"m\", label = \"Oat\" }]";
    let bars = "kind = \"bar\"".to_owned();
    for kind in [bars, "kind = \"line\"\npanels = true".to_owned()] {
        for title in ["", "title = \"Loaves\"\n"] {
            let source = format!(
                "[figure]\nalt = \"Loaves.\"\n{title}[chart.c]\n{kind}\nx = \"day\"\n{series}\n\
                 bands = [{{ y = [10, 20], label = \"Fair\" }}]\n[chart.c.data]\n\
                 day = [{days}]\nn = [{days}]\nm = [{days}]\n"
            );
            let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
            let kit = tympan_kit::builtin("light").expect("a kit");
            let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
            let chart = figure.charts().standalone().expect("a chart");
            let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
            let ops = &placed.drawing().ops;
            let tints = if kind.contains("panels") { 2 } else { 1 };
            let tint = ops
                .iter()
                .enumerate()
                .filter(|(_, op)| matches!(op.kind, OpKind::Polygon { .. }))
                .nth(tints - 1)
                .expect("a band")
                .0;
            let line = ops
                .iter()
                .position(|op| matches!(op.kind, OpKind::Rule { .. }))
                .expect("a gridline");
            assert!(line > tint, "{kind} {title}: {line} under {tint}");
        }
    }
}

/// Over the tint of a band a gridline is as far from the tint as it is from the paper (#450).
#[test]
fn gridlines_can_be_seen_over_a_band_of_the_default_color() {
    use tympan_model::kit::Rgb8;
    let apart = |a: Rgb8, b: Rgb8| {
        let one = |a: u8, b: u8| u32::from(a.abs_diff(b));
        one(a.r, b.r) + one(a.g, b.g) + one(a.b, b.b)
    };
    // Too many bars to write their values, so that the axis and its gridlines are drawn.
    let days: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
    let days = days.join(", ");
    let chart = |kind: &str| {
        format!(
            "[chart.c]\n{kind}\nx = \"day\"\nseries = [{{ column = \"n\", label = \"Rye\" }}, \
             {{ column = \"m\", label = \"Oat\" }}]\nbands = [{{ y = [5, 25], label = \"Fair\" }}]\n\
             [chart.c.data]\nday = [{days}]\nn = [{days}]\nm = [{days}]\n"
        )
    };
    let timeline = "[chart.t]\nkind = \"timeline\"\nlanes = [\"Rye\"]\n\
                    spans = [{ id = \"rest\", lane = \"Rye\", label = \"Rest\", \
                    from = \"2027-01-01\", to = \"2027-06-01\" }]\n\
                    bands = [{ x = [\"2027-01-20\", \"2027-03-20\"], label = \"Frost\" }]\n";
    let bodies = [
        chart("kind = \"bar\""),
        chart("kind = \"bar\"\nhorizontal = true\nvalues = false"),
        chart("kind = \"line\""),
        chart("kind = \"line\"\npanels = true"),
        timeline.to_owned(),
    ];
    for body in bodies {
        for theme in ["light", "dark"] {
            let source = format!("[figure]\nalt = \"Loaves.\"\n{body}");
            let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
            let kit = tympan_kit::builtin(theme).expect("a kit");
            let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
            let placed = match figure.charts().standalone() {
                Some(chart) => tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed"),
                None => {
                    let timeline = figure.timeline().expect("a timeline");
                    tympan_chart::place_timeline(&figure, timeline, &kit, &fonts).expect("placed")
                }
            };
            let paper = placed.drawing().background;
            let mut tint = None;
            let (mut over, mut beside) = (Vec::new(), Vec::new());
            for op in &placed.drawing().ops {
                match &op.kind {
                    OpKind::Polygon { points, fill } if tint.is_none() => {
                        tint = Some((points[0], points[2], *fill));
                    }
                    OpKind::Rule {
                        from,
                        to,
                        color,
                        group: 0,
                        ..
                    } => {
                        let (a, b, fill) = tint.expect("the band is drawn first");
                        let (x, y) = (from.x.midpoint(to.x), from.y.midpoint(to.y));
                        let inside = a.x.min(b.x) < x
                            && x < a.x.max(b.x)
                            && a.y.min(b.y) < y
                            && y < a.y.max(b.y);
                        if inside {
                            over.push(apart(*color, fill));
                        } else {
                            beside.push(apart(*color, paper));
                        }
                    }
                    _ => {}
                }
            }
            let faintest = beside.iter().min().expect("a line on the paper");
            assert!(!over.is_empty(), "{theme}: {source}");
            assert!(
                over.iter().all(|far| far >= faintest),
                "{theme} {over:?} {faintest}: {source}"
            );
        }
    }
}
