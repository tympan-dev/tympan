//! A chart from source to report and drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Outcome, Want, run, run_with};
use tympan_model::drawing::OpKind;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::scale::Scale;

fn figure(body: &str) -> String {
    format!(
        "[figure]\ntitle = \"Visitors\"\nalt = \"Visitors by month.\"\n\n[chart.visits]\nx = \
         \"month\"\nseries = [{{ column = \"north\" }}, {{ column = \"south\" }}]\n{body}\n\
         [chart.visits.data]\nmonth = [\"2026-01\", \"2026-02\", \"2026-03\", \"2026-04\"]\n\
         north = [120, 135.5, nan, 160]\nsouth = [90, 95, 100, 110]\n"
    )
}

fn report(source: &str, want: Want) -> (bool, String, bool) {
    let options = Options {
        theme: "",
        want,
        geometry: false,
    };
    let outcome = run("visits.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    (outcome.report.ok(), json, outcome.artifact.is_some())
}

#[test]
fn a_chart_passes_and_counts_what_is_missing() {
    let png = Want::Png {
        width: None,
        scale: Scale::TWO,
        upscale: false,
    };
    for want in [Want::Svg, png] {
        let (ok, json, drawn) = report(&figure(""), want);
        assert!(ok && drawn, "{json}");
        assert!(json.contains("\"missing\": 1") && json.contains("\"tested_only\""));
    }
}

#[test]
fn a_value_outside_the_axis_is_refused_and_nothing_is_drawn() {
    let (ok, json, drawn) = report(&figure("y = { to = 150 }"), Want::Svg);
    assert!(!ok && !drawn && json.contains("\"G014\""), "{json}");
    assert!(
        json.contains("1 value of the chart is above chart.visits.y.to = 150"),
        "{json}"
    );
    assert!(
        json.contains("Widen chart.visits.y.to to 160") && json.contains("north"),
        "{json}"
    );
}

#[test]
fn a_column_the_data_does_not_have_is_named() {
    let source = figure("").replace("column = \"south\"", "column = \"sout\"");
    let (ok, json, _) = report(&source, Want::ReportOnly);
    assert!(
        !ok && json.contains("\"S022\"") && json.contains("south"),
        "{json}"
    );
}

#[test]
fn a_data_file_that_was_not_given_is_refused() {
    let source = figure("data = \"visits.csv\"");
    let source = source.split("[chart.visits.data]").next().expect("a head");
    let (ok, json, _) = report(source, Want::ReportOnly);
    assert!(!ok && json.contains("\"S020\""), "{json}");
}

const EXAMPLE: &str = include_str!("../../../examples/chart.toml");

fn golden(name: &str, theme: &str, want: Want) {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    let outcome = run("chart.toml", EXAMPLE.as_bytes(), None, &options);
    let bytes = outcome.artifact.expect("the example passes");
    let path = format!("{}/tests/chart_golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("TYMPAN_BLESS").is_some() {
        std::fs::write(&path, &bytes).expect("written");
    }
    assert_eq!(
        std::fs::read(&path).expect("a golden"),
        bytes,
        "{name} changed"
    );
}

/// `TYMPAN_BLESS=1 cargo test -p tympan-engine --test chart` rewrites them.
#[test]
fn golden_svg_in_both_themes() {
    golden("light.svg", "light", Want::Svg);
    golden("dark.svg", "dark", Want::Svg);
}

#[test]
#[cfg_attr(
    not(all(target_os = "linux", target_arch = "x86_64")),
    ignore = "PNG bytes are promised on Linux x86_64 only"
)]
fn golden_png() {
    let png = |scale| Want::Png {
        width: None,
        scale,
        upscale: true,
    };
    golden("light.png", "light", png(Scale::ONE));
    golden("light@2x.png", "light", png(Scale::TWO));
    golden("dark.png", "dark", png(Scale::ONE));
    golden("dark@2x.png", "dark", png(Scale::TWO));
}

#[test]
fn a_value_that_is_not_a_number_is_refused_by_row() {
    let source = figure("").replace("south = [90, 95,", "south = [90, \"many\",");
    let (ok, json, drawn) = report(&source, Want::Svg);
    assert!(!ok && !drawn && json.contains("\"S021\""), "{json}");
    assert!(json.contains("Row 2 of column `south`"), "{json}");
}

/// Every part a line chart takes besides its series.
const ANNOTATED: &str = "lines = [{ y = 150, label = \"Target {y}\", color = \"orange\" }]\n\
     bands = [{ y = [70, 80], label = \"Usual {y}\", color = \"jade\" }]\n\
     marks = [{ x = \"max\", series = \"north\", label = \"Peak {y}\", note = \"{x}\" }]\n\
     y = { from = 50, to = 200, unit = \"visits\" }";

#[test]
fn lines_bands_and_marks_are_drawn_and_worded_with_the_unit() {
    let (ok, json, drawn) = report(&figure(ANNOTATED), Want::Svg);
    assert!(ok && drawn, "{json}");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let source = figure(ANNOTATED);
    let outcome = run("visits.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    for id in [
        "line[0].label",
        "band[0].label",
        "mark[0].label",
        "mark[0].note",
    ] {
        assert!(json.contains(id), "{id} is not placed: {json}");
    }
}

#[test]
fn a_reference_line_outside_the_stated_range_is_refused() {
    let body = "lines = [{ y = 500 }]\ny = { to = 200 }";
    let (ok, json, drawn) = report(&figure(body), Want::Svg);
    assert!(!ok && !drawn && json.contains("lines[0]"), "{json}");
}

#[test]
fn a_level_has_no_x_and_a_mark_needs_a_value_there() {
    let level = "lines = [{ y = 100, label = \"At {x}\" }]";
    let (ok, json, _) = report(&figure(level), Want::ReportOnly);
    assert!(!ok && json.contains("\"S013\""), "{json}");
    let mark = "marks = [{ x = \"2026-03\", series = \"north\", label = \"Gap\" }]";
    let (ok, json, _) = report(&figure(mark), Want::ReportOnly);
    assert!(!ok && json.contains("\"S021\""), "{json}");
}

#[test]
fn a_thousands_separator_is_refused_and_said_to_be_one() {
    let source = figure("").replace("south = [90, 95,", "south = [90, \"1,000\",");
    let (_, json, _) = report(&source, Want::ReportOnly);
    assert!(
        json.contains("thousands separators are not read, so write 1000"),
        "{json}"
    );
}

/// Series `a` stops early where `b` runs on at its value and `c` and `d` close in above and
/// below, so its name has nowhere to stand but the column, and its leader runs over the end of
/// `b`.
#[test]
fn a_leader_over_another_point_is_not_ok() {
    let source = "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = \"x\"\n\
         y = { from = 0, to = 10 }\n\
         series = [{ column = \"a\" }, { column = \"b\" }, { column = \"c\" }, { column = \"d\" }]\n\
         [chart.c.data]\nx = [1, 2, 3, 4, 5]\n\
         a = [1, 3, 5, nan, nan]\nb = [5, 5, 5, 5, 5]\n\
         c = [5.5, 5.5, 5.5, 5.5, 5.5]\nd = [4.5, 4.5, 4.5, 4.5, 4.5]\n";
    let (ok, json, drawn) = report(source, Want::Svg);
    assert!(!ok && !drawn && json.contains("\"G016\""), "{json}");
}

#[test]
fn many_series_ending_close_together_are_each_marked_and_named() {
    let columns: Vec<String> = (0..8).map(|n| format!("{{ column = \"s{n}\" }}")).collect();
    let data: String = (0..8)
        .map(|n| format!("s{n} = [10, {}]\n", 100 + 2 * n))
        .collect();
    let source = format!(
        "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = \"x\"\nseries = [{}]\n\
         [chart.c.data]\nx = [1, 2]\n{data}",
        columns.join(", ")
    );
    let (ok, json, drawn) = report(&source, Want::Svg);
    assert!(ok && drawn, "{json}");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("c.toml", source.as_bytes(), None, &options);
    let svg = String::from_utf8(outcome.artifact.expect("drawn")).expect("UTF-8");
    assert_eq!(svg.matches("<circle").count(), 8, "one dot for each end");
}

/// An ordinary chart from a seed: up to six series that wander, cycle or climb, with lines,
/// bands and marked points.
fn ordinary(seed: u64) -> String {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = move |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let rows = [6, 12, 24, 36, 90, 200][usize::try_from(next(6)).expect("small")];
    let count = 1 + next(6);
    let kind = next(3);
    let series: Vec<Vec<i64>> = (0..count)
        .map(|_| {
            let mut level = 300 + i64::try_from(next(700)).expect("small");
            (0..rows)
                .map(|row| {
                    let noise = i64::try_from(next(121)).expect("small") - 60;
                    let wave = [0, 80, 150, 180, 150, 80, 0, -80, -150, -180, -150, -80];
                    match kind {
                        0 => level = (level + noise).max(20),
                        1 => return (level + wave[row % 12] + noise / 3).max(20),
                        _ => level += 6 + noise / 4,
                    }
                    level.max(20)
                })
                .collect()
        })
        .collect();
    let all = || series.iter().flatten().copied();
    let (low, high) = (all().min().expect("some"), all().max().expect("some"));
    let at = |percent: i64| low + (high - low) * percent / 100;
    let mut body = String::from("[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = \"x\"\n");
    let names: Vec<String> = (0..count)
        .map(|n| format!("{{ column = \"series {n}\" }}"))
        .collect();
    body += &format!("series = [{}]\n", names.join(", "));
    if next(2) == 0 {
        let y = at(20 + i64::try_from(next(75)).expect("small"));
        body += &format!("lines = [{{ y = {y}, label = \"Target {{y}}\" }}]\n");
    }
    if next(3) == 0 {
        let from = at(10 + i64::try_from(next(50)).expect("small"));
        let to = from + (high - low) / 5 + 1;
        body += &format!("bands = [{{ y = [{from}, {to}], label = \"Usual range {{y}}\" }}]\n");
    }
    let marks: Vec<String> = (0..next(3))
        .map(|n| {
            let (end, word) = [("max", "Best"), ("min", "Fewest")][usize::try_from(n).expect("0 or 1")];
            let of = next(count);
            format!(
                "{{ x = \"{end}\", series = \"series {of}\", label = \"{word} {{y}}\", note = \"{{x}}\" }}"
            )
        })
        .collect();
    body += &format!("marks = [{}]\n[chart.c.data]\n", marks.join(", "));
    let xs: Vec<String> = (1..=rows).map(|x| x.to_string()).collect();
    body += &format!("x = [{}]\n", xs.join(", "));
    for (n, values) in series.iter().enumerate() {
        let values: Vec<String> = values.iter().map(i64::to_string).collect();
        body += &format!("\"series {n}\" = [{}]\n", values.join(", "));
    }
    body
}

/// Tympan places the labels of a chart, so it has to find room for them or make it.
#[test]
fn ordinary_charts_pass() {
    let failed: Vec<u64> = (0..60)
        .filter(|&seed| !report(&ordinary(seed), Want::ReportOnly).0)
        .collect();
    assert!(failed.len() <= 2, "seeds {failed:?} are refused");
}

#[test]
fn a_chart_too_small_is_refused_and_offered_a_size_that_works() {
    let (ok, json, drawn) = report(&figure("size = [130, 70]"), Want::Svg);
    assert!(!ok && !drawn, "{json}");
    assert!(
        json.contains("Set chart.visits.size to [195, 105]"),
        "{json}"
    );
    let (ok, json, _) = report(&figure("size = [195, 105]"), Want::Svg);
    assert!(ok, "{json}");
}

#[test]
fn a_label_wider_than_the_chart_is_said_to_be() {
    let long = "a very long remark about this month ".repeat(6);
    let body = format!("marks = [{{ x = \"max\", series = \"north\", label = \"{long}\" }}]");
    let (ok, json, _) = report(&figure(&body), Want::Svg);
    assert!(!ok && json.contains("shorten it"), "{json}");
}

/// What reads badly in a placed chart, though nothing is wrong with it.
#[derive(Default, Debug)]
struct Taste {
    /// Lines of data that the leaders of marked points cross.
    crossed: usize,
    /// Nearly level leaders beside a gridline or the axis.
    level: usize,
    /// Labels set across the edge of a band.
    straddling: usize,
    /// Names without a leader that stand nearer to another point than to their own.
    nearer: usize,
}

const UNIT: i64 = 1024;

fn segments_cross(a: (i64, i64), b: (i64, i64), c: (i64, i64), d: (i64, i64)) -> bool {
    let side = |o: (i64, i64), p: (i64, i64), q: (i64, i64)| {
        ((p.0 - o.0) * (q.1 - o.1) - (p.1 - o.1) * (q.0 - o.0)).signum()
    };
    side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0
}

fn taste(source: &str, into: &mut Taste) {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let chart = figure.charts().standalone().expect("a chart");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    let at = |p: tympan_model::geom::Point| (i64::from(p.x), i64::from(p.y));
    // Marks follow the series and the reference lines among the groups.
    let marks = 1 + chart.series.len() + chart.overlays.lines.len();
    let marks = marks..marks + chart.overlays.marks.len();
    let mut leaders = Vec::new();
    let mut data = Vec::new();
    let mut rules = Vec::new();
    let mut bands = Vec::new();
    let mut dots = Vec::new();
    for op in &placed.drawing().ops {
        match &op.kind {
            OpKind::Line {
                points,
                width: 1024,
                group,
                ..
            } if marks.contains(group) => leaders.push((at(points[0]), at(points[1]), *group)),
            OpKind::Line { points, width, .. } if *width > 1024 => {
                data.extend(points.windows(2).map(|w| (at(w[0]), at(w[1]))));
            }
            OpKind::Rule { from, to, .. } if from.y == to.y => rules.push(i64::from(from.y)),
            OpKind::Polygon { points, .. } => {
                bands.push((at(points[0]), at(points[2])));
            }
            OpKind::Dot { centre, group, .. } => dots.push((at(*centre), *group)),
            _ => {}
        }
    }
    for &(a, b, _) in &leaders {
        into.crossed += data
            .iter()
            .filter(|&&(c, d)| segments_cross(a, b, c, d))
            .count();
        let flat = (b.1 - a.1).abs() * 6 < (b.0 - a.0).abs();
        if flat && rules.iter().any(|&y| (a.1 - y).abs() < 10 * UNIT) {
            into.level += 1;
        }
    }
    for (n, item) in placed.scene().items.iter().enumerate() {
        let Some(ItemRef::Chart(_, part)) = placed.items().get(n) else {
            continue;
        };
        let r = item.rect;
        let (x0, x1) = (i64::from(r.x0), i64::from(r.x1));
        let (y0, y1) = (i64::from(r.y0), i64::from(r.y1));
        if bands.iter().any(|&((bx0, top), (bx1, foot))| {
            x0 < bx1 && bx0 < x1 && [top, foot].iter().any(|&e| y0 < e && e < y1)
        }) {
            into.straddling += 1;
        }
        let ChartPart::Mark(m) = part else { continue };
        let own = marks.start + m;
        if leaders.iter().any(|&(_, _, g)| g == own) {
            continue;
        }
        let far = |p: (i64, i64)| {
            let dx = (x0 - p.0).max(p.0 - x1).max(0);
            let dy = (y0 - p.1).max(p.1 - y1).max(0);
            dx * dx + dy * dy
        };
        let Some(&(centre, _)) = dots.iter().find(|d| d.1 == own) else {
            continue;
        };
        if dots
            .iter()
            .any(|&(c, _)| c != centre && far(c) < far(centre))
        {
            into.nearer += 1;
        }
    }
}

/// Taste, counted over the same ordinary charts, so that it cannot quietly get worse.
#[test]
fn ordinary_charts_read_well() {
    let mut all = Taste::default();
    for seed in 0..120 {
        taste(&ordinary(seed), &mut all);
    }
    // What is left are leaders of points among the lines, which every clear place is across.
    assert!(
        all.crossed <= 28 && all.level == 0 && all.straddling <= 2 && all.nearer <= 3,
        "{all:?}"
    );
}

#[test]
fn reference_lines_that_read_as_one_are_a_warning() {
    let lines = "lines = [{ y = 100 }, { y = 100.2 }, { y = 140 }]";
    let (ok, json, drawn) = report(&figure(lines), Want::Svg);
    assert!(ok && drawn, "{json}");
    assert_eq!(json.matches("\"code\": \"W007\"").count(), 1, "{json}");
    assert!(
        json.contains("lines[0].y (100) and chart.visits.lines[1].y (100.2)"),
        "{json}"
    );
    let edge = "lines = [{ y = 100 }]\nbands = [{ y = [80, 100] }]";
    let (ok, json, drawn) = report(
        &figure(edge),
        Want::Png {
            width: None,
            scale: Scale::ONE,
            upscale: false,
        },
    );
    assert!(ok && drawn, "a warning does not stop a raster: {json}");
    assert!(
        json.contains("an edge of chart.visits.bands[0].y"),
        "{json}"
    );
}

#[test]
fn a_log_axis_gives_each_decade_the_same_height() {
    let source = figure("y = { scale = \"log\" }").replace(
        "south = [90, 95, 100, 110]",
        "south = [10, 100, 1000, 10000]",
    );
    let (ok, json, drawn) = report(&source, Want::Svg);
    assert!(ok && drawn, "{json}");
    let parsed = tympan_source::parse("v.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = parsed.charts().standalone().expect("a chart");
    let placed = tympan_chart::place(&parsed, chart, &kit, &fonts).expect("placed");
    let south = placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Line { points, width, .. } if *width > 1024 => Some(points),
            _ => None,
        })
        .next_back()
        .expect("a series");
    let steps: Vec<i32> = south.windows(2).map(|w| w[0].y - w[1].y).collect();
    assert!(
        steps.windows(2).all(|w| w[0].abs_diff(w[1]) <= 2),
        "{steps:?}"
    );
}

#[test]
fn a_log_axis_takes_only_values_above_zero_and_a_known_scale() {
    let zero = figure("y = { scale = \"log\" }")
        .replace("south = [90, 95, 100, 110]", "south = [0, 95, 100, 110]");
    let (ok, json, _) = report(&zero, Want::Svg);
    assert!(
        !ok && json.contains("\"G014\"") && json.contains("log scale"),
        "{json}"
    );
    // A level, a band from zero and a stated end are refused too, each by name.
    for (body, named) in [
        (
            "lines = [{ y = -5 }]",
            "reference line chart.visits.lines[0].y is -5",
        ),
        (
            "bands = [{ y = [0, 50] }]",
            "band chart.visits.bands[0].y is 0",
        ),
        (
            "y = { scale = \"log\", from = 0 }",
            "axis end chart.visits.y.from is 0",
        ),
    ] {
        let body = if body.starts_with('y') {
            body.to_string()
        } else {
            format!("y = {{ scale = \"log\" }}\n{body}")
        };
        let (ok, json, _) = report(&figure(&body), Want::Svg);
        assert!(!ok && json.contains(named), "{json}");
    }
    let (ok, json, _) = report(&figure("y = { scale = \"cube\" }"), Want::Svg);
    assert!(!ok && json.contains("\"S013\""), "{json}");
}

#[test]
fn the_light_lines_of_a_log_axis_give_a_name_way() {
    let source = figure("y = { scale = \"log\" }\nmarks = [{ x = \"max\", series = \"south\", note = \"{y} in {x}\", label = \"Best month of all\" }]")
        .replace("south = [90, 95, 100, 110]", "south = [10, 100, 9000, 800]");
    let (ok, json, drawn) = report(&source, Want::Svg);
    assert!(ok && drawn, "{json}");
}

#[test]
fn json_data_draws_the_same_chart_as_the_same_data_inline() {
    struct One(&'static str);
    impl tympan_model::chart::DataFiles for One {
        fn read(&self, _path: &str) -> Option<Vec<u8>> {
            Some(self.0.as_bytes().to_vec())
        }
    }
    let inline = figure("");
    let named = inline
        .split("[chart.visits.data]")
        .next()
        .expect("head")
        .to_string()
        + "data = \"v.json\"\n";
    let json = One(r#"[
        {"month": "2026-01", "north": 120, "south": 90},
        {"month": "2026-02", "north": 135.5, "south": 95},
        {"month": "2026-03", "north": null, "south": 100},
        {"month": "2026-04", "north": 160, "south": 110}
    ]"#);
    let options = Options {
        theme: "",
        want: Want::Png {
            width: None,
            scale: Scale::ONE,
            upscale: false,
        },
        geometry: false,
    };
    let from_file = run_with("v.toml", named.as_bytes(), None, &json, &options).artifact;
    let from_inline = run("v.toml", inline.as_bytes(), None, &options).artifact;
    assert!(from_file.is_some());
    // Pixels carry no digest of the source, which differs.
    assert_eq!(from_file, from_inline);
}

#[test]
fn colours_the_author_gives_alike_are_a_warning() {
    let series = "series = [{ column = \"north\" }, { column = \"south\" }]";
    let same = figure("").replace(
        series,
        "series = [{ column = \"north\", color = \"jade\" }, { column = \"south\", color = \"jade\" }]",
    );
    let (ok, json, drawn) = report(&same, Want::Svg);
    assert!(ok && drawn, "{json}");
    assert!(
        json.contains("\"code\": \"W008\"") && json.contains("same colour"),
        "{json}"
    );
    // One stated colour beside Tympan's own, and Tympan's own alone, say nothing.
    let one = figure("").replace(
        series,
        "series = [{ column = \"north\", color = \"blue\" }, { column = \"south\" }]",
    );
    for source in [one, figure("")] {
        let (_, json, _) = report(&source, Want::Svg);
        assert!(!json.contains("\"code\": \"W008\""), "{json}");
    }
}

#[test]
fn points_that_share_a_pixel_column_are_a_warning_at_that_width() {
    let column = |f: &dyn Fn(usize) -> String| (0..1500).map(f).collect::<Vec<_>>().join(", ");
    let source = format!(
        "[figure]\ntitle = \"Visitors\"\nalt = \"Visitors.\"\n\n[chart.visits]\nx = \"n\"\nseries = \
         [{{ column = \"north\" }}]\n\n[chart.visits.data]\nn = [{}]\nnorth = [{}]\n",
        column(&|n| n.to_string()),
        column(&|n| (100 + n / 10).to_string()),
    );
    let (ok, json, drawn) = report(&source, Want::Svg);
    assert!(ok && drawn, "{json}");
    assert!(
        json.contains("\"code\": \"W009\"") && json.contains("814 pixels wide"),
        "{json}"
    );
    let wide = Want::Png {
        width: Some(830),
        scale: Scale::parse("4").expect("a scale"),
        upscale: true,
    };
    let (ok, json, drawn) = report(&source, wide);
    assert!(
        ok && drawn && !json.contains("\"code\": \"W009\""),
        "{json}"
    );
}

/// The kernel judges a chart's lines: a label moved onto one is G013, in the chart's words.
#[test]
fn the_kernel_finds_a_label_moved_onto_a_line() {
    let figure = tympan_source::parse("c.toml", EXAMPLE.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let chart = figure.charts().standalone().expect("a chart");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    let mut scene = placed.scene().clone();
    assert!(tympan_engine::judge(&figure, &scene, placed.items()).is_empty());
    let end = scene.strokes.last().expect("a line").a;
    let label = scene.items.get_mut(1).expect("a label");
    let (wide, tall) = (label.rect.x1 - label.rect.x0, label.rect.y1 - label.rect.y0);
    label.rect.x0 = end.x - wide / 2;
    label.rect.y0 = end.y - tall / 2;
    label.rect.x1 = label.rect.x0 + wide;
    label.rect.y1 = label.rect.y0 + tall;
    label.slot = label.rect;
    let found = tympan_engine::judge(&figure, &scene, placed.items());
    assert!(
        found
            .iter()
            .any(|d| d.message.contains("is less than 1 unit from")),
        "{found:?}"
    );
}

/// One series over the times given.
fn timed(times: &[&str], x: &str) -> String {
    let at: Vec<String> = times.iter().map(|t| format!("\"{t}\"")).collect();
    let values: Vec<String> = (1..=times.len()).map(|n| n.to_string()).collect();
    format!(
        "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = {x}\nseries = [{{ column = \
         \"v\" }}]\n[chart.c.data]\nt = [{}]\nv = [{}]\n",
        at.join(", "),
        values.join(", ")
    )
}

#[test]
fn times_are_read_as_exports_write_them() {
    for times in [
        ["2026-03-04T09:00:00Z", "2026-03-04T09:00:30+00:00"],
        [
            "2026-03-04 09:00:00.000001+02",
            "2026-03-04 09:00:00.000002+0200",
        ],
        ["2026-03-04T09:00", "2026-03-04T09:00:00.5000000000"],
        ["2026-03-04T23:59:59-05:30", "2026-03-05T00:00:00-05:30"],
    ] {
        let (ok, json, drawn) = report(&timed(&times, "\"t\""), Want::Svg);
        assert!(ok && drawn, "{times:?}: {json}");
    }
}

#[test]
fn times_that_differ_in_offset_or_are_too_fine_are_refused() {
    let said = |times: &[&str]| {
        let (ok, json, _) = report(&timed(times, "\"t\""), Want::Svg);
        assert!(!ok && json.contains("\"S021\""), "{times:?}: {json}");
        json
    };
    // The night the clocks go forward.
    let json = said(&[
        "2026-03-29T00:30:00+01:00",
        "2026-03-29T01:30:00+01:00",
        "2026-03-29T03:30:00+02:00",
    ]);
    assert!(
        json.contains("Rows 1 and 3 of column `t`") && json.contains("in UTC"),
        "{json}"
    );
    let json = said(&["2026-03-04T09:00", "2026-03-04T10:00Z"]);
    assert!(json.contains("Rows 1 and 2"), "{json}");
    let json = said(&["2026-03-04T09:00:00.0000001", "2026-03-04T10:00"]);
    assert!(json.contains("finer than a microsecond"), "{json}");
}

#[test]
fn a_word_for_a_missing_value_is_told_what_a_gap_is() {
    let source = figure("").replace("[120, 135.5, nan, 160]", "[120, 135.5, \"NA\", 160]");
    let (ok, json, _) = report(&source, Want::Svg);
    assert!(
        !ok && json.contains("left empty, and is drawn as a gap"),
        "{json}"
    );
}

#[test]
fn an_x_axis_takes_a_title_and_numbers_a_unit() {
    let numbers = "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = { column = \"d\", title = \
                   \"Distance\", unit = \"km\" }\nseries = [{ column = \"v\" }]\nmarks = [{ x = \
                   \"max\", label = \"Top at {x}\" }]\n[chart.c.data]\nd = [1, 2, 3]\nv = [4, 6, 5]\n";
    let outcome = run(
        "c.toml",
        numbers.as_bytes(),
        None,
        &Options {
            theme: "",
            want: Want::Svg,
            geometry: true,
        },
    );
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert!(json.contains("c.x.title"), "{json}");
    let dated = timed(
        &["2026-01-01", "2026-01-02"],
        "{ column = \"t\", unit = \"d\" }",
    );
    let (ok, json, _) = report(&dated, Want::Svg);
    assert!(!ok && json.contains("\"S013\""), "{json}");
}

/// The widths of the y axis's labels, from the bottom up.
fn y_label_widths(y: &str) -> Vec<f64> {
    let outcome = run(
        "c.toml",
        figure(y).as_bytes(),
        None,
        &Options {
            theme: "",
            want: Want::Svg,
            geometry: true,
        },
    );
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    (0..)
        .map_while(|n| {
            let item = json.split_once(&format!("\"visits.y[{n}]\""))?.1;
            let width = item.split_once("\"width\": ")?.1;
            width.split([',', '\n']).next()?.trim().parse().ok()
        })
        .collect()
}

#[test]
fn a_unit_the_author_writes_is_on_the_topmost_label_of_the_axis() {
    let plain = y_label_widths("");
    let with = y_label_widths("y = { unit = \"visits\" }");
    assert_eq!(plain.len(), with.len());
    let (top, rest) = with.split_last().expect("labels");
    assert_eq!(rest, &plain[..rest.len()]);
    assert!(*top > plain[rest.len()]);
}

#[test]
fn a_moved_name_is_judged_where_it_lands_and_may_be_excused() {
    let chart = "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = \"t\"\nseries = [{ column = \
                 \"v\" }]\nlines = [{ y = 20, label = \"Limit\", label_offset = [0, 12] }]\n\
                 [chart.c.data]\nt = [1, 2, 3, 4, 5]\nv = [10, 40, 15, 35, 12]\n";
    let (ok, json, _) = report(chart, Want::Svg);
    assert!(!ok && json.contains("\"G013\""), "{json}");
    assert!(
        json.contains("Change or take out its label_offset"),
        "{json}"
    );
    let allow = |item: &str| {
        format!(
            "[[allow]]\ncode = \"G013\"\nitems = [\"c.line[0].label\", \"{item}\"]\nreason = \
             \"r\"\n"
        )
    };
    let excused = format!("{chart}{}{}", allow("c.line[0]"), allow("c.y"));
    let (ok, json, drawn) = report(&excused, Want::Svg);
    assert!(ok && drawn, "{json}");
    let (ok, json, _) = report(&format!("{excused}{}", allow("c.series[0]")), Want::Svg);
    assert!(!ok && json.contains("\"A001\""), "{json}");
    let (ok, json, _) = report(&format!("{chart}{}", allow("c.nothing")), Want::Svg);
    assert!(!ok && json.contains("\"S013\""), "{json}");
}

#[test]
fn an_exception_may_name_each_title_of_the_axes() {
    for title in ["c.x.title", "c.y.title"] {
        let source = format!(
            "{}[[allow]]\ncode = \"G005\"\nitems = [\"{title}\", \"c.x[0]\"]\nreason = \"r\"\n",
            timed(&["2026-01-01", "2026-01-02"], "\"t\"")
        );
        // The name is known, so what is wrong is only that nothing needs the exception.
        let (ok, json, _) = report(&source, Want::Svg);
        assert!(!ok && json.contains("\"A001\""), "{title}: {json}");
        assert!(!json.contains("\"S013\""), "{title}: {json}");
    }
}

/// A line chart of `w.csv`, whose columns are `t` and `v`, with `keys` on the chart.
fn from_file(keys: &str, csv: &str) -> (bool, String) {
    struct One(Vec<u8>);
    impl tympan_model::chart::DataFiles for One {
        fn read(&self, _path: &str) -> Option<Vec<u8>> {
            Some(self.0.clone())
        }
    }
    let source = format!(
        "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\ndata = \"w.csv\"\nseries = [{{ column = \
         \"v\" }}]\n{keys}\n"
    );
    let data = One(csv.as_bytes().to_vec());
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let outcome = tympan_engine::run_with("c.toml", source.as_bytes(), None, &data, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    (outcome.report.ok(), json)
}

#[test]
fn zones_utc_and_gmt_are_read_and_others_are_named() {
    for end in [" +0000", " +02:00", " UTC", " GMT", " Z"] {
        let csv = format!("t,v\n2026-03-04 09:00{end},1\n2026-03-04 10:00{end},2\n");
        let (ok, json) = from_file("x = \"t\"", &csv);
        assert!(ok, "{end}: {json}");
    }
    for (cell, said) in [
        ("2026-03-04 09:00 CST", "only UTC and GMT"),
        ("04/03/2026 09:00", "order of day and month"),
        ("3/4/2026", "order of day and month"),
    ] {
        let (ok, json) = from_file("x = \"t\"", &format!("t,v\n{cell},1\n"));
        assert!(!ok && json.contains(said), "{cell}: {json}");
    }
}

#[test]
fn a_semicolon_file_is_read_only_when_the_chart_says_so() {
    let csv = "t;v\n2026-03-04;1,5\n2026-03-05;2,25\n";
    let (ok, json) = from_file("x = \"t\"", csv);
    assert!(!ok && json.contains("Add separator = \\\";\\\""), "{json}");
    let keys = "x = \"t\"\nseparator = \";\"\ndecimal = \",\"";
    let (ok, json) = from_file(keys, csv);
    assert!(ok, "{json}");
    let (ok, json) = from_file(keys, "t;v\n2026-03-04;1.234\n");
    assert!(!ok && json.contains("has a point"), "{json}");
}

#[test]
fn unix_time_is_never_taken_silently() {
    let csv = "t,v\n1772614800,1\n1772618400,2\n";
    let (ok, json) = from_file("x = \"t\"", csv);
    assert!(ok && json.contains("\"code\": \"W016\""), "{json}");
    assert!(
        json.contains("Add time = \\\"unix\\\" to chart.c.x"),
        "{json}"
    );
    for keys in [
        "x = { column = \"t\", time = \"unix\" }",
        "x = { column = \"t\", time = \"unix\" }\nmarks = [{ x = 1772618400, label = \"At\" }]",
        "x = { column = \"t\", unit = \"bytes\" }",
    ] {
        let (ok, json) = from_file(keys, csv);
        assert!(ok && !json.contains("\"code\": \"W016\""), "{keys}: {json}");
    }
    let millis = "t,v\n1772614800000,1\n1772618400000,2\n";
    let (_, json) = from_file("x = \"t\"", millis);
    assert!(json.contains("unix-ms"), "{json}");
    let (ok, json) = from_file("x = { column = \"t\", time = \"unix\" }", millis);
    assert!(!ok && json.contains("milliseconds are"), "{json}");
}

/// The garden's visitors, shown where `target` says, with `more` under the chart.
fn shown_at(target: &str, more: &str) -> Outcome {
    let source = format!(
        "[figure]\ntitle = \"Visitors at the garden\"\nalt = \"Monthly visitors.\"\n\
         target = {target}\n\n[chart.visits]\nx = \"month\"\n\
         series = [{{ column = \"people\", label = \"Visitors\" }}]\n\
         data = {{ month = [\"2026-01\", \"2026-02\", \"2026-03\"], people = [310, 340, 500] }}\n{more}"
    );
    let options = Options {
        theme: "light",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

/// Each diagnostic as its code and the fixes it was offered.
fn judged(outcome: &Outcome) -> Vec<(String, Vec<String>)> {
    let found = outcome.report.findings().diagnostics.as_slice();
    found
        .iter()
        .map(|d| {
            let fixes = d.fixes.iter().map(|f| f.title().to_owned()).collect();
            (d.code().to_string(), fixes)
        })
        .collect()
}

#[test]
fn a_chart_is_judged_on_the_page_it_states() {
    let met = shown_at("{ width_px = 1300 }", "");
    assert!(
        met.report.ok() && judged(&met).is_empty(),
        "{:?}",
        judged(&met)
    );
    let small = shown_at("{ width_px = 450 }", "");
    let fix = vec!["Set chart.visits.size to [632, 360]".to_owned()];
    assert!(small.report.ok());
    assert_eq!(judged(&small), [("W014".to_owned(), fix)]);
    let refused = shown_at("{ width_px = 400, min_px = 9 }", "size = [774, 360]\n");
    let fix = vec!["Set chart.visits.size to [492, 360]".to_owned()];
    assert!(!refused.report.ok());
    assert_eq!(judged(&refused), [("G011".to_owned(), fix)]);
    let printed = shown_at("{ width_mm = 90, min_pt = 8 }", "");
    assert_eq!(judged(&printed), [("G011".to_owned(), Vec::new())]);
}
