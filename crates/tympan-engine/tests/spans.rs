//! Bands over a span of x.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Want, run};

fn line(bands: &str) -> String {
    format!(
        "[figure]\ntitle = \"Mill\"\nalt = \"Pond height.\"\n\n[chart.c]\nx = \"hour\"\ny = \
         {{ from = 0 }}\nseries = [{{ column = \"pond\" }}]\nbands = [{bands}]\n\n\
         [chart.c.data]\nhour = [1, 2, 3, 4, 5]\npond = [5, 5, 4, 3, 3]\n"
    )
}

fn bar(bands: &str) -> String {
    format!(
        "[figure]\ntitle = \"Loaves\"\nalt = \"Loaves by month.\"\n\n[chart.c]\nkind = \
         \"bar\"\nx = \"m\"\nseries = [{{ column = \"n\" }}]\nbands = [{bands}]\n\n\
         [chart.c.data]\nm = [\"Jan\", \"Feb\", \"Mar\", \"Apr\"]\nn = [3, 4, 5, 6]\n"
    )
}

fn report(source: &str) -> (bool, String) {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("spans.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    (outcome.report.ok(), json)
}

/// The names of the bands the drawing writes.
fn named(source: &str) -> Vec<String> {
    let figure = tympan_source::parse("c.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let chart = figure.charts().standalone().expect("a chart");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    placed
        .scene()
        .items
        .iter()
        .enumerate()
        .filter_map(|(n, _)| placed.items().get(n).map(ToString::to_string))
        .filter(|id| id.contains(".band["))
        .collect()
}

#[test]
fn spans_of_x_are_drawn_and_one_label_is_written_once() {
    let twice = "{ x = [1, 2], label = \"Grinding\" }, { x = [3, 5], label = \"Grinding\" }";
    let (ok, json) = report(&line(twice));
    assert!(ok, "{json}");
    assert_eq!(named(&line(twice)), ["c.band[1].label"]);
    let beside = "{ x = [\"Feb\", \"Mar\"], label = \"Mending\" }, { x = [\"Apr\", \"Apr\"] }";
    let lying = bar(beside).replace("kind = \"bar\"", "kind = \"bar\"\nhorizontal = true");
    for source in [bar(beside), lying] {
        let (ok, json) = report(&source);
        assert!(ok, "{json}");
        assert_eq!(named(&source), ["c.band[0].label"]);
    }
}

#[test]
fn a_span_that_cannot_be_drawn_is_refused() {
    let cases = [
        (line("{ x = [4, 6] }"), "S021"),
        (line("{ x = [3, 3] }"), "S013"),
        (line("{ x = [1, 3] }, { x = [2, 4] }"), "S013"),
        (line("{ x = [1, 3], y = [1, 2] }"), "S013"),
        (bar("{ x = [\"Feb\", \"June\"] }"), "S021"),
        (bar("{ x = [\"Mar\", \"Feb\"] }"), "S013"),
        (
            bar("{ x = [\"Jan\", \"Feb\"] }, { x = [\"Feb\", \"Mar\"] }"),
            "S013",
        ),
    ];
    for (source, code) in cases {
        let (ok, json) = report(&source);
        assert!(
            !ok && json.contains(&format!("\"code\": \"{code}\"")),
            "{source}\n{json}"
        );
    }
    // Spans of a line may meet at a point.
    let (ok, json) = report(&line("{ x = [1, 3] }, { x = [3, 4] }"));
    assert!(ok, "{json}");
}

/// Two series over five hours; `pond` is drawn over `sea`.
fn two(pond: &str) -> String {
    format!(
        "[figure]\ntitle = \"Tide\"\nalt = \"Sea and pond.\"\n\n[chart.c]\nx = \"hour\"\ny = \
         {{ from = 0 }}\nseries = [{{ column = \"sea\", color = \"blue\" }}, {{ column = \
         \"pond\", color = \"jade\" }}]\n\n[chart.c.data]\nhour = [1, 2, 3, 4, 5]\nsea = [1, 2, \
         3, 4, 5]\npond = [{pond}]\n"
    )
}

#[test]
fn a_series_under_another_for_most_of_its_length_is_a_warning() {
    // Three steps of four, all four, and a gap that leaves the covered one in the open.
    for pond in ["1, 2, 3, 4, 7", "1, 2, 3, 4, 5"] {
        let (ok, json) = report(&two(pond));
        assert!(ok && json.contains("\"code\": \"W010\""), "{pond}\n{json}");
        assert!(
            json.contains("c.series[0] lies under c.series[1]"),
            "{json}"
        );
    }
    // Half is an ordinary stretch.
    for pond in ["1, 2, 3, 6, 7", "3, 4, 5, 6, 7", "1, 2, nan, 4, 5"] {
        let (ok, json) = report(&two(pond));
        assert!(ok && !json.contains("\"code\": \"W010\""), "{pond}\n{json}");
    }
}

/// The left and right of an item of a chart of twenty rows with a span and the keys
/// given, in scene units.
fn across(keys: &str, id: &str) -> (f64, f64) {
    let t: Vec<String> = (0..20).map(|n| n.to_string()).collect();
    let v: Vec<&str> = (0..20)
        .map(|n| if n % 2 == 0 { "8" } else { "9" })
        .collect();
    let source = format!(
        "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = \"t\"\nseries = [{{ column = \
         \"v\", end_label = false }}]\ny = {{ from = 0, to = 10 }}\n{keys}\n[chart.c.data]\nt = \
         [{}]\nv = [{}]\n",
        t.join(", "),
        v.join(", ")
    );
    let options = tympan_engine::Options {
        theme: "",
        want: tympan_engine::Want::ReportOnly,
        geometry: true,
    };
    let outcome = tympan_engine::run("c.toml", source.as_bytes(), None, &options);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    let item = json.split_once(&format!("\"{id}\"")).expect("the item").1;
    let number = |key: &str| {
        let after = item
            .split_once(&format!("\"{key}\": "))
            .expect("a number")
            .1;
        let written = after.split([',', '\n']).next().expect("a value").trim();
        written.parse::<f64>().expect("a number")
    };
    (number("x"), number("x") + number("width"))
}

#[test]
fn a_name_keeps_to_one_side_of_a_spans_edge_where_it_can() {
    let level = "lines = [{ y = 4, label = \"A rather long name of a level\" }]";
    let plain = across(level, "c.line[0].label");
    let span = "bands = [{ x = [0, 4], label = \"S\" }]";
    let beside = across(&format!("{level}\n{span}"), "c.line[0].label");
    // The end of the span is inside where the name stands without it.
    let edge = across(&format!("{level}\n{span}"), "c.x[2]");
    let edge = f64::midpoint(edge.0, edge.1);
    assert!(plain.0 < edge && edge < plain.1, "{plain:?} {edge}");
    assert!(beside.1 <= edge || edge <= beside.0, "{beside:?} {edge}");
}
