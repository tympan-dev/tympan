//! A chart from source to report and drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Want, run};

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
        scale: 2,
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
    let png = |scale| Want::Png { width: None, scale };
    golden("light.png", "light", png(1));
    golden("light@2x.png", "light", png(2));
    golden("dark.png", "dark", png(1));
    golden("dark@2x.png", "dark", png(2));
}

#[test]
fn a_value_that_is_not_a_number_is_refused_by_row() {
    let source = figure("").replace("south = [90, 95,", "south = [90, \"many\",");
    let (ok, json, drawn) = report(&source, Want::Svg);
    assert!(!ok && !drawn && json.contains("\"S021\""), "{json}");
    assert!(json.contains("Row 2 of column `south`"), "{json}");
}

#[test]
fn a_chart_too_small_for_its_labels_is_not_ok() {
    let (ok, json, drawn) = report(&figure("size = [130, 70]"), Want::Svg);
    assert!(!ok && !drawn && json.contains("\"G013\""), "{json}");
}
