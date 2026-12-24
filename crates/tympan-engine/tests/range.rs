//! Ranges between two columns, `bands = [{ y = ["low", "high"] }]`, from source to drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Want, run};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;

/// A line of `v` with a range from `lo` to `hi`, and `keys` on the chart.
fn figure(keys: &str, band: &str, [v, lo, hi]: [&str; 3]) -> String {
    let t: Vec<String> = (1..=v.split(',').count()).map(|n| n.to_string()).collect();
    format!(
        "[figure]\ntitle = \"Frost\"\nalt = \"Frost.\"\n\n[chart.c]\nx = \"t\"\n{keys}\nseries = \
         [{{ column = \"v\" }}]\nbands = [{{ y = [\"lo\", \"hi\"]{band} }}]\n[chart.c.data]\nt = \
         [{}]\nv = [{v}]\nlo = [{lo}]\nhi = [{hi}]\n",
        t.join(", ")
    )
}

const V: &str = "3, 4, 4, 5, 6, 5, 4, 4";
const NAMED: &str = ", label = \"Usual\"";

fn report(source: &str, theme: &str) -> (bool, String) {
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

fn refused(source: &str, code: &str, said: &str) {
    let (ok, json) = report(source, "");
    assert!(
        !ok && json.contains(&format!("\"code\": \"{code}\"")),
        "{json}"
    );
    assert!(json.contains(said), "{json}");
}

fn placed(source: &str) -> Placed {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.fonts);
    let chart = figure.chart().expect("a chart");
    tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed")
}

fn areas(ops: &[Op]) -> Vec<(&[Point], &[Point])> {
    let area = |op: &'_ Op| matches!(op.kind, OpKind::Area { .. });
    ops.iter()
        .filter(|op| area(op))
        .filter_map(|op| match &op.kind {
            OpKind::Area { upper, lower, .. } => Some((upper.as_slice(), lower.as_slice())),
            _ => None,
        })
        .collect()
}

fn rect(placed: &Placed, part: ChartPart) -> tympan_kernel::Rect {
    let named =
        |n: &usize| matches!(placed.items().get(*n), Some(ItemRef::Chart(_, p)) if *p == part);
    let n = (0..placed.scene().items.len())
        .find(named)
        .expect("a label");
    placed.scene().items[n].rect
}

#[test]
fn the_axis_holds_both_ends_of_a_range() {
    let source = figure("", NAMED, ["5, 5, 5", "-7, 1, 2", "8, 31, 9"]);
    let placed = placed(&source);
    let axis = placed.axis();
    assert_eq!(
        (axis[0].as_str(), axis[axis.len() - 1].as_str()),
        ("−10", "40")
    );
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}

#[test]
fn a_stated_end_that_would_cut_a_range_is_refused_and_widened() {
    let source = figure("y = { to = 8 }", NAMED, ["5, 5, 5", "1, 1, 2", "8, 31, 9"]);
    refused(&source, "G014", "the greatest is 31 (hi, row 2)");
    refused(&source, "G014", "Widen chart.c.y.to to");
    let log = figure("y = { scale = \"log\" }", NAMED, ["5, 5", "0, 1", "8, 9"]);
    refused(&log, "G014", "lo at 1 is 0");
}

/// A hole parts the range, a row alone is an upright line, and a range may end early. The line
/// it lies under runs on through all of it.
#[test]
fn a_range_with_a_hole_and_an_early_end() {
    let source = figure(
        "",
        NAMED,
        [
            V,
            "0, 1, nan, 3, 3, nan, 2, nan",
            "6, 7, nan, 8, 9, nan, 8, nan",
        ],
    );
    let placed = placed(&source);
    let ops = &placed.drawing().ops;
    let line = ops.iter().find_map(|op| match &op.kind {
        OpKind::Line { points, .. } if points.len() == 8 => Some(points),
        _ => None,
    });
    let x: Vec<i32> = line
        .expect("an unbroken line")
        .iter()
        .map(|p| p.x)
        .collect();
    let areas = areas(ops);
    let rows: Vec<Vec<i32>> = areas
        .iter()
        .map(|(upper, lower)| {
            assert!(
                upper
                    .iter()
                    .zip(*lower)
                    .all(|(a, b)| a.x == b.x && a.y < b.y)
            );
            upper.iter().map(|p| p.x).collect()
        })
        .collect();
    assert_eq!(rows, [vec![x[0], x[1]], vec![x[3], x[4]]]);
    let alone = ops.iter().any(|op| {
        matches!(&op.kind, OpKind::Line { points, .. }
            if points.len() == 2 && points.iter().all(|p| p.x == x[6]) && points[0].y < points[1].y)
    });
    assert!(alone, "the seventh row has both ends and no neighbour");
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}

#[test]
fn a_name_stands_in_its_range_and_the_gridlines_give_way() {
    let placed = placed(&figure(
        "",
        NAMED,
        [V, "0, 0, 0, 0, 0, 0, 0, 0", "9, 9, 9, 9, 9, 9, 9, 9"],
    ));
    let name = rect(&placed, ChartPart::Band(0));
    let ops = &placed.drawing().ops;
    let (upper, lower) = areas(ops)[0];
    assert!(upper[0].x < name.x0 && name.x1 < upper[7].x);
    assert!(upper[0].y < name.y0 && name.y1 < lower[0].y);
    for op in ops {
        if let OpKind::Rule { from, to, .. } = &op.kind {
            let beside = to.x < name.x0 || name.x1 < from.x || to.y < name.y0 || name.y1 < from.y;
            assert!(beside, "a line runs through the name");
        }
    }
}

#[test]
fn a_name_with_no_room_inside_stands_at_the_right() {
    let source = figure(
        "",
        ", label = \"The usual range\"",
        [
            V,
            "2.9, 3.9, 3.9, 4.9, 5.9, 4.9, 3.9, 3.9",
            "3.1, 4.1, 4.1, 5.1, 6.1, 5.1, 4.1, 4.1",
        ],
    );
    let placed = placed(&source);
    let end = areas(&placed.drawing().ops)[0].0[7].x;
    assert!(rect(&placed, ChartPart::Band(0)).x0 > end);
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}

#[test]
fn a_range_that_cannot_be_drawn_is_refused_at_its_row() {
    let bad = figure("", "", ["5, 5, 5", "1, 6, 2", "8, 4, 9"]);
    refused(&bad, "S021", "Row 2 in the inline data");
    refused(&bad, "S021", "is above its high end");
    let never = figure("", "", ["5, 5", "1, nan", "nan, 4"]);
    refused(&never, "S021", "has both");
    let good = figure("", NAMED, ["5, 5", "1, 1", "8, 9"]);
    refused(&good.replace("\"hi\"]", "\"high\"]"), "S022", "high");
    refused(&good.replace("\"hi\"]", "9]"), "S021", "lo");
    let moved = good.replace(
        "label = \"Usual\"",
        "label = \"Usual\", label_offset = [0, 9]",
    );
    refused(&moved, "S013", "is not moved");
    refused(&good.replace("Usual", "Usual {y}"), "S013", "no one {y}");
    refused(
        &good.replace("x = \"t\"", "x = \"t\"\nkind = \"bar\""),
        "S013",
        "in a line chart",
    );
    refused(
        &good.replace("x = \"t\"", "x = \"t\"\nkind = \"area\""),
        "S013",
        "in a line chart",
    );
    refused(
        &good.replace("x = \"t\"", "x = \"t\"\npanels = true"),
        "S013",
        "in a line chart",
    );
}

/// Two ranges may meet, and may not lie over one another at a row or change places between two.
#[test]
fn ranges_that_would_hide_one_another_are_refused() {
    let two = |other: &str| {
        let (low, high) = other.split_once('/').expect("two");
        figure("", "", ["5, 5, 5", "1, 1, 1", "4, 4, 4"])
            .replace("\"hi\"] }]", "\"hi\"] }, { y = [\"a\", \"b\"] }]")
            + &format!("a = [{low}]\nb = [{high}]\n")
    };
    refused(&two("3, 5, 5/6, 6, 6"), "S013", "would hide the other");
    refused(&two("5, 0, 0/6, 1, 1"), "S013", "would hide the other");
    for fine in ["4, 5, 4/6, 6, 6", "5, nan, 0/6, nan, 1"] {
        let (ok, json) = report(&two(fine), "");
        assert!(ok, "{json}");
    }
}

#[test]
fn numbers_in_quotes_are_still_a_band() {
    let source = figure("", NAMED, ["5, 5", "1, 1", "8, 9"]);
    let source = source.replace("[\"lo\", \"hi\"]", "[\"1\", \"2\"]");
    assert!(areas(&placed(&source).drawing().ops).is_empty());
}

#[test]
fn a_name_on_its_range_reads_in_every_hue_and_theme() {
    for theme in ["light", "dark"] {
        for hue in tympan_kit::builtin(theme).expect("a kit").colors.keys() {
            let band = format!(", label = \"Usual\", color = \"{}\"", hue.as_str());
            let source = figure("", &band, ["5, 5", "1, 1", "90, 90"]);
            let (ok, json) = report(&source, theme);
            assert!(ok && !json.contains("\"W002\""), "{theme}: {json}");
        }
    }
}

/// A thin range that ends early, over a line that runs level from there on.
const EARLY: [&str; 3] = [
    "3, 4, 4, 5, 6, 5, 4, 4, 4, 3",
    "2.9, 3.9, 3.9, 4.9, 5.9, 4.9, 3.9, nan, nan, nan",
    "3.1, 4.1, 4.1, 5.1, 6.1, 5.1, 4.1, nan, nan, nan",
];

/// The name has no room in the range, and a leader from its end to the right would lie on the
/// line: the name stands beside the range and has none.
#[test]
fn a_thin_range_that_ends_early_is_named_without_a_leader_along_the_line() {
    let source = figure("", ", label = \"The usual range\"", EARLY);
    let placed = placed(&source);
    let leaders = placed
        .drawing()
        .ops
        .iter()
        .filter(|op| matches!(&op.kind, OpKind::Line { width: 1024, .. }));
    assert_eq!(leaders.count(), 0);
    let (upper, lower) = areas(&placed.drawing().ops)[0];
    let name = rect(&placed, ChartPart::Band(0));
    let near = |p: &Point| {
        let past = |v: i32, low: i32, high: i32| (low - v).max(v - high).max(0);
        past(p.x, name.x0, name.x1) < 16 * 1024 && past(p.y, name.y0, name.y1) < 24 * 1024
    };
    assert!(
        upper.iter().chain(lower).any(near),
        "{name:?} is by no point of the range"
    );
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}
