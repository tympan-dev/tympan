//! Where a trunk cannot be had and the figure draws without it, taking it out is offered (#350).

use tympan_engine::{Fix, Options, Want, fixes, run};

fn report(source: &str) -> tympan_engine::Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options).report
}

/// Whether a fix takes a `trunk` key out.
fn unbundles(fix: &Fix) -> bool {
    fix.edits().iter().any(|e| e.path.ends_with(".trunk"))
}

#[test]
fn a_trunk_that_cannot_be_had_is_offered_as_separate_lines_after_a_fix_that_keeps_it() {
    let source = include_str!("fixtures/trunk-fix.toml");
    let found = report(source);
    let offered = found
        .findings()
        .diagnostics
        .iter()
        .map(|d| &d.fixes)
        .find(|f| !f.is_empty())
        .map(Vec::as_slice)
        .unwrap_or_default();
    let which: Vec<bool> = offered.iter().map(unbundles).collect();
    assert_eq!(which, [false, true], "{found:?}");
    // Every `trunk` of the figure goes, and what is offered is what was run.
    let edits = offered.last().map(|f| f.edits()).unwrap_or_default();
    let fixed = fixes::apply(source, edits).unwrap_or_default();
    assert!(!fixed.contains("trunk"), "{fixed}");
    assert!(report(&fixed).sound(), "{fixed}");
}

#[test]
fn a_trunk_is_not_taken_out_where_that_would_not_help() {
    let found = report(include_str!("fixtures/trunk-no-fix.toml"));
    assert!(!found.ok());
    let mut every = found.findings().diagnostics.iter().flat_map(|d| &d.fixes);
    assert!(!every.any(unbundles), "{found:?}");
}
