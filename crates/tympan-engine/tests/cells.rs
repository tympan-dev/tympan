//! Tests for cell-grid charts: matrix heat maps, ISO-week calendars, waffle charts, perceptual
//! colour ramps, W015 on tight cells, and all RFC refusals.

#[path = "report_schema_support/mod.rs"]
mod report_schema_support;

use std::collections::BTreeMap;

use tympan_chart::{
    MIN_STEP_APART, distance_to_the_eye, diverging_ramp, pick_text_color, sequential_ramp,
};
use tympan_engine::{KitFiles, Options, Want, run, run_with};
use tympan_model::chart::DataFiles;
use tympan_model::contrast;
use tympan_model::diag::{Code, Severity};

fn check(source: &str) -> tympan_engine::Outcome {
    run(
        "cells.toml",
        source.as_bytes(),
        None,
        &Options {
            theme: "light",
            want: Want::Svg,
            geometry: true,
        },
    )
}

fn check_theme(source: &str, theme: &str) -> tympan_engine::Outcome {
    run(
        "cells.toml",
        source.as_bytes(),
        None,
        &Options {
            theme,
            want: Want::Svg,
            geometry: true,
        },
    )
}

fn assert_report_schema(outcome: &tympan_engine::Outcome) {
    let json = serde_json::to_string(&outcome.report).expect("serialise report");
    assert_eq!(report_schema_support::validate(&json), Ok(()), "{json}");
}

struct MapData(BTreeMap<String, Vec<u8>>);

impl DataFiles for MapData {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

struct NarrowKit;

impl KitFiles for NarrowKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if path == "kit.toml" {
            return Some(
                br##"
kit = 1
name = "narrow"
extends = "tympan"

[theme.light.color.fog]
base = "#888888"
fill = "#848484"
line = "#888888"
text = "#8C8C8C"

[theme.dark.color.fog]
base = "#888888"
fill = "#848484"
line = "#888888"
text = "#8C8C8C"
"##
                .to_vec(),
            );
        }
        None
    }

    fn name_of(&self, path: &str) -> String {
        format!("narrow/{path}")
    }
}

#[test]
fn sequential_ramps_clear_oklab_and_contrast_for_every_builtin_role_in_both_themes() {
    let roles = [
        "blue", "red", "cyan", "orange", "jade", "iris", "pink", "green", "slate",
    ];
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("builtin kit");
        for role_name in roles {
            let (_, role) = kit
                .palette
                .colors
                .iter()
                .find(|(n, _)| n.as_str() == role_name)
                .unwrap_or_else(|| panic!("missing role {role_name} in {theme}"));
            for steps in 2..=6 {
                let ramp = sequential_ramp(&kit, *role, steps, true)
                    .unwrap_or_else(|e| panic!("{theme} {role_name} steps={steps}: {e:?}"));
                assert_eq!(ramp.len(), steps);
                for pair in ramp.windows(2) {
                    let apart = distance_to_the_eye(pair[0], pair[1]);
                    assert!(
                        apart >= MIN_STEP_APART,
                        "{theme} {role_name} steps={steps}: {apart} < {MIN_STEP_APART}"
                    );
                }
                for &bg in &ramp {
                    let fg = pick_text_color(&kit, bg);
                    let lc = contrast::apca_lc(fg, bg).unsigned_abs();
                    assert!(
                        lc >= contrast::APCA_BODY,
                        "{theme} {role_name} steps={steps}: APCA Lc {lc} < {} on {bg:?}",
                        contrast::APCA_BODY
                    );
                }
            }
        }
    }
}

#[test]
fn diverging_ramps_clear_oklab_and_contrast_in_both_themes() {
    let pairs = [("blue", "orange"), ("jade", "red"), ("iris", "green")];
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("builtin kit");
        for (low_name, high_name) in pairs {
            let low = kit
                .palette
                .colors
                .iter()
                .find(|(n, _)| n.as_str() == low_name)
                .expect("low")
                .1;
            let high = kit
                .palette
                .colors
                .iter()
                .find(|(n, _)| n.as_str() == high_name)
                .expect("high")
                .1;
            for steps in 2..=6 {
                let ramp = diverging_ramp(&kit, *low, *high, steps, true).unwrap_or_else(|e| {
                    panic!("{theme} {low_name}/{high_name} steps={steps}: {e:?}")
                });
                assert_eq!(ramp.len(), steps);
                for pair in ramp.windows(2) {
                    let apart = distance_to_the_eye(pair[0], pair[1]);
                    assert!(
                        apart >= MIN_STEP_APART,
                        "{theme} {low_name}/{high_name} steps={steps}: {apart} < {MIN_STEP_APART}"
                    );
                }
                for &bg in &ramp {
                    let fg = pick_text_color(&kit, bg);
                    let lc = contrast::apca_lc(fg, bg).unsigned_abs();
                    assert!(
                        lc >= contrast::APCA_BODY,
                        "{theme} {low_name}/{high_name} steps={steps}: APCA Lc {lc} < {}",
                        contrast::APCA_BODY
                    );
                }
            }
        }
    }
}

#[test]
fn matrix_heatmap_passes_in_light_and_dark_with_summary_and_schema() {
    let source = r#"
[figure]
title = "Bakehouse oven load"

[chart.load]
kind = "heatmap"
x = "hour"
y = "day"
value = "loaves"
color = "orange"
steps = 5
values = true
unit = "loaves"
data = [
  { day = "Mon", hour = "06:00", loaves = 18 },
  { day = "Mon", hour = "08:00", loaves = 42 },
  { day = "Tue", hour = "06:00", loaves = 24 },
  { day = "Tue", hour = "08:00", loaves = 51 },
  { day = "Wed", hour = "06:00", loaves = 31 },
]
"#;
    for theme in ["light", "dark"] {
        let outcome = check_theme(source, theme);
        assert!(
            outcome.report.ok(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert!(
            outcome
                .report
                .findings()
                .diagnostics
                .iter()
                .all(|d| d.code() != Code::W002),
            "{theme} emitted W002: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert_report_schema(&outcome);
        let json = serde_json::to_value(&outcome.report).expect("json");
        let summary = &json["charts"][0];
        assert_eq!(summary["kind"], "heatmap");
        assert_eq!(summary["cells"]["rows"], 3);
        assert_eq!(summary["cells"]["columns"], 2);
        assert_eq!(summary["cells"]["total"], 6);
        assert_eq!(summary["cells"]["filled"], 5);
        assert_eq!(summary["cells"]["empty"], 1);
        assert_eq!(summary["domain"][0], "18");
        assert_eq!(summary["domain"][1], "51");
        assert_eq!(summary["steps"].as_array().expect("steps").len(), 6);
    }

    // Determinism: identical SVG bytes on a second run.
    let first = check(source).artifact.expect("svg 1");
    let second = check(source).artifact.expect("svg 2");
    assert_eq!(first, second);
}

#[test]
fn diverging_heatmap_with_range_and_mid_passes_in_both_themes() {
    let source = r#"
[figure]
title = "Temperature anomaly"

[chart.temp]
kind = "heatmap"
x = "quarter"
y = "station"
value = "delta"
mid = 0
range = [-4, 4]
low_color = "blue"
high_color = "orange"
steps = 5
values = true
unit = "°C"

[chart.temp.data]
station = ["North", "North", "South", "South"]
quarter = ["Q1", "Q2", "Q1", "Q2"]
delta = [-3.2, 1.5, -0.4, 3.8]
"#;
    for theme in ["light", "dark"] {
        let outcome = check_theme(source, theme);
        assert!(
            outcome.report.ok(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert!(
            outcome.report.findings().diagnostics.is_empty(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert_report_schema(&outcome);
    }
}

#[test]
fn calendar_heatmap_from_csv_passes_in_both_themes() {
    let csv = "date,hours\n\
               2026-01-01,2.0\n\
               2026-01-02,4.5\n\
               2026-01-05,6.0\n\
               2026-01-12,1.5\n\
               2026-02-02,7.5\n\
               2026-03-09,3.0\n";
    let mut files = BTreeMap::new();
    files.insert("sky.csv".to_owned(), csv.as_bytes().to_vec());
    let data = MapData(files);
    let source = r#"
[figure]
title = "Daily telescope hours"

[chart.sky]
kind = "heatmap"
x = "date"
value = "hours"
color = "jade"
steps = 4
unit = "h"
data = "sky.csv"
"#;
    for theme in ["light", "dark"] {
        let outcome = run_with(
            "sky.toml",
            source.as_bytes(),
            None,
            &data,
            &Options {
                theme,
                want: Want::Svg,
                geometry: false,
            },
        );
        assert!(
            outcome.report.ok(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert_report_schema(&outcome);
        let json = serde_json::to_value(&outcome.report).expect("json");
        assert_eq!(json["charts"][0]["kind"], "heatmap");
        assert_eq!(json["charts"][0]["cells"]["rows"], 7);
        assert_eq!(json["charts"][0]["cells"]["filled"], 6);
    }
}

#[test]
fn heatmap_values_too_small_for_cells_emit_w015_instead_of_overflow() {
    let source = r#"
[figure]
title = "Tight calendar values"

[chart.tight]
kind = "heatmap"
x = "date"
value = "count"
values = true
steps = 3
size = [240, 120]
data = [
  { date = "2026-01-01", count = 12345 },
  { date = "2026-03-15", count = 67890 },
]
"#;
    let outcome = check(source);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    assert!(
        outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W015),
        "expected W015, got: {:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
}

#[test]
fn waffle_chart_with_remainder_passes_in_both_themes() {
    let source = r#"
[figure]
title = "Workshop seat allocation"

[chart.seats]
kind = "waffle"
rows = 5
columns = 10
parts = [
  { label = "Members", count = 24, color = "blue" },
  { label = "Guests", count = 15, color = "jade" },
  { label = "Staff", count = 6, color = "orange" },
]
"#;
    for theme in ["light", "dark"] {
        let outcome = check_theme(source, theme);
        assert!(
            outcome.report.ok(),
            "{theme}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert_report_schema(&outcome);
        let json = serde_json::to_value(&outcome.report).expect("json");
        let summary = &json["charts"][0];
        assert_eq!(summary["kind"], "waffle");
        assert_eq!(summary["cells"]["rows"], 5);
        assert_eq!(summary["cells"]["columns"], 10);
        assert_eq!(summary["cells"]["total"], 50);
        assert_eq!(summary["cells"]["filled"], 45);
        assert_eq!(summary["cells"]["empty"], 5);
    }
}

#[test]
fn refusal_duplicate_matrix_cell_is_s012_naming_both_rows() {
    let source = include_str!("fixtures/cells-duplicate-cell.toml");
    let outcome = check(source);
    assert!(!outcome.report.ok());
    let err = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S012)
        .unwrap_or_else(|| {
            panic!(
                "expected S012, got {:?}",
                outcome.report.findings().diagnostics.as_slice()
            )
        });
    assert!(
        err.message.contains("1") && err.message.contains("3"),
        "{}",
        err.message
    );
}

#[test]
fn refusal_duplicate_calendar_date_is_s012_naming_both_rows() {
    let source = r#"
[figure]
title = "Duplicate calendar date"

[chart.dup]
kind = "heatmap"
x = "date"
value = "hours"
data = [
  { date = "2026-04-01", hours = 3 },
  { date = "2026-04-02", hours = 5 },
  { date = "2026-04-01", hours = 4 },
]
"#;
    let outcome = check(source);
    assert!(!outcome.report.ok());
    let err = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S012)
        .unwrap_or_else(|| {
            panic!(
                "expected S012, got {:?}",
                outcome.report.findings().diagnostics.as_slice()
            )
        });
    assert!(
        err.message.contains("1") && err.message.contains("3"),
        "{}",
        err.message
    );
}

#[test]
fn refusal_value_outside_stated_range_is_s012() {
    let source = include_str!("fixtures/cells-out-of-range.toml");
    let outcome = check(source);
    assert!(!outcome.report.ok());
    let err = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S012)
        .unwrap_or_else(|| {
            panic!(
                "expected S012, got {:?}",
                outcome.report.findings().diagnostics.as_slice()
            )
        });
    assert!(
        err.message.contains("62") && err.message.contains("0") && err.message.contains("50"),
        "{}",
        err.message
    );
}

#[test]
fn refusal_waffle_sum_exceeding_grid_is_s012() {
    let source = include_str!("fixtures/cells-waffle-overflow.toml");
    let outcome = check(source);
    assert!(!outcome.report.ok());
    let err = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S012)
        .unwrap_or_else(|| {
            panic!(
                "expected S012, got {:?}",
                outcome.report.findings().diagnostics.as_slice()
            )
        });
    assert!(
        err.message.contains("105") && err.message.contains("100"),
        "{}",
        err.message
    );
}

#[test]
fn refusal_grids_over_400_cells_are_s016() {
    // 1. Matrix 21 x 20 = 420 cells
    let mut rows_toml = String::new();
    for r in 0..21 {
        rows_toml.push_str(&format!("  {{ y = \"r{r}\", x = \"c0\", v = 1 }},\n"));
    }
    for c in 1..20 {
        rows_toml.push_str(&format!("  {{ y = \"r0\", x = \"c{c}\", v = 1 }},\n"));
    }
    let matrix = format!(
        "[figure]\ntitle = \"Too large\"\n[chart.big]\nkind = \"heatmap\"\nx = \"x\"\ny = \"y\"\nvalue = \"v\"\ndata = [\n{rows_toml}]\n"
    );
    let outcome = check(&matrix);
    assert!(!outcome.report.ok());
    assert!(
        outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::S016),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );

    // 2. Calendar spanning > 53 weeks (2025-01-01 to 2026-06-01)
    let calendar = r#"
[figure]
title = "Too many weeks"

[chart.long]
kind = "heatmap"
x = "date"
value = "v"
data = [
  { date = "2025-01-01", v = 1 },
  { date = "2026-06-01", v = 5 },
]
"#;
    let outcome = check(calendar);
    assert!(!outcome.report.ok());
    assert!(
        outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::S016),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );

    // 3. Waffle 21 x 20 = 420 cells
    let waffle = include_str!("fixtures/cells-too-many-cells.toml");
    let outcome = check(waffle);
    assert!(!outcome.report.ok());
    assert!(
        outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::S016),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
}

#[test]
fn refusal_too_many_ramp_steps_for_narrow_role_is_s012_naming_max() {
    let source = include_str!("fixtures/cells-narrow-ramp.toml");
    let outcome = run(
        "narrow.toml",
        source.as_bytes(),
        Some(&NarrowKit),
        &Options {
            theme: "light",
            want: Want::ReportOnly,
            geometry: false,
        },
    );
    assert!(!outcome.report.ok());
    let err = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S012 && d.severity() == Severity::Error)
        .unwrap_or_else(|| {
            panic!(
                "expected S012, got {:?}",
                outcome.report.findings().diagnostics.as_slice()
            )
        });
    assert!(
        err.message.contains("maximum separable step count") && err.message.contains("1"),
        "{}",
        err.message
    );
}
