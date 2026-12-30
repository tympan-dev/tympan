//! The figure in words, in every report (#386).

use tympan_engine::report::encode;
use tympan_engine::{CompassSide, FlowDirection, Options, Reading, RouteWay, Want, run};

mod report_schema_support;
use report_schema_support::validate;

const PRINT: &str = include_str!("fixtures/reading-print.toml");
const PRINT_REVERSED: &str = include_str!("fixtures/reading-print-reversed.toml");
const CONTAINER: &str = include_str!("fixtures/reading-container.toml");
const THIRTY: &str = include_str!("fixtures/reading-30-lines.toml");

fn checked(source: &str) -> tympan_engine::Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let report = run("figure.toml", source.as_bytes(), None, &options).report;
    let bytes = encode(&report);
    validate(std::str::from_utf8(&bytes).unwrap()).unwrap();
    // Deterministic bytes on a second run.
    let again = run("figure.toml", source.as_bytes(), None, &options).report;
    assert_eq!(encode(&again), bytes);
    report
}

#[test]
fn print_shop_reading_matches_the_placed_scene() {
    let report = checked(PRINT);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Diagram(reading)) = report.content.reading.as_ref() else {
        panic!(
            "expected diagram reading: {:?}",
            report.content.reading.as_ref()
        );
    };
    assert_eq!(
        reading.rows,
        vec![vec!["intake", "proof", "press"], vec!["paper"],]
    );
    assert!(reading.groups.is_empty());
    assert!(reading.alone.is_empty());
    assert_eq!(reading.crossings, 0);
    assert_eq!(
        reading.under.get("paper").map(String::as_str),
        Some("press")
    );
    assert_eq!(reading.lines.len(), 4);

    let back = reading
        .lines
        .iter()
        .find(|l| l.id == "proof>intake")
        .expect("back edge");
    assert_eq!(back.from, "proof");
    assert_eq!(back.to, "intake");
    assert_eq!(back.leaves, CompassSide::S);
    assert_eq!(back.enters, CompassSide::S);
    assert_eq!(back.legs, 3);
    assert_eq!(back.way, RouteWay::Below);
    assert_eq!(back.heads, ["none", "triangle"]);
    assert_eq!(back.label.as_deref(), Some("needs changes"));

    let flow = reading.flow.expect("flow");
    assert_eq!(flow.most, FlowDirection::Right);
    assert_eq!(flow.with, 2);
    assert_eq!(flow.against, 2);
}

#[test]
fn reversed_edge_differs_in_that_line() {
    let base = checked(PRINT);
    let rev = checked(PRINT_REVERSED);
    let (Some(Reading::Diagram(a)), Some(Reading::Diagram(b))) =
        (base.content.reading.as_ref(), rev.content.reading.as_ref())
    else {
        panic!("expected diagram readings");
    };
    assert_eq!(a.rows, b.rows);
    assert_eq!(a.lines.len(), b.lines.len());
    let last_a = &a.lines[3];
    let last_b = &b.lines[3];
    assert_eq!(
        (last_a.from.as_str(), last_a.to.as_str()),
        ("proof", "intake")
    );
    assert_eq!(
        (last_b.from.as_str(), last_b.to.as_str()),
        ("intake", "proof")
    );
    assert_eq!(b.flow.unwrap().with, 3);
    assert_eq!(b.flow.unwrap().against, 1);
}

#[test]
fn container_lists_its_scene_children_and_not_outside_boxes() {
    let report = checked(CONTAINER);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Diagram(reading)) = report.content.reading.as_ref() else {
        panic!("expected diagram reading");
    };
    assert_eq!(reading.rows, vec![vec!["yard", "shed"]]);
    assert_eq!(reading.groups.len(), 1);
    assert_eq!(reading.groups[0].id, "yard");
    assert_eq!(reading.groups[0].children, vec!["hives", "frames"]);
    assert!(!reading.groups[0].children.contains(&"shed".to_owned()));
}

#[test]
fn thirty_line_diagram_lists_all_lines_in_json() {
    let report = checked(THIRTY);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Diagram(reading)) = report.content.reading.as_ref() else {
        panic!("expected diagram reading");
    };
    assert_eq!(reading.lines.len(), 30);
    assert!(reading.lines.iter().any(|l| l.way == RouteWay::Below));
    assert!(reading.lines.iter().any(|l| l.way == RouteWay::Above));
    assert!(reading.lines.iter().any(|l| l.way == RouteWay::Loop));
}

#[test]
fn failed_with_scene_has_reading_and_without_scene_is_null() {
    let overflow = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"Much too long for forty\"\nwidth = 40\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";
    let with_scene = checked(overflow);
    assert!(!with_scene.ok());
    assert!(matches!(
        with_scene.content.reading.as_ref(),
        Some(Reading::Diagram(_))
    ));

    let broken = "[figure\n";
    let without_scene = checked(broken);
    assert!(!without_scene.ok());
    assert!(without_scene.content.reading.as_ref().is_none());
    let json = String::from_utf8(encode(&without_scene)).unwrap();
    assert!(json.contains("\"reading\": null"), "{json}");
}

#[test]
fn sequence_chart_and_timeline_each_produce_a_reading() {
    let seq = "[figure]\ntitle = \"Flow\"\n[sequence]\nlifelines = [\"a\", \"b\", \"c\"]\nsteps = '''\na -> b: ask\nopt maybe\n  b -> c: check\n  c --> b: ok\nend\nb --> a: done\n'''\n";
    let report = checked(seq);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Sequence(r)) = report.content.reading.as_ref() else {
        panic!("expected sequence reading");
    };
    assert_eq!(r.lifelines, ["a", "b", "c"]);
    assert_eq!(r.messages, 4);
    assert_eq!(r.frames, ["opt"]);

    let chart = "[figure]\ntitle = \"Visitors\"\nalt = \"A.\"\n[chart.v]\nx = \"m\"\ny = { from = 0 }\nseries = [{ column = \"p\", label = \"People\" }]\n[chart.v.data]\nm = [\"2026-01\", \"2026-02\"]\np = [10, 20]\n";
    let report = checked(chart);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Chart(r)) = report.content.reading.as_ref() else {
        panic!("expected chart reading");
    };
    assert_eq!(r.kind, "line");
    assert_eq!(r.series, ["People"]);
    assert_eq!(r.x, Some(["Jan 2026".to_owned(), "Feb 2026".to_owned()]));
    assert!(r.y.is_some());

    let tl = include_str!("fixtures/timeline-before-base.toml");
    let report = checked(tl);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Timeline(r)) = report.content.reading.as_ref() else {
        panic!("expected timeline reading");
    };
    assert_eq!(r.kind, "timeline");
    assert_eq!(r.lanes, ["Bakers", "Fitters", "Shop"]);
    assert_eq!(r.items, 6);
    assert_eq!(r.arrows, 4);
    assert_eq!(
        r.x,
        Some(["2027-01-11".to_owned(), "2027-04-02".to_owned()])
    );
}

#[test]
fn duplicate_box_labels_are_disambiguated_and_stems_recorded() {
    let dup = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"Cache\"\n[box.b]\nlabel = \"Cache\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nfrom_head = \"triangle\"\nto_head = \"triangle\"\n";
    let report = checked(dup);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Diagram(r)) = report.content.reading.as_ref() else {
        panic!("expected diagram reading");
    };
    assert_eq!(r.labels.get("a").map(String::as_str), Some("Cache (a)"));
    assert_eq!(r.labels.get("b").map(String::as_str), Some("Cache (b)"));
    assert_eq!(r.lines[0].heads, ["triangle", "triangle"]);

    let stem = include_str!("fixtures/edge-list.toml");
    let report = checked(stem);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Some(Reading::Diagram(r)) = report.content.reading.as_ref() else {
        panic!("expected diagram reading");
    };
    assert_eq!(r.lines.len(), 3);
    assert!(
        r.lines
            .iter()
            .all(|l| l.stem.as_deref() == Some("well>barn"))
    );
}
