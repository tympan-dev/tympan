//! `check --before`: what differs between two versions of a figure.

use tympan_engine::report::encode;
use tympan_engine::{
    Before, ChangeOp, Changes, Comparison, Options, Report, RouteChange, Units, Want, run,
    run_against,
};

mod report_schema_support;
use report_schema_support::validate;

/// A repair cafe: a row of steps and one way back under them.
const CAFE: &str = r#"[figure]
title = "A repair cafe"
areas = "signin queue bench test home"

[box.signin]
label = "Sign in"
[box.queue]
label = "Waiting"
[box.bench]
label = "Bench"
[box.test]
label = "Test"
[box.home]
label = "Home"

[[edge]]
from = "signin"
to = "queue"
label = "ticket"

[[edge]]
from = "queue"
to = "bench"

[[edge]]
from = "bench"
to = "test"

[[edge]]
from = "test"
to = "home"
label = "works"

[[edge]]
from = "test"
to = "queue"
label = "still broken"
lane = "below"
"#;

const OPTIONS: Options<'static> = Options {
    theme: "",
    want: Want::ReportOnly,
    geometry: false,
};

fn edited(from: &str, to: &str) -> String {
    assert!(CAFE.contains(from), "{from}");
    CAFE.replacen(from, to, 1)
}

/// The report of `new` against `old`, whose bytes also satisfy the schema.
fn against(old: &str, new: &str) -> Report {
    let before = Before {
        name: "old.toml",
        source: Ok(old.as_bytes()),
    };
    let outcome = run_against("new.toml", new.as_bytes(), before, None, &OPTIONS);
    let bytes = encode(&outcome.report);
    validate(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let again = run_against("new.toml", new.as_bytes(), before, None, &OPTIONS);
    assert_eq!(encode(&again.report), bytes);
    outcome.report
}

fn changes(old: &str, new: &str) -> Changes {
    let report = against(old, new);
    let Comparison::Made(changes) = &report.edits.changes else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    (**changes).clone()
}

#[test]
fn nothing_is_said_of_what_did_not_change() {
    let said_again = edited("title =", "# a comment\ntitle=");
    let found = changes(CAFE, &said_again);
    assert!(found.same && found.source.is_empty() && found.canvas.is_none());
    assert!(found.moved.is_empty() && found.resized.is_empty() && found.routes.is_empty());
    // Five boxes, a title, three edge labels and five routes.
    assert_eq!(found.unmoved, 14);
}

#[test]
fn a_column_that_shifts_is_one_entry() {
    let found = changes(
        CAFE,
        &edited("label = \"ticket\"", "label = \"a numbered paper ticket\""),
    );
    assert_eq!(found.source.len(), 1);
    assert_eq!(found.source[0].path, "edge[0].label");
    assert_eq!(found.source[0].old.as_deref(), Some("\"ticket\""));
    let followed: Vec<_> = found.moved.iter().filter(|m| !m.named).collect();
    assert_eq!(followed.len(), 1, "{followed:?}");
    assert!(followed[0].dx.0 > 0 && followed[0].dy == Units(0));
    for id in ["queue", "bench", "test", "home", "test>home"] {
        assert!(followed[0].ids.iter().any(|i| i == id), "{id}");
    }
    assert!(
        found
            .resized
            .iter()
            .any(|r| r.id == "signin>queue.label" && r.named)
    );
    let report = against(CAFE, CAFE);
    assert!(report.ok());
}

#[test]
fn an_offset_names_its_box_and_the_rest_follows() {
    let found = changes(
        CAFE,
        &edited("label = \"Home\"", "label = \"Home\"\noffset = [0, 8]"),
    );
    let named: Vec<_> = found.moved.iter().filter(|m| m.named).collect();
    assert_eq!(named.len(), 1);
    assert_eq!((named[0].dx, named[0].dy), (Units(0), Units(8 * 1024)));
    assert_eq!(named[0].ids, ["home"]);
}

#[test]
fn a_route_that_changes_sides_says_so() {
    let found = changes(CAFE, &edited("lane = \"below\"", "lane = \"above\""));
    let back = found.routes.iter().find(|r| r.id == "test>queue").unwrap();
    assert_eq!(back.change, RouteChange::Rerouted);
    assert!(back.named);
    let notes = back.notes.join("; ");
    assert!(
        notes.contains("enters 'queue' at the top (was at the bottom)"),
        "{notes}"
    );
}

#[test]
fn edges_are_matched_through_insertion_and_reordering() {
    // A new first edge renumbers every other one; none of them changed.
    let inserted = edited(
        "[[edge]]\n",
        "[[edge]]\nfrom = \"signin\"\nto = \"signin\"\n\n[[edge]]\n",
    );
    let found = changes(CAFE, &inserted);
    assert_eq!(found.added, ["signin>signin"]);
    assert!(found.removed.is_empty());
    assert_eq!(found.source.len(), 1);
    assert_eq!(found.source[0].op, ChangeOp::Add);
    // And the other way, it is the one edge that went.
    let back = changes(&inserted, CAFE);
    assert_eq!(back.removed, ["signin>signin"]);
    assert!(back.added.is_empty());

    let two =
        "[[edge]]\nfrom = \"queue\"\nto = \"bench\"\n\n[[edge]]\nfrom = \"bench\"\nto = \"test\"\n";
    let swapped =
        "[[edge]]\nfrom = \"bench\"\nto = \"test\"\n\n[[edge]]\nfrom = \"queue\"\nto = \"bench\"\n";
    let found = changes(CAFE, &edited(two, swapped));
    assert!(found.added.is_empty() && found.removed.is_empty());
    assert!(
        found.source.iter().all(|c| c.op == ChangeOp::Move),
        "{:?}",
        found.source
    );
    assert!(!found.source.is_empty());
}

#[test]
fn a_renamed_box_is_one_gone_and_one_new() {
    let renamed = CAFE.replace("home", "door");
    let found = changes(CAFE, &renamed);
    assert!(found.added.contains(&"door".to_owned()));
    assert!(found.removed.contains(&"home".to_owned()));
    assert!(
        found
            .source
            .iter()
            .any(|c| c.path == "box.door" && c.op == ChangeOp::Add)
    );
}

#[test]
fn the_comparison_leaves_the_verdict_alone() {
    let narrow = edited("label = \"Home\"", "label = \"Home\"\nwidth = 20");
    let plain = run("new.toml", narrow.as_bytes(), None, &OPTIONS).report;
    let compared = against(CAFE, &narrow);
    assert!(!compared.ok());
    assert_eq!(
        compared.findings().diagnostics.as_slice(),
        plain.findings().diagnostics.as_slice()
    );
    // An earlier version with findings is still laid out and compared.
    let repaired = against(&narrow, CAFE);
    assert!(repaired.ok());
    assert!(matches!(repaired.edits.changes, Comparison::Made(c) if !c.same));
    // A figure that does not parse has nothing to compare.
    let broken = against(CAFE, "nonsense =");
    assert_eq!(&broken.edits.changes, &Comparison::Impossible);
}

#[test]
fn an_earlier_version_that_cannot_be_used_is_s020() {
    for source in [
        Ok("".as_bytes()),
        Ok("not = toml =".as_bytes()),
        Ok("[figure]\nareas = \"a\"\n".as_bytes()),
        Err("no such file"),
    ] {
        let before = Before {
            name: "old.toml",
            source,
        };
        let report = run_against("new.toml", CAFE.as_bytes(), before, None, &OPTIONS).report;
        let codes: Vec<String> = report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| !d.code().is_reading_rule())
            .map(|d| d.code().to_string())
            .collect();
        assert_eq!(codes, ["S023"], "{source:?}");
        assert!(!report.ok());
        assert_eq!(&report.edits.changes, &Comparison::Impossible);
        validate(std::str::from_utf8(&encode(&report)).unwrap()).unwrap();
    }
}

/// Two series over four months, with a marked maximum.
const CHART: &str = r#"[figure]
title = "Visitors"
alt = "Monthly visitors."

[chart.visits]
x = "month"
y = { from = 0 }
series = [{ column = "people" }, { column = "members" }]
lines = [{ y = 800, label = "Target" }]
marks = [{ x = "max", series = "people", label = "Best" }]

[chart.visits.data]
month = ["2026-01", "2026-02", "2026-03", "2026-04"]
people = [310, 340, 980, 620]
members = [100, 120, 130, 140]
"#;

fn chart_edited(edits: &[(&str, &str)]) -> String {
    edits.iter().fold(CHART.to_owned(), |source, (from, to)| {
        assert!(source.contains(from), "{from}");
        source.replace(from, to)
    })
}

fn chart_changes(old: &str, new: &str) -> Changes {
    let report = against(old, new);
    validate(std::str::from_utf8(&encode(&report)).unwrap()).unwrap();
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    changes(old, new)
}

#[test]
fn a_chart_against_itself_has_no_changes() {
    let changes = chart_changes(CHART, CHART);
    assert!(changes.same, "{changes:?}");
    let data = changes.chart.unwrap();
    assert_eq!(data.series_same, ["people", "members"]);
}

#[test]
fn changed_values_are_counted_with_the_largest() {
    let new = chart_edited(&[("[310, 340, 980, 620]", "[320, 340, 1980, 640]")]);
    let changes = chart_changes(CHART, &new);
    assert!(!changes.same && changes.source.is_empty());
    let data = changes.chart.unwrap();
    assert_eq!((data.rows_added, data.rows_removed), (0, 0));
    let [people] = &data.values[..] else {
        panic!("{data:?}")
    };
    assert_eq!((people.changed, people.added, people.removed), (3, 0, 0));
    let most = people.largest.as_ref().unwrap();
    assert_eq!(
        (most.x.as_str(), most.before.as_str(), most.after.as_str()),
        ("Mar 2026", "980", "1,980")
    );
    assert_eq!(data.series_same, ["members"]);
    assert!(data.x.is_none() && data.y.is_some());
    let [mark] = &data.marks[..] else {
        panic!("{data:?}")
    };
    assert_eq!(
        (mark.before.value.as_str(), mark.after.value.as_str()),
        ("980", "1,980")
    );
}

#[test]
fn rows_series_and_lines_that_come_and_go_are_told() {
    // A row in front shifts every index; rows are matched by their x.
    let new = chart_edited(&[
        (r#"["2026-01", "#, r#"["2025-12", "2026-01", "#),
        ("[310, ", "[300, 310, "),
        ("[100, ", "[90, 100, "),
        (r#"{ column = "members" }"#, r#"{ column = "friends" }"#),
        ("members = [", "friends = ["),
        (
            r#"lines = [{ y = 800, label = "Target" }]"#,
            r#"lines = [{ y = 900, label = "Target" }]"#,
        ),
    ]);
    let changes = chart_changes(CHART, &new);
    let paths: Vec<&str> = changes.source.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "chart.visits.lines[0].y",
            "chart.visits.series[1]",
            "chart.visits.series[1]"
        ]
    );
    let data = changes.chart.unwrap();
    assert_eq!((data.rows_added, data.rows_removed), (1, 0));
    assert_eq!(data.series_added, ["friends"]);
    assert_eq!(data.series_removed, ["members"]);
    let [people] = &data.values[..] else {
        panic!("{data:?}")
    };
    assert_eq!((people.changed, people.added, people.removed), (0, 1, 0));
    assert_eq!(data.x.unwrap().after.from, "Dec 2025");
    assert!(data.marks.is_empty());
    assert!(
        changes
            .removed
            .iter()
            .any(|id| id == "visits.series[1].label")
    );
}

#[test]
fn bars_are_compared_by_their_names() {
    let bars = |x: &str, north: &str| {
        format!(
            "[figure]\ntitle = \"Fruit\"\nalt = \"Crates.\"\n\n[chart.harvest]\nkind = \
             \"bar\"\nx = \"fruit\"\nseries = [{{ column = \"north\" }}]\n\n\
             [chart.harvest.data]\nfruit = {x}\nnorth = {north}\n"
        )
    };
    let old = bars(r#"["Apples", "Pears", "Plums"]"#, "[128, 84, 46]");
    let new = bars(r#"["Plums", "Apples"]"#, "[46, 130]");
    let changes = chart_changes(&old, &new);
    let data = changes.chart.unwrap();
    assert_eq!((data.rows_added, data.rows_removed), (0, 1));
    let [north] = &data.values[..] else {
        panic!("{data:?}")
    };
    assert_eq!((north.changed, north.removed), (1, 1));
}

#[test]
fn a_chart_and_boxes_are_not_compared() {
    for (old, new) in [(CHART, CAFE), (CAFE, CHART)] {
        let report = against(old, new);
        let codes: Vec<String> = report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| !d.code().is_reading_rule())
            .map(|d| d.code().to_string())
            .collect();
        assert_eq!(codes, ["S023"]);
        assert_eq!(&report.edits.changes, &Comparison::Impossible);
    }
}

/// The columns of a range are compared as a series' are, though no line draws them.
#[test]
fn the_columns_of_a_range_are_compared() {
    let source = |high: &str| {
        format!(
            "[figure]\ntitle = \"T\"\nalt = \"T.\"\n[chart.c]\nx = \"t\"\nseries = [{{ column \
             = \"v\" }}]\nbands = [{{ y = [\"lo\", \"hi\"], label = \"Usual\" }}]\n\
             [chart.c.data]\nt = [1, 2, 3]\nv = [5, 5, 5]\nlo = [1, 1, 1]\nhi = [{high}]\n"
        )
    };
    let found = chart_changes(&source("8, 8, 8"), &source("8, 9, 8"));
    let values = found.chart.expect("a chart").values;
    let [hi] = values.as_slice() else {
        panic!("one column changed: {values:?}");
    };
    assert_eq!((hi.column.as_str(), hi.changed), ("hi", 1));
    let largest = hi.largest.as_ref().expect("a change");
    assert_eq!(
        (largest.before.as_str(), largest.after.as_str()),
        ("8", "9")
    );
}

const TIMELINE_BASE: &str = include_str!("fixtures/timeline-before-base.toml");
const TIMELINE_MOVED: &str = include_str!("fixtures/timeline-before-moved.toml");
const TIMELINE_ADDED_REMOVED: &str = include_str!("fixtures/timeline-before-added-removed.toml");

#[test]
fn a_timeline_against_itself_has_no_changes() {
    let report = against(TIMELINE_BASE, TIMELINE_BASE);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Comparison::Made(found) = &report.edits.changes else {
        panic!("expected changes");
    };
    assert!(found.same, "{found:?}");
    assert!(found.source.is_empty());
    assert!(found.added.is_empty() && found.removed.is_empty());
    assert!(found.moved.is_empty() && found.resized.is_empty() && found.routes.is_empty());
    let tl = found.timeline.as_ref().expect("timeline changes");
    assert!(tl.is_empty(), "{tl:?}");
}

#[test]
fn a_timeline_reports_moved_dates_and_what_followed() {
    let report = against(TIMELINE_BASE, TIMELINE_MOVED);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Comparison::Made(found) = &report.edits.changes else {
        panic!("expected changes");
    };
    assert!(!found.same);
    let tl = found.timeline.as_ref().expect("timeline changes");
    assert!(tl.items_added.is_empty() && tl.items_removed.is_empty());
    let second = tl.items.iter().find(|i| i.id == "second").expect("second");
    assert_eq!(second.dates.len(), 1);
    assert_eq!(
        (
            second.dates[0].field.as_str(),
            second.dates[0].before.as_str(),
            second.dates[0].after.as_str()
        ),
        ("to", "2027-03-12", "2027-03-19")
    );
    assert!(!second.by_label);
    let learn = tl.items.iter().find(|i| i.id == "learn").expect("learn");
    assert_eq!(learn.dates.len(), 2);
    // Unnamed point matched by lane, label and order.
    let loaves = tl
        .items
        .iter()
        .find(|i| i.id == "shop.first-loaves")
        .expect("unnamed point");
    assert!(loaves.by_label);
    assert_eq!(loaves.dates[0].field, "at");
    assert_eq!(loaves.dates[0].before, "2027-04-02");
    assert_eq!(loaves.dates[0].after, "2027-04-05");
}

#[test]
fn a_timeline_reports_added_removed_row_and_unnamed_item_changes() {
    let report = against(TIMELINE_BASE, TIMELINE_ADDED_REMOVED);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let Comparison::Made(found) = &report.edits.changes else {
        panic!("expected changes");
    };
    assert!(!found.same);
    let tl = found.timeline.as_ref().expect("timeline changes");
    assert_eq!(tl.items_added, ["clean"]);
    assert_eq!(tl.items_removed, ["first"]);
    // `clean` overlaps `second` in Fitters, pushing `clean` to row 2 (or `second` stays row 1).
    let stock = tl
        .items
        .iter()
        .find(|i| i.id == "shop.sell-old-stock")
        .expect("unnamed span");
    assert!(stock.by_label);
    assert_eq!(stock.dates.len(), 2);
    assert!(
        tl.matched_by_label
            .contains(&"shop.sell-old-stock".to_owned())
    );
    // Arrow `move.first>move.second` was removed.
    assert!(
        found
            .removed
            .iter()
            .any(|id| id == "move.first>move.second"),
        "{:?}",
        found.removed
    );

    // Row change: adding an overlapping span in `Bakers` pushes `learn` (which connects to lanes
    // below) from row 1 to row 2.
    let pushed = TIMELINE_BASE.replace(
        "  { id = \"learn\",",
        "  { id = \"prep\", lane = \"Bakers\", label = \"Prep\", from = \"2027-03-15\", to = \"2027-03-26\" },\n  { id = \"learn\",",
    );
    let row_report = against(TIMELINE_BASE, &pushed);
    assert!(
        row_report.ok(),
        "{:?}",
        row_report.findings().diagnostics.as_slice()
    );
    let Comparison::Made(row_found) = &row_report.edits.changes else {
        panic!("expected changes");
    };
    let row_tl = row_found.timeline.as_ref().expect("timeline changes");
    let learn = row_tl
        .items
        .iter()
        .find(|i| i.id == "learn")
        .expect("learn moved row");
    assert_eq!(learn.row, Some([1, 2]));
}

#[test]
fn a_timeline_and_diagram_are_not_compared() {
    let report = against(TIMELINE_BASE, CAFE);
    let codes: Vec<String> = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .map(|d| d.code().to_string())
        .collect();
    assert_eq!(codes, ["S023"]);
    assert_eq!(&report.edits.changes, &Comparison::Impossible);
}
