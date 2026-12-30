//! A way back goes round the nearest way, not round the whole grid.

use tympan_engine::report::encode;
use tympan_engine::{Options, Want, run};

const SHOP: &str = r#"[figure]
title = "Orders through a print shop"
alt = "Orders come in, are proofed, printed and sent out. A bad proof goes back."
areas = """
intake  proof  press  dispatch
.       paper  press  .
"""
[box.intake]
label = "Orders"
note = "by mail or in person"
color = "blue"
[box.proof]
label = "Proof"
[box.paper]
label = "Paper"
symbol = "store"
color = "jade"
[box.press]
label = "Press"
color = "iris"
[box.dispatch]
label = "Dispatch"
[[edge]]
from = "intake"
to = "proof"
label = "files"
[[edge]]
from = "proof"
to = "press"
label = "signed off"
[[edge]]
from = "paper"
to = "press"
[[edge]]
from = "press"
to = "dispatch"
[[edge]]
from = "proof"
to = "intake"
label = "needs changes"
lane = "below"
"#;

const CAFE: &str = r#"[figure]
title = "A repair cafe"
areas = "queue bench test"
[box.queue]
label = "Waiting"
[box.bench]
label = "Bench"
[box.test]
label = "Test"
[[edge]]
from = "queue"
to = "bench"
[[edge]]
from = "bench"
to = "test"
[[edge]]
from = "test"
to = "queue"
label = "still broken"
"#;

/// The corners of an edge's route, and the report they are from.
fn route(source: &str, edge: &str) -> (Vec<(f64, f64)>, serde_json::Value) {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: true,
    };
    let outcome = run("f.toml", source.as_bytes(), None, &options);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let report: serde_json::Value = serde_json::from_slice(&encode(&outcome.report)).unwrap();
    let points = report["geometry"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == edge)
        .unwrap()["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
        .collect();
    (points, report)
}

fn top(report: &serde_json::Value, id: &str) -> f64 {
    report["geometry"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap()["rect"]["y"]
        .as_f64()
        .unwrap()
}

/// Down, along and up: two bends.
fn assert_under(points: &[(f64, f64)]) {
    assert_eq!(points.len(), 4, "{points:?}");
    assert!(
        points[1].1 > points[0].1 && points[2].1 > points[3].1,
        "{points:?}"
    );
}

#[test]
fn a_lane_below_takes_the_gap_under_the_ends() {
    let (points, report) = route(SHOP, "proof>intake");
    assert_under(&points);
    assert!(points[1].1 < top(&report, "paper"), "{points:?}");
}

#[test]
fn a_way_back_with_no_lane_goes_under_with_or_without_a_title() {
    assert_under(&route(CAFE, "test>queue").0);
    let bare = CAFE.replace("title = \"A repair cafe\"\n", "");
    assert_under(&route(&bare, "test>queue").0);
}
