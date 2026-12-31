//! The accent tint of a band, the rule where it starts, and the source line of a chart (#492).

use tympan_engine::{Options, Want, run};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;

fn placed(source: &str, kit: &Kit) -> Placed {
    let figure = tympan_source::parse("t.toml", source.as_bytes()).expect("parses");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    if let Some(timeline) = figure.timeline() {
        return tympan_chart::place_timeline(&figure, timeline, kit, &fonts).expect("placed");
    }
    let chart = figure.charts().standalone().expect("a chart");
    tympan_chart::place(&figure, chart, kit, &fonts).expect("placed")
}

fn chart(keys: &str) -> String {
    format!(
        "[figure]\ntitle = \"Loans\"\nalt = \"Loans.\"\n\n[chart.c]\nx = \"t\"\n{keys}\n\
         series = [{{ column = \"v\" }}]\n[chart.c.data]\nt = [1, 2, 3, 4, 5, 6]\n\
         v = [3, 5, 4, 8, 6, 7]\n"
    )
}

/// The upright rules in the colour of the accent's line.
fn starts(placed: &Placed, kit: &Kit, level: bool) -> usize {
    let accent = blue(kit);
    let rule = |op: &&Op| {
        matches!(&op.kind, OpKind::Rule { from, to, color, .. }
            if *color == accent && (from.y == to.y) == level)
    };
    placed.drawing().ops.iter().filter(rule).count()
}

fn blue(kit: &Kit) -> tympan_model::kit::Rgb8 {
    let found = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "blue");
    found.expect("blue").1.line
}

#[test]
fn a_band_is_a_light_tint_of_the_accent_with_a_rule_where_it_starts() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        let paper = kit.palette.paper;
        let spanned = placed(&chart("bands = [{ x = [3, 6], label = \"Trial\" }]"), &kit);
        let fill = spanned.drawing().ops.iter().find_map(|op| match &op.kind {
            OpKind::Polygon { fill, .. } => Some(*fill),
            _ => None,
        });
        let fill = fill.expect("a tint");
        // Bluer than it is red, and near the paper.
        let cast = |c: tympan_model::kit::Rgb8| i32::from(c.b) - i32::from(c.r);
        assert!(cast(fill) > cast(paper), "{theme}: {fill:?}");
        assert!(fill.r.abs_diff(paper.r) <= 32, "{theme}: {fill:?}");
        assert_eq!(starts(&spanned, &kit, false), 1, "{theme}");

        // One that starts with the data starts at the plot's own edge.
        let from_the_start = placed(&chart("bands = [{ x = [1, 3] }]"), &kit);
        assert_eq!(starts(&from_the_start, &kit, false), 0, "{theme}");

        // Lying bars start a span from above.
        let lying =
            chart("kind = \"bar\"\nhorizontal = true\nbands = [{ x = [3, 5], label = \"Trial\" }]")
                .replace(
                    "series = [{ column = \"v\" }]",
                    "series = [{ column = \"v\", color = \"jade\" }]",
                );
        assert!(starts(&placed(&lying, &kit), &kit, true) >= 1, "{theme}");
    }
}

#[test]
fn gridlines_over_the_tint_are_still_seen() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        let drawn = placed(&chart("bands = [{ x = [3, 6] }]"), &kit);
        let ops = &drawn.drawing().ops;
        let (tint, points) = ops
            .iter()
            .find_map(|op| match &op.kind {
                OpKind::Polygon { fill, points } => Some((*fill, points)),
                _ => None,
            })
            .expect("a tint");
        let (left, right) = (
            points.iter().map(|p| p.x).min().unwrap_or(0),
            points.iter().map(|p| p.x).max().unwrap_or(0),
        );
        let over: Vec<_> = ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Rule {
                    from, to, color, ..
                } if from.y == to.y && from.x >= left && to.x <= right => Some(*color),
                _ => None,
            })
            .collect();
        assert!(!over.is_empty(), "{theme}");
        // A step away from the tint, as far as a gridline is from the paper.
        let step = |a: u8, b: u8| a.abs_diff(b);
        assert!(
            over.iter().all(|&c| step(c.r, tint.r) >= 10),
            "{theme}: {over:?} on {tint:?}"
        );
    }
}

const SOURCE: &str = "source = \"Source: the loan ledger, invented.\"";

fn sourced() -> Vec<(&'static str, String)> {
    let head = "[figure]\ntitle = \"Loans\"\nalt = \"Loans.\"\n\n[chart.c]\n";
    vec![
        ("line", chart(SOURCE)),
        ("area", chart(&format!("kind = \"area\"\n{SOURCE}"))),
        ("bar", chart(&format!("kind = \"bar\"\n{SOURCE}"))),
        ("scatter", chart(&format!("kind = \"scatter\"\n{SOURCE}"))),
        ("panels", chart(&format!("panels = true\n{SOURCE}"))),
        (
            "heatmap",
            format!(
                "{head}kind = \"heatmap\"\n{SOURCE}\nx = \"hour\"\ny = \"day\"\n\
                 value = \"n\"\n[chart.c.data]\nhour = [\"9\", \"10\"]\n\
                 day = [\"Mon\", \"Mon\"]\nn = [1, 2]\n"
            ),
        ),
        (
            "waffle",
            format!(
                "{head}kind = \"waffle\"\n{SOURCE}\n\
                 parts = [{{ label = \"Lent\", count = 60 }}, {{ label = \"In\", count = 40 }}]\n"
            ),
        ),
        (
            "timeline",
            format!(
                "{head}kind = \"timeline\"\n{SOURCE}\nlanes = [\"Desk\"]\n\
                 spans = [{{ lane = \"Desk\", label = \"Open\", from = \"2026-03-01\", \
                 to = \"2026-03-20\" }}]\n"
            ),
        ),
        (
            "in a diagram",
            format!(
                "[figure]\ntitle = \"Loans\"\nalt = \"Loans.\"\nareas = \"desk c\"\n\n\
                 [box.desk]\nlabel = \"Desk\"\n\n[chart.c]\nx = \"t\"\n{SOURCE}\n\
                 series = [{{ column = \"v\" }}]\n[chart.c.data]\nt = [1, 2, 3]\n\
                 v = [3, 5, 4]\n\n[[edge]]\nfrom = \"desk\"\nto = \"c\"\n"
            ),
        ),
    ]
}

#[test]
fn every_chart_takes_a_source_line_and_passes_in_both_themes() {
    for (name, source) in sourced() {
        for theme in ["light", "dark"] {
            let options = Options {
                theme,
                want: Want::Svg,
                geometry: true,
            };
            let outcome = run("t.toml", source.as_bytes(), None, &options);
            let report = serde_json::to_string(&outcome.report).expect("a report");
            assert!(outcome.report.ok(), "{name}, {theme}: {report}");
            assert!(report.contains("c.source"), "{name}, {theme}: {report}");
        }
    }
}

#[test]
fn a_source_line_stands_under_everything_else() {
    let kit = tympan_kit::builtin("light").expect("a kit");
    for (name, source) in sourced().into_iter().take(8) {
        let drawn = placed(&source, &kit);
        let items = drawn.items().iter().zip(&drawn.scene().items);
        let (line, others): (Vec<_>, Vec<_>) = items
            .skip(1)
            .partition(|(item, _)| matches!(item, ItemRef::Chart(_, ChartPart::Source)));
        let top = line.first().expect("the line").1.rect.y0;
        assert!(others.iter().all(|(_, i)| i.rect.y1 <= top), "{name}");
    }
}
