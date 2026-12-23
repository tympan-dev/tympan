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
    let Comparison::Made(changes) = report.changes() else {
        panic!("{:?}", report.diagnostics());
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
    for id in ["queue", "bench", "test", "home", "edge[3]"] {
        assert!(followed[0].ids.iter().any(|i| i == id), "{id}");
    }
    assert!(
        found
            .resized
            .iter()
            .any(|r| r.id == "edge[0].label" && r.named)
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
    let back = found.routes.iter().find(|r| r.id == "edge[4]").unwrap();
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
    assert_eq!(found.added, ["edge[0]"]);
    assert!(found.removed.is_empty());
    assert_eq!(found.source.len(), 1);
    assert_eq!(found.source[0].op, ChangeOp::Add);
    // And the other way, it is the one edge that went.
    let back = changes(&inserted, CAFE);
    assert_eq!(back.removed, ["edge[0]"]);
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
    assert_eq!(compared.diagnostics(), plain.diagnostics());
    // An earlier version with findings is still laid out and compared.
    let repaired = against(&narrow, CAFE);
    assert!(repaired.ok());
    assert!(matches!(repaired.changes(), Comparison::Made(c) if !c.same));
    // A figure that does not parse has nothing to compare.
    let broken = against(CAFE, "nonsense =");
    assert_eq!(broken.changes(), &Comparison::Impossible);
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
            .diagnostics()
            .iter()
            .map(|d| d.code().to_string())
            .collect();
        assert_eq!(codes, ["S023"], "{source:?}");
        assert!(!report.ok());
        assert_eq!(report.changes(), &Comparison::Impossible);
        validate(std::str::from_utf8(&encode(&report)).unwrap()).unwrap();
    }
}
