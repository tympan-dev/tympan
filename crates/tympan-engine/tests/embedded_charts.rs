//! Charts inside a diagram and several charts in one figure (`#232`, `#91`).

#[path = "report_schema_support/mod.rs"]
mod report_schema_support;

use std::path::PathBuf;
use tympan_model::scale::Scale;

use serde_json::Value;
use tympan_engine::{
    Bare, Before, Code, Comparison, Options, Reading, Want, report, run, run_against, run_drawing,
};
use tympan_model::chart::NoData;
use tympan_model::drawing::OpKind;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(source: &str, want: Want) -> tympan_engine::Outcome {
    run(
        "figure.toml",
        source.as_bytes(),
        None,
        &Options {
            theme: "light",
            want,
            geometry: true,
        },
    )
}

fn assert_valid_report(outcome: &tympan_engine::Outcome) -> Value {
    let bytes = report::encode(&outcome.report);
    let json = std::str::from_utf8(&bytes).expect("utf-8");
    assert_eq!(report_schema_support::validate(json), Ok(()), "{json}");
    serde_json::from_str(json).expect("json")
}

#[test]
fn diagram_with_embedded_chart_passes_reports_chart_and_reading_and_matches_golden() {
    let source = std::fs::read_to_string(root().join("gallery/showcase/gauge-flow.toml"))
        .expect("gauge-flow.toml");
    for theme in ["light", "dark"] {
        let outcome = run(
            "gauge-flow.toml",
            source.as_bytes(),
            None,
            &Options {
                theme,
                want: Want::Svg,
                geometry: true,
            },
        );
        assert!(
            outcome.report.ok(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        let value = assert_valid_report(&outcome);
        let charts = value["charts"].as_array().expect("charts array");
        assert_eq!(charts.len(), 1);
        assert_eq!(charts[0]["id"], "level");
        assert_eq!(charts[0]["kind"], "line");
        assert_eq!(charts[0]["rows"], 7);

        let Some(Reading::Diagram(reading)) = outcome.report.content.reading.as_ref() else {
            panic!(
                "expected diagram reading, got {:?}",
                outcome.report.content.reading.as_ref()
            );
        };
        assert!(reading.charts.contains_key("level"));
        assert_eq!(reading.charts["level"].kind, "line");
        assert_eq!(reading.lines.len(), 3);

        // Deterministic output matches the committed showcase SVG.
        let svg = outcome.artifact.expect("svg");
        let committed =
            std::fs::read(root().join(format!("gallery/showcase/renders/gauge-flow.{theme}.svg")))
                .expect("committed svg");
        let unstamped: Vec<u8> = committed
            .split_inclusive(|&b| b == b'\n')
            .filter(|line| !line.starts_with(b"<metadata>tympan-digest:"))
            .flatten()
            .copied()
            .collect();
        assert_eq!(svg, unstamped, "gauge-flow.{theme}.svg matches golden");
    }
}

#[test]
fn two_charts_side_by_side_pass_and_report_both_charts() {
    let source = std::fs::read_to_string(root().join("gallery/showcase/twin-tides.toml"))
        .expect("twin-tides.toml");
    for theme in ["light", "dark"] {
        let outcome = run(
            "twin-tides.toml",
            source.as_bytes(),
            None,
            &Options {
                theme,
                want: Want::Png {
                    width: Some(830),
                    scale: Scale::ONE,
                    upscale: false,
                },
                geometry: false,
            },
        );
        assert!(
            outcome.report.ok(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        let value = assert_valid_report(&outcome);
        let charts = value["charts"].as_array().expect("charts array");
        assert_eq!(charts.len(), 2);
        assert_eq!(charts[0]["id"], "tide");
        assert_eq!(charts[0]["kind"], "line");
        assert_eq!(charts[1]["id"], "wind");
        assert_eq!(charts[1]["kind"], "bar");

        let Some(Reading::Diagram(reading)) = outcome.report.content.reading.as_ref() else {
            panic!("expected diagram reading");
        };
        assert_eq!(reading.rows, vec![vec!["tide", "wind"]]);
        assert_eq!(reading.charts.len(), 2);
    }
}

#[test]
fn embedded_chart_inside_container_passes_and_records_group_membership() {
    let source = include_str!("fixtures/embedded-chart-in-container.toml");
    let outcome = check(source, Want::Svg);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    assert_valid_report(&outcome);

    let Some(Reading::Diagram(reading)) = outcome.report.content.reading.as_ref() else {
        panic!("expected diagram reading");
    };
    assert_eq!(reading.groups.len(), 1);
    assert_eq!(reading.groups[0].id, "station");
    assert_eq!(reading.groups[0].children, vec!["pump", "flow"]);
    assert!(reading.charts.contains_key("flow"));

    // Plan carries parent = "station" and non-null in_parent on the chart step.
    let planned = check(source, Want::Plan);
    assert!(
        planned.report.ok(),
        "{:?}",
        planned.report.findings().diagnostics.as_slice()
    );
    let value = assert_valid_report(&planned);
    let steps = value["plan"]["steps"].as_array().expect("steps");
    let chart_step = steps
        .iter()
        .find(|s| s["draw"] == "chart")
        .expect("chart step");
    assert_eq!(chart_step["id"], "flow");
    assert_eq!(chart_step["parent"], "station");
    assert!(!chart_step["in_parent"].is_null());
}

#[test]
fn edge_label_colliding_with_embedded_chart_is_caught_and_refused() {
    let source = include_str!("fixtures/embedded-chart-collision.toml");
    let outcome = check(source, Want::Svg);
    assert!(!outcome.report.ok(), "collision must be refused");
    assert!(outcome.artifact.is_none(), "no artifact on failure");
    let codes: Vec<Code> = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .map(tympan_engine::Diagnostic::code)
        .collect();
    assert!(
        codes.contains(&Code::G005) || codes.contains(&Code::G013),
        "expected G005 or G013, got {codes:?}"
    );
}

#[test]
fn timeline_inside_diagram_is_refused_with_s003_explaining_clearance() {
    let source = include_str!("fixtures/embedded-chart-timeline-refused.toml");
    let outcome = check(source, Want::ReportOnly);
    assert!(!outcome.report.ok());
    let s003 = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S003)
        .expect("expected S003");
    assert!(
        s003.message.contains("timeline") && s003.message.contains("clearance"),
        "{}",
        s003.message
    );
}

#[test]
fn multiple_charts_without_areas_are_refused_naming_areas() {
    let source = include_str!("fixtures/embedded-charts-no-areas.toml");
    let outcome = check(source, Want::ReportOnly);
    assert!(!outcome.report.ok());
    let s004 = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S004)
        .expect("expected S004");
    assert!(
        s004.message.contains("areas"),
        "expected message mentioning areas, got: {}",
        s004.message
    );
}

#[test]
fn duplicate_box_and_chart_id_and_unplaced_chart_are_refused() {
    let dup = r#"[figure]
areas = "level"
[box.level]
label = "Box"
[chart.level]
x = "x"
series = [{ column = "y" }]
data = { x = [1, 2], y = [1, 2] }
"#;
    let out = check(dup, Want::ReportOnly);
    assert!(
        out.report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::S006),
        "{:?}",
        out.report.findings().diagnostics.as_slice()
    );

    let unplaced = r#"[figure]
areas = "sensor"
[box.sensor]
label = "Sensor"
[chart.level]
x = "x"
series = [{ column = "y" }]
data = { x = [1, 2], y = [1, 2] }
"#;
    let out = check(unplaced, Want::ReportOnly);
    let s010 = out
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S010)
        .expect("expected S010");
    assert_eq!(s010.subjects[0].path.as_deref(), Some("chart.level"));
}

#[test]
fn plan_emits_chart_picture_step_for_embedded_charts_and_still_refuses_standalone() {
    let source = std::fs::read_to_string(root().join("gallery/showcase/gauge-flow.toml"))
        .expect("gauge-flow.toml");
    let planned = run(
        "gauge-flow.toml",
        source.as_bytes(),
        None,
        &Options {
            theme: "light",
            want: Want::Plan,
            geometry: false,
        },
    );
    assert!(
        planned.report.ok(),
        "{:?}",
        planned.report.findings().diagnostics.as_slice()
    );
    let value = assert_valid_report(&planned);
    let plan = &value["plan"];
    let must_draw: Vec<&str> = plan["must_know"]["draw"]
        .as_array()
        .expect("draw")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(must_draw.contains(&"chart"), "{must_draw:?}");
    let steps = plan["steps"].as_array().expect("steps");
    let chart_step = steps
        .iter()
        .find(|s| s["draw"] == "chart")
        .expect("chart step");
    assert_eq!(chart_step["id"], "level");
    assert_eq!(chart_step["kind"], "line");
    assert!(chart_step["rect"]["width"].as_f64().unwrap() > 400.0);
    assert!(
        chart_step["command"]
            .as_str()
            .unwrap()
            .contains("tympan render gauge-flow.toml")
    );
    assert!(chart_step["svg"].as_str().unwrap().starts_with("<svg "));

    // Standalone chart stays refused with X004 (#327).
    let standalone = r#"[figure]
title = "Standalone"
[chart.c]
x = "x"
series = [{ column = "y" }]
data = { x = [1, 2, 3], y = [2, 5, 4] }
"#;
    let refused = check(standalone, Want::Plan);
    assert!(!refused.report.ok());
    assert!(
        refused
            .report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::X004)
    );
}

#[test]
fn check_before_compares_both_diagram_and_embedded_chart_changes() {
    let before = r#"[figure]
title = "Pump check"
areas = "sensor level"

[box.sensor]
label = "Sensor"

[chart.level]
subtitle = "Flow (m)"
size = [380, 220]
x = "hour"
y = { from = 0, to = 4, unit = "m" }
series = [{ column = "m", label = "Level", color = "blue", end_label = false }]
marks = [{ x = "max", label = "Peak {y}" }]

[chart.level.data]
hour = [1, 2, 3, 4]
m = [1.0, 2.2, 1.8, 1.5]

[[edge]]
from = "sensor"
to = "level"
label = "feed"
"#;

    // Self-compare has no changes.
    let same = run_against(
        "after.toml",
        before.as_bytes(),
        Before {
            name: "before.toml",
            source: Ok(before.as_bytes()),
        },
        None,
        &Options {
            theme: "light",
            want: Want::ReportOnly,
            geometry: false,
        },
    );
    assert!(same.report.ok());
    assert_valid_report(&same);
    match &same.report.edits.changes {
        Comparison::Made(changes) => {
            assert!(changes.same);
            assert!(changes.charts.is_empty());
        }
        other => panic!("expected Made, got {other:?}"),
    }

    // Edit both the diagram box label and the embedded chart's data.
    let after = before
        .replace("label = \"Sensor\"", "label = \"Weir sensor\"")
        .replace("m = [1.0, 2.2, 1.8, 1.5]", "m = [1.0, 3.4, 1.8, 1.5]");
    let diff = run_against(
        "after.toml",
        after.as_bytes(),
        Before {
            name: "before.toml",
            source: Ok(before.as_bytes()),
        },
        None,
        &Options {
            theme: "light",
            want: Want::ReportOnly,
            geometry: false,
        },
    );
    assert!(
        diff.report.ok(),
        "{:?}",
        diff.report.findings().diagnostics.as_slice()
    );
    assert_valid_report(&diff);
    let Comparison::Made(changes) = &diff.report.edits.changes else {
        panic!("expected Made changes");
    };
    assert!(!changes.same);
    assert!(
        changes.source.iter().any(|s| s.path == "box.sensor.label"),
        "{:?}",
        changes.source
    );
    let level = changes.charts.get("level").expect("chart 'level' changes");
    assert_eq!(level.values.len(), 1);
    assert_eq!(level.values[0].column, "m");
    assert_eq!(level.values[0].changed, 1);
    assert_eq!(level.marks.len(), 1);
}

#[test]
fn embedded_chart_with_diagram_key_line_swatch_and_cell_charts_pass_on_grid() {
    let source = r#"[figure]
title = "Bakehouse dashboard"
areas = """
oven   load
mix    budget
"""

[box.oven]
label = "Deck oven"
color = "orange"

[box.mix]
label = "Dough mixer"
color = "blue"

[chart.load]
kind = "heatmap"
subtitle = "Loaves by hour"
size = [320, 170]
x = "hour"
y = "day"
value = "loaves"
color = "orange"
steps = 4
values = true
data = [
  { day = "Mon", hour = "06:00", loaves = 18 },
  { day = "Mon", hour = "08:00", loaves = 42 },
  { day = "Tue", hour = "06:00", loaves = 24 },
  { day = "Tue", hour = "08:00", loaves = 51 },
]

[chart.budget]
kind = "waffle"
subtitle = "Flour share"
size = [260, 180]
rows = 5
columns = 10
parts = [
  { label = "Wheat", count = 34, color = "blue" },
  { label = "Rye", count = 16, color = "jade" },
]

[[edge]]
from = "mix"
to = "oven"
style = "dashed"
label = "prove"

[[edge]]
from = "oven"
to = "load"
label = "batch"

[[key]]
style = "dashed"
label = "Proofing transfer"
"#;
    let outcome = run(
        "dashboard.toml",
        source.as_bytes(),
        None,
        &Options {
            theme: "light",
            want: Want::Png {
                width: Some(830),
                scale: Scale::ONE,
                upscale: false,
            },
            geometry: true,
        },
    );
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let value = assert_valid_report(&outcome);
    let charts = value["charts"].as_array().expect("charts");
    assert_eq!(charts.len(), 2);
    assert_eq!(charts[0]["id"], "load");
    assert_eq!(charts[0]["kind"], "heatmap");
    assert_eq!(charts[1]["id"], "budget");
    assert_eq!(charts[1]["kind"], "waffle");
}

#[test]
fn allow_excuses_g013_on_embedded_chart() {
    let source = r#"[figure]
title = "Excused label in embedded chart"
areas = "sensor level"

[box.sensor]
label = "Sensor"

[chart.level]
size = [380, 220]
x = "hour"
y = { from = 0, to = 4, unit = "m" }
series = [{ column = "m", label = "Level", color = "blue", end_label = false }]
lines = [{ y = 2.5, label = "Watch {y}", color = "orange", label_offset = [0, 12] }]

[chart.level.data]
hour = [1, 2, 3, 4]
m = [1.0, 2.0, 3.0, 2.0]

[[edge]]
from = "sensor"
to = "level"

[[allow]]
code = "G013"
items = ["level.line[0].label", "level.line[0]"]
reason = "Label sits on its own reference line for testing."
"#;
    let outcome = check(source, Want::Svg);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    assert_eq!(outcome.report.findings().excused.len(), 1);
}

/// The frame of a chart is painted before the chart, also where the backdrop of a zone, which
/// names the first item of the figure, comes before both (`#502`).
#[test]
fn a_chart_that_comes_first_is_not_behind_its_own_frame() {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: false,
    };
    let source = include_bytes!("fixtures/chart-first-in-a-zone.toml");
    let (outcome, drawn) = run_drawing("figure.toml", source, None, &NoData, &options);
    assert!(outcome.report.ok());
    let ops = drawn.expect("a drawing").drawing.ops;
    let frame = ops
        .iter()
        .rposition(|op| op.item == 0 && matches!(op.kind, OpKind::Rect { .. }));
    let line = ops
        .iter()
        .position(|op| !matches!(op.kind, OpKind::Rect { .. }));
    assert!(frame.is_some() && frame < line, "{frame:?} {line:?}");
}

/// The paper round a point parts it from what is under it. Without the paper that is a cut, which
/// in a diagram would go through the panel the chart stands on (#529).
#[test]
fn the_halo_of_a_point_does_not_cut_the_panel_of_its_chart() {
    let chart = "[chart.c]\nkind = \"scatter\"\nsize = [270, 230]\nx = \"a\"\n\
                 series = [{ column = \"b\", color = \"jade\" }]\n\
                 data = { a = [1, 2, 3], b = [2, 5, 3] }\n";
    let bare = |figure: &str| {
        let outcome = check(
            &format!("[figure]\nalt = \"Three points.\"\n{figure}{chart}"),
            Want::Bare(Bare::Svg),
        );
        let found = outcome.report.findings().diagnostics.as_slice();
        assert!(outcome.report.ok(), "{found:?}");
        String::from_utf8(outcome.artifact.expect("an SVG")).expect("utf-8")
    };
    assert!(bare("").contains("<mask"), "alone it stands on the ground");
    let panel = bare("areas = \"c side\"\n[box.side]\nlabel = \"Beside it\"\n");
    assert!(!panel.contains("<mask"), "{panel}");
}
