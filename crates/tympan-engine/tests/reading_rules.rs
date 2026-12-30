//! Reading rules frame, `max` on `[[allow]]`, source rules (W022–W024) and Crowded side (W025)
//! (#411, #392).

use serde_json::Value;
use tympan_engine::fixes::apply;
use tympan_engine::{Code, FixOptions, Options, Outcome, Want, fix, report, run};
use tympan_model::chart::NoData;

mod report_schema_support;

fn check(source: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(report::encode(&outcome.report)).unwrap();
    report_schema_support::validate(&json).unwrap();
    outcome
}

fn codes(outcome: &Outcome) -> Vec<Code> {
    outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code())
        .collect()
}

#[test]
fn w022_same_edge_twice_blocks_and_is_cured_by_tympan_fix() {
    let source = include_str!("fixtures/w022-duplicate-edge.toml");
    let outcome = check(source);
    assert!(outcome.report.sound());
    assert!(!outcome.report.ok());
    assert!(!outcome.report.clean());
    assert!(outcome.artifact.is_none());
    assert_eq!(codes(&outcome), [Code::W022]);
    let diag = &outcome.report.findings().diagnostics[0];
    assert!(diag.blocks);
    assert_eq!(diag.measurements.get("copies").map(|u| u.0), Some(2 * 1024));
    assert_eq!(diag.measurements.get("limit").map(|u| u.0), Some(1024));

    // `tympan fix` removes the duplicate edge without writing an `[[allow]]`.
    let options = FixOptions {
        check: Options {
            theme: "",
            want: Want::ReportOnly,
            geometry: false,
        },
        codes: Vec::new(),
        pick: None,
        dry_run: true,
    };
    let fixed = fix("figure.toml", source.as_bytes(), None, &NoData, &options);
    assert!(fixed.report.ok() && fixed.report.sound() && fixed.report.clean());
    let rewritten = fixed.source.as_deref().expect("fixed source");
    assert!(!rewritten.contains("[[allow]]"));
}

#[test]
fn w023_duplicate_label_found_and_near_miss() {
    let found = check(include_str!("fixtures/w023-duplicate-label.toml"));
    assert!(found.report.ok() && found.report.sound() && !found.report.clean());
    assert_eq!(codes(&found), [Code::W023]);
    let diag = &found.report.findings().diagnostics[0];
    assert!(!diag.blocks);
    assert_eq!(diag.subjects[0].id.as_deref(), Some("desk_b"));
    assert_eq!(diag.measurements.get("copies").map(|u| u.0), Some(2 * 1024));
    assert_eq!(diag.measurements.get("limit").map(|u| u.0), Some(1024));

    let near = check(include_str!("fixtures/w023-near-miss.toml"));
    assert!(near.report.ok() && near.report.sound() && near.report.clean());
    assert!(codes(&near).is_empty(), "{:?}", codes(&near));
}

#[test]
fn w024_isolated_box_found_and_near_miss() {
    let found = check(include_str!("fixtures/w024-isolated-box.toml"));
    assert!(found.report.ok() && found.report.sound() && !found.report.clean());
    assert_eq!(codes(&found), [Code::W024]);
    let diag = &found.report.findings().diagnostics[0];
    assert!(!diag.blocks);
    assert_eq!(diag.subjects[0].id.as_deref(), Some("stray"));
    assert_eq!(diag.measurements.get("isolated").map(|u| u.0), Some(1024));
    assert_eq!(diag.measurements.get("limit").map(|u| u.0), Some(0));

    let near = check(include_str!("fixtures/w024-near-miss.toml"));
    assert!(near.report.ok() && near.report.sound() && near.report.clean());
    assert!(codes(&near).is_empty(), "{:?}", codes(&near));

    // A diagram with no edges at all does not fire W024.
    let no_edges = check(include_str!("../../../examples/boxes.toml"));
    assert!(no_edges.report.ok() && no_edges.report.sound());
    assert!(!codes(&no_edges).contains(&Code::W024));
}

#[test]
fn w025_crowded_side_found_and_near_miss() {
    let found = check(include_str!("fixtures/w025-crowded-side.toml"));
    assert!(found.report.ok() && found.report.sound() && !found.report.clean());
    let w025: Vec<_> = found
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.code() == Code::W025)
        .collect();
    assert_eq!(w025.len(), 1, "{:?}", codes(&found));
    let diag = w025[0];
    assert!(!diag.blocks);
    assert_eq!(diag.subjects[0].id.as_deref(), Some("hub.s"));
    assert_eq!(diag.measurements.get("faults").map(|u| u.0), Some(1024));
    assert_eq!(diag.measurements.get("limit").map(|u| u.0), Some(0));
    assert_eq!(diag.measurements.get("ends").map(|u| u.0), Some(4 * 1024));

    let near = check(include_str!("fixtures/w025-near-miss.toml"));
    assert!(near.report.ok() && near.report.sound());
    assert!(!codes(&near).contains(&Code::W025), "{:?}", codes(&near));
}

#[test]
fn hub_8_and_newsroom_18_crowded_side_findings_drop_with_ports_per_side() {
    let hub = check(include_str!("fixtures/hub-8.toml"));
    assert!(hub.report.ok() && hub.report.sound());
    let hub_w025: Vec<&str> = hub
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.code() == Code::W025)
        .filter_map(|d| d.subjects.first()?.id.as_deref())
        .collect();
    // hub.s is no longer crowded (shared bus stem for fuel/cranes/gate); only hub.n remains on
    // the hexagon's single-point E/W topology.
    assert!(
        !hub_w025.contains(&"hub.s"),
        "{:?}",
        hub.report.findings().diagnostics.as_slice()
    );
    assert!(hub_w025.len() <= 1, "{hub_w025:?}");

    let newsroom = check(include_str!("fixtures/newsroom-18.toml"));
    assert!(newsroom.report.ok() && newsroom.report.sound());
    let newsroom_w025: Vec<&str> = newsroom
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.code() == Code::W025)
        .filter_map(|d| d.subjects.first()?.id.as_deref())
        .collect();
    assert!(
        !newsroom_w025.contains(&"picture.s") && newsroom_w025.len() <= 1,
        "{newsroom_w025:?}"
    );
}

#[test]
fn allow_of_reading_rule_requires_max_and_offers_measured_value_as_tried_fix() {
    // Missing `max` on W022 (promoted blocking rule): refused with S015 + tried fix `max = 2`.
    let no_max = "\
[figure]
areas = \"till safe\"
[box.till]
label = \"Till\"
[box.safe]
label = \"Safe\"
[[edge]]
from = \"till\"
to = \"safe\"
[[edge]]
from = \"till\"
to = \"safe\"
[[allow]]
code = \"W022\"
items = [\"till>safe~2\"]
reason = \"Two drops.\"
";
    let outcome = check(no_max);
    assert!(!outcome.report.ok());
    assert!(!outcome.report.sound());
    assert!(!outcome.report.clean());
    let s015 = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S015)
        .expect("S015 for missing max");
    assert!(
        s015.message.contains("must state `max`"),
        "{}",
        s015.message
    );
    assert!(s015.message.contains("2"), "{}", s015.message);
    assert_eq!(s015.fixes.len(), 1, "{s015:?}");
    assert!(s015.fixes[0].ok());
    let fixed = apply(no_max, s015.fixes[0].edits()).expect("edit applies");
    assert!(fixed.contains("max = 2"), "{fixed}");

    let after = check(&fixed);
    assert!(after.report.ok() && after.report.sound() && !after.report.clean());
    assert!(
        after.report.findings().diagnostics.is_empty(),
        "{:?}",
        after.report
    );
    assert_eq!(after.report.findings().excused.len(), 1);
    assert_eq!(
        after.report.findings().excused[0].finding.code(),
        Code::W022
    );

    // Above `max`: adding a 3rd identical edge raises copies to 3 > 2, so W022 comes back (no A001).
    let above_max = format!("{fixed}\n[[edge]]\nfrom = \"till\"\nto = \"safe\"\n");
    let raised = check(&above_max);
    assert!(!raised.report.ok() && raised.report.sound() && !raised.report.clean());
    assert!(
        !codes(&raised).contains(&Code::A001),
        "{:?}",
        codes(&raised)
    );
    assert!(codes(&raised).contains(&Code::W022), "{:?}", codes(&raised));

    // When the finding is gone, A001 fires as now.
    let gone = fixed.replacen("[[edge]]\nfrom = \"till\"\nto = \"safe\"\n", "", 1);
    let stale = check(&gone);
    assert!(!stale.report.ok() && !stale.report.sound());
    assert_eq!(codes(&stale), [Code::A001]);
}

#[test]
fn allow_with_max_on_non_reading_rule_is_refused() {
    let source = "\
[figure]
areas = \"a b\"
[box.a]
label = \"A\"
[box.b]
label = \"B\"
[[edge]]
from = \"a\"
to = \"b\"
[[allow]]
code = \"W001\"
items = [\"a>b\", \"a>b\"]
max = 1
reason = \"nope\"
";
    let outcome = check(source);
    assert_eq!(codes(&outcome), [Code::S015]);
    assert!(
        outcome.report.findings().diagnostics[0]
            .message
            .contains("is only for reading rules")
    );
}

#[test]
fn report_json_carries_sound_clean_and_blocks() {
    let outcome = check(include_str!("fixtures/w025-crowded-side.toml"));
    let value: Value = serde_json::from_slice(&report::encode(&outcome.report)).unwrap();
    assert_eq!(value["ok"], Value::Bool(true));
    assert_eq!(value["sound"], Value::Bool(true));
    assert_eq!(value["clean"], Value::Bool(false));
    assert_eq!(value["diagnostics"][0]["blocks"], Value::Bool(false));
}
