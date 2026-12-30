//! Regression and contract tests for RFC 2026-12-27-ports-per-side (#390):
//! heading-clear `SidePorts`, paired reciprocals, separated directions, fan-out bus stems,
//! and outer-arc self-loop labels.

use serde_json::Value;
use tympan_engine::{Code, Options, Want, run};

fn check(source: &str) -> Value {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    assert!(
        outcome.report.ok() && outcome.report.sound(),
        "expected ok+sound, got {:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    serde_json::to_value(&outcome.report).expect("serialize report")
}

fn route_points(report: &Value, id: &str) -> Vec<[f64; 2]> {
    report["geometry"]["routes"]
        .as_array()
        .expect("geometry.routes")
        .iter()
        .find(|r| r["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("missing route {id}"))["points"]
        .as_array()
        .expect("points")
        .iter()
        .map(|p| [p[0].as_f64().expect("x"), p[1].as_f64().expect("y")])
        .collect()
}

fn item_slot(report: &Value, id: &str) -> (f64, f64, f64, f64) {
    let item = report["geometry"]["items"]
        .as_array()
        .expect("geometry.items")
        .iter()
        .find(|it| it["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("missing item {id}"));
    let slot = &item["slot"];
    (
        slot["x"].as_f64().expect("x"),
        slot["y"].as_f64().expect("y"),
        slot["width"].as_f64().expect("w"),
        slot["height"].as_f64().expect("h"),
    )
}

#[test]
fn school_timetable_passes_clean_without_manual_to_port() {
    let source = include_str!("../../../gallery/tympan/05-school-timetable.toml");
    assert!(
        !source.contains("to_port"),
        "05-school-timetable.toml must retire its manual to_port override"
    );
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    let outcome = run(
        "05-school-timetable.toml",
        source.as_bytes(),
        None,
        &options,
    );
    assert!(
        outcome.report.ok() && outcome.report.sound(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    assert!(
        outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().is_reading_rule() && d.code() != tympan_engine::Code::W025),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
}

#[test]
fn container_headings_nw_n_and_ne_stay_clear_without_overrides() {
    for heading in ["nw", "n", "ne"] {
        let source = format!(
            r#"[figure]
areas = "desk office"

[box.desk]
label = "Front desk"

[box.office]
label = "Longer office heading"
heading = "{heading}"
areas = """
staff
rooms
"""

[box.staff]
label = "Staff"

[box.rooms]
label = "Rooms"

[[edge]]
from = "desk"
to = "staff"
label = "updates"
lane = "above"

[[edge]]
from = "staff"
to = "rooms"
"#
        );
        let options = Options {
            theme: "light",
            want: Want::Svg,
            geometry: true,
        };
        let outcome = run("heading.toml", source.as_bytes(), None, &options);
        assert!(
            outcome.report.ok() && outcome.report.sound(),
            "heading={heading}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        let w018: Vec<_> = outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.code() == Code::W018)
            .collect();
        assert!(
            w018.is_empty(),
            "heading={heading} should clear heading without W018: {w018:?}"
        );
    }
}

#[test]
fn paired_reciprocals_run_parallel_pitch_apart_with_outer_labels() {
    let horizontal = r#"[figure]
areas = "berths hub"

[box.berths]
label = "Berth planning"

[box.hub]
label = "Message hub"

[[edge]]
from = "berths"
to = "hub"
label = "slots"

[[edge]]
from = "hub"
to = "berths"
label = "changes"
"#;
    let report = check(horizontal);
    let p = route_points(&report, "berths>hub");
    let q = route_points(&report, "hub>berths");
    assert_eq!(p.len(), 2, "berths>hub straight: {p:?}");
    assert_eq!(q.len(), 2, "hub>berths straight: {q:?}");
    let sep = (q[0][1] - p[0][1]).abs();
    assert!(
        (sep - 14.0).abs() < 0.01,
        "expected lane_pitch=14 apart, got {sep}"
    );
    let (_, py, _, ph) = item_slot(&report, "berths>hub.label");
    let (_, qy, _, _) = item_slot(&report, "hub>berths.label");
    let upper_y = p[0][1].min(q[0][1]);
    let lower_y = p[0][1].max(q[0][1]);
    assert!(py + ph <= upper_y, "upper label must sit above upper line");
    assert!(qy >= lower_y, "lower label must sit below lower line");

    // Vertical paired reciprocals also run parallel pitch apart with labels on opposite outer sides.
    let vertical = r#"[figure]
areas = """
top
bot
"""
[box.top]
label = "Top"
[box.bot]
label = "Bottom"
[[edge]]
from = "top"
to = "bot"
label = "request"
[[edge]]
from = "bot"
to = "top"
label = "reply"
"#;
    let vreport = check(vertical);
    let vp = route_points(&vreport, "top>bot");
    let vq = route_points(&vreport, "bot>top");
    assert_eq!(vp.len(), 2, "top>bot straight: {vp:?}");
    assert_eq!(vq.len(), 2, "bot>top straight: {vq:?}");
    let vsep = (vq[0][0] - vp[0][0]).abs();
    assert!(
        (vsep - 14.0).abs() < 0.01,
        "expected vertical lane_pitch=14 apart, got {vsep}"
    );
    let (lpx, _, lpw, _) = item_slot(&vreport, "top>bot.label");
    let (lqx, _, _, _) = item_slot(&vreport, "bot>top.label");
    let left_x = vp[0][0].min(vq[0][0]);
    let right_x = vp[0][0].max(vq[0][0]);
    assert!(lpx + lpw <= left_x, "left label must sit left of left line");
    assert!(lqx >= right_x, "right label must sit right of right line");

    // Diagonal elbow paired reciprocals share the same elbow corridor pitch apart.
    let diagonal = r#"[figure]
areas = """
a .
. b
"""
[box.a]
label = "Alpha"
[box.b]
label = "Beta"
[[edge]]
from = "a"
to = "b"
label = "ask"
[[edge]]
from = "b"
to = "a"
label = "ack"
"#;
    let dreport = check(diagonal);
    let dp = route_points(&dreport, "a>b");
    let dq = route_points(&dreport, "b>a");
    assert_eq!(dp.len(), 3, "a>b elbow: {dp:?}");
    assert_eq!(dq.len(), 3, "b>a elbow: {dq:?}");
    let dx = (dp[1][0] - dq[1][0]).abs();
    let dy = (dp[1][1] - dq[1][1]).abs();
    assert!(
        (dx - 14.0).abs() < 0.01 && (dy - 14.0).abs() < 0.01,
        "elbow pair should run pitch=14 apart on both legs: dx={dx}, dy={dy}"
    );
}

#[test]
fn seedbank_self_loop_groups_middle_and_end_labels_on_outer_arc() {
    let source = include_str!("../../../gallery/showcase/seedbank.toml");
    let report = check(source);
    let pts = route_points(&report, "species>species");
    assert_eq!(pts.len(), 5, "corner loop has 4 legs: {pts:?}");
    let crown_y = pts[1][1];
    let stem_x = pts[0][0];
    let right_x = pts[2][0];
    let (lx, ly, lw, lh) = item_slot(&report, "species>species.label");
    let (fx, _, fw, _) = item_slot(&report, "species>species.from_label");
    let (tx, _, _, _) = item_slot(&report, "species>species.to_label");
    // Middle label centered above the top crown (Leg 1).
    assert!(
        ly + lh <= crown_y && lx >= stem_x && lx + lw <= right_x,
        "middle label should sit above top crown: slot=({lx},{ly},{lw},{lh}), crown_y={crown_y}, x={stem_x}..{right_x}"
    );
    // from_label on outer left of Leg 0, to_label on outer right of Leg 2.
    assert!(
        fx + fw <= stem_x,
        "from_label should sit outside Leg 0: fx+fw={} <= stem_x={stem_x}",
        fx + fw
    );
    assert!(
        tx >= right_x,
        "to_label should sit outside Leg 2: tx={tx} >= right_x={right_x}"
    );
}

#[test]
fn benchmark_fixtures_drop_bends_and_crowding() {
    let hub_report = check(include_str!("fixtures/hub-8.toml"));
    let hub_bends: usize = hub_report["geometry"]["routes"]
        .as_array()
        .expect("routes")
        .iter()
        .map(|r| r["points"].as_array().expect("pts").len().saturating_sub(2))
        .sum();
    let hub_w001 = hub_report["diagnostics"]
        .as_array()
        .expect("diags")
        .iter()
        .filter(|d| d["code"].as_str() == Some("W001"))
        .count();
    assert!(hub_bends <= 12, "hub-8 bends={hub_bends} (baseline 17)");
    assert_eq!(hub_w001, 0, "hub-8 should have zero crossings (baseline 2)");

    let news_report = check(include_str!("fixtures/newsroom-18.toml"));
    let news_bends: usize = news_report["geometry"]["routes"]
        .as_array()
        .expect("routes")
        .iter()
        .map(|r| r["points"].as_array().expect("pts").len().saturating_sub(2))
        .sum();
    let news_w025 = news_report["diagnostics"]
        .as_array()
        .expect("diags")
        .iter()
        .filter(|d| d["code"].as_str() == Some("W025"))
        .count();
    assert!(
        news_bends <= 16,
        "newsroom-18 bends={news_bends} (baseline 20)"
    );
    assert!(
        news_w025 <= 1,
        "newsroom-18 W025={news_w025} (pre-0.6.0 baseline 2)"
    );
}
