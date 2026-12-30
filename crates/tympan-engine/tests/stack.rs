//! Stacks of areas, `kind = "area"` with `stack = true`, from source to report and drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Want, run};
use tympan_kernel::Rect;
use tympan_model::drawing::OpKind;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;

/// A stack of columns `a`, `b`, ... with `keys` on the chart.
fn figure(keys: &str, values: &[&str]) -> String {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let columns: Vec<_> = names.iter().zip(values).collect();
    let t: Vec<String> = (1..=values[0].split(',').count())
        .map(|n| n.to_string())
        .collect();
    let series: Vec<String> = columns
        .iter()
        .map(|(n, _)| format!("{{ column = \"{n}\", label = \"Layer {n}\" }}"))
        .collect();
    let data: String = columns
        .iter()
        .map(|(n, v)| format!("{n} = [{v}]\n"))
        .collect();
    format!(
        "[figure]\ntitle = \"Stalls\"\nalt = \"Stalls.\"\n\n[chart.c]\nkind = \"area\"\nstack = \
         true\nx = \"t\"\n{keys}\nseries = [{}]\n[chart.c.data]\nt = [{}]\n{data}",
        series.join(", "),
        t.join(", ")
    )
}

fn report_in(source: &str, theme: &str) -> (bool, String) {
    let options = Options {
        theme,
        want: Want::ReportOnly,
        geometry: false,
    };
    let outcome = run("c.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    (outcome.report.ok(), json)
}

fn passes(source: &str) -> String {
    let (ok, json) = report_in(source, "");
    assert!(ok, "{json}");
    json
}

fn refused(source: &str, code: &str, said: &str) {
    let (ok, json) = report_in(source, "");
    assert!(
        !ok && json.contains(&format!("\"code\": \"{code}\"")),
        "{json}"
    );
    assert!(json.contains(said), "{json}");
}

fn placed(source: &str) -> Placed {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = figure.charts().standalone().expect("a chart");
    tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed")
}

/// The layers, from the lowest: the upper edge and the lower.
fn layers(placed: &Placed) -> Vec<(Vec<Point>, Vec<Point>)> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Area { upper, lower, .. } => Some((upper.clone(), lower.clone())),
        _ => None,
    })
    .collect()
}

fn name(placed: &Placed, layer: usize) -> Rect {
    let part = ChartPart::SeriesName(layer);
    let count = placed.scene().items.len();
    let n = (0..count)
        .find(|&n| matches!(placed.items().get(n), Some(ItemRef::Chart(_, p)) if *p == part))
        .expect("a name");
    placed.scene().items[n].rect
}

/// The height of an edge at `x`.
fn height(edge: &[Point], x: i32) -> f64 {
    let pair = edge
        .windows(2)
        .find(|p| p[0].x <= x && x <= p[1].x)
        .expect("on it");
    let part = f64::from(x - pair[0].x) / f64::from(pair[1].x - pair[0].x);
    f64::from(pair[0].y) + part * f64::from(pair[1].y - pair[0].y)
}

const SIX: [&str; 6] = [
    "8, 9, 8, 10, 9, 8",
    "6, 7, 9, 8, 7, 6",
    "9, 2, 8, 1, 2, 9",
    "1, 1, 1, 1, 1, 1",
    "0, 0, 2, 4, 2, 0",
    "5, 6, 7, 8, 7, 6",
];

#[test]
fn every_top_is_where_the_exact_sum_puts_it() {
    let placed = placed(&figure("", &SIX));
    let layers = layers(&placed);
    assert_eq!(layers.len(), 6);
    let zero = layers[0].1[0].y;
    // The units of a value, from the first layer: 8 at the first row.
    let unit = f64::from(zero - layers[0].0[0].y) / 8.0;
    let mut sums = [0.0; 6];
    for (n, ((upper, lower), values)) in layers.iter().zip(SIX).enumerate() {
        for (row, value) in values.split(", ").enumerate() {
            let under = f64::from(zero) - sums[row] * unit;
            sums[row] += value.parse::<f64>().expect("a number");
            let top = f64::from(zero) - sums[row] * unit;
            assert!((f64::from(upper[row].y) - top).abs() <= 2.0, "{n} {row}");
            // The hairline is from the foot, and leaves a unit of a layer that has one.
            let seam = under - f64::from(lower[row].y);
            let most = (under - top - 1024.0).clamp(0.0, 2048.0);
            let wanted = if n == 0 { 0.0 } else { most };
            assert!(
                (seam - wanted).abs() <= 3.0,
                "{n} {row}: {seam} for {wanted}"
            );
        }
    }
}

/// Which of the names stand in their own layers is tested here only: the kernel knows that a
/// name crosses no edge, not between which it is.
#[test]
fn a_name_is_in_its_own_layer_or_at_the_right_as_the_report_says() {
    let source = figure("", &SIX);
    let placed = placed(&source);
    let layers = layers(&placed);
    let mut right = Vec::new();
    for (n, (upper, lower)) in layers.iter().enumerate() {
        let name = name(&placed, n);
        if name.x0 > upper[5].x {
            right.push(["a", "b", "c", "d", "e", "f"][n]);
            continue;
        }
        for x in (name.x0..=name.x1).step_by(512) {
            assert!(height(upper, x) < f64::from(name.y0), "layer {n}");
            assert!(f64::from(name.y1) < height(lower, x), "layer {n}");
        }
    }
    assert!(right.contains(&"d") && right.len() < 4, "{right:?}");
    let report: serde_json::Value = serde_json::from_str(&passes(&source)).expect("JSON");
    assert_eq!(
        report["charts"][0]["named_at_right"],
        serde_json::json!(right)
    );
    let roomy = passes(&figure("", &["9, 9", "9, 9"]));
    assert!(!roomy.contains("named_at_right"), "{roomy}");
}

#[test]
fn no_gridline_is_drawn_behind_the_stack() {
    let placed = placed(&figure("", &SIX));
    let layers = layers(&placed);
    let top = &layers[5].0;
    let mut cut = 0;
    for op in &placed.drawing().ops {
        let OpKind::Rule { from, to, .. } = &op.kind else {
            continue;
        };
        if from.y != to.y || from.y == layers[0].1[0].y {
            continue;
        }
        cut += u32::from(from.x > top[0].x || to.x < top[5].x);
        for x in (from.x..=to.x).step_by(512) {
            assert!(height(top, x) > f64::from(from.y), "at {x}");
        }
    }
    assert!(cut > 0, "one is cut where the stack rises through it");
}

#[test]
fn a_level_over_a_stack_is_named_off_it() {
    let source = figure(
        "lines = [{ y = 25, label = \"Room for {y}\" }]",
        &["20, 20", "20, 20"],
    );
    passes(&source);
    let placed = placed(&source);
    let part = ChartPart::Line(0);
    let n = (0..placed.scene().items.len())
        .find(|&n| matches!(placed.items().get(n), Some(ItemRef::Chart(_, p)) if *p == part));
    let name = placed.scene().items[n.expect("its name")].rect;
    assert!(name.x0 > layers(&placed)[0].0[1].x);
}

#[test]
fn what_cannot_be_stacked_is_refused_where_it_is() {
    refused(
        &figure("", &["5, nan, 5", "1, 2, 3"]),
        "S021",
        "write 0 if there was none",
    );
    refused(
        &figure("", &["5, nan, 5", "1, 2, 3"]),
        "S021",
        "Row 2 of column `a`",
    );
    refused(
        &figure("", &["5, 5, 5", "1, 2, -3"]),
        "S021",
        "is below zero",
    );
    refused(&figure("", &["5", "1"]), "S013", "runs from row to row");
    let marked = "marks = [{ x = \"max\", series = \"a\", label = \"Top\" }]";
    refused(
        &figure(marked, &["5, 6", "1, 2"]),
        "S013",
        "a stack has no marks",
    );
    refused(
        &figure("bands = [{ y = [1, 2] }]", &["5, 6", "1, 2"]),
        "S013",
        "would hide a band",
    );
    refused(
        &figure("y = { from = 2 }", &["5, 6", "1, 2"]),
        "G015",
        "leaves zero out",
    );
    refused(
        &figure("y = { scale = \"log\" }", &["5, 6", "1, 2"]),
        "G015",
        "log scale",
    );
    // Neither layer reaches 7; their sum does.
    let cut = figure("y = { to = 7 }", &["5, 6", "1, 2"]);
    refused(&cut, "G014", "the greatest is 8 (the stack at row 2)");
    refused(&cut, "G014", "Widen chart.c.y.to to 8");
}

#[test]
fn a_total_among_its_parts_is_counted_twice() {
    let total = ["5, 6.1, 7", "3, 4.2, 5", "8, 10.3, 12"];
    let warned = |source: &str| passes(source).contains("\"W019\",\n      \"slug\"");
    assert!(warned(&figure("", &total)));
    let bars = figure("", &total).replace("\"area\"", "\"bar\"");
    assert!(warned(&bars), "bars pile up too");
    let side = bars.replace("stack = true\n", "");
    assert!(!warned(&side), "bars side by side do not");
    for fine in [
        &["5, 6, 7", "3, 4, 5", "8, 10, 13"][..],
        // Off by the least there is.
        &["0.1, 6, 7", "0.2, 4, 5", "0.300000000001, 10, 12"],
        &["5, 6, 7", "5, 6, 7"],
        &["5, 6, 7", "0, 0, 0", "5, 6, 7"],
        &["0, 0, 0", "0, 0, 0", "0, 0, 0"],
        &["5, 6, 7", "0, 0, 0", "0, 0, 0"],
    ] {
        assert!(!warned(&figure("", fine)), "{fine:?}");
    }
}

/// Every name reads on its layer, and hues that Tympan gives are never too alike.
#[test]
fn eight_layers_pass_in_both_themes() {
    let source = figure("", &["9, 9"; 8]);
    for theme in ["light", "dark"] {
        let (ok, json) = report_in(&source, theme);
        assert!(ok && json.contains("\"warning\": 0"), "{theme}: {json}");
    }
}

/// Two stated colours that look alike confuse only where they touch.
#[test]
fn alike_colours_warn_in_layers_that_touch() {
    let of = |colours: [&str; 3]| {
        let source = figure("", &["9, 9", "9, 9", "9, 9"]);
        ["a", "b", "c"]
            .iter()
            .zip(colours)
            .fold(source, |s, (n, c)| {
                s.replace(
                    &format!("label = \"Layer {n}\""),
                    &format!("label = \"Layer {n}\", color = \"{c}\""),
                )
            })
    };
    assert!(passes(&of(["cyan", "slate", "red"])).contains("\"W008\",\n      \"slug\""));
    assert!(!passes(&of(["cyan", "red", "slate"])).contains("\"W008\",\n      \"slug\""));
}

#[test]
fn more_rows_than_pixels_are_said() {
    let many = vec!["5"; 2000].join(", ");
    let json = passes(&figure("", &[&many, &many]));
    assert!(json.contains("\"W009\",\n      \"slug\""), "{json}");
}
