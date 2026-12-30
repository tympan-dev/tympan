//! W018: a line that crowds words which are not its own, a title or a heading within the
//! clearance of it, or an edge's label no nearer to its own line than to another (#261). The
//! move the message gives is offered when it was tried.

use tympan_engine::fixes::apply;
use tympan_engine::{Options, Want, run};
use tympan_model::diag::{Code, Diagnostic};

fn check(source: &str) -> Vec<Diagnostic> {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    assert!(outcome.report.ok(), "{:?}", outcome.report);
    outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .cloned()
        .collect()
}

/// The one warning of the source, which says `said`, and whose fix leaves nothing to say.
fn warned_and_mended(source: &str, said: &str) {
    let found = check(source);
    let [warning] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(warning.code(), Code::W018);
    assert!(warning.message.contains(said), "{}", warning.message);
    let fixed = warning
        .fixes
        .first()
        .and_then(|fix| apply(source, fix.edits()));
    let fixed = fixed.unwrap_or_else(|| panic!("no fix: {warning:?}"));
    assert_eq!(check(&fixed), [], "{fixed}");
}

/// Two boxes are moved down together: one alone would leave them unlevel.
#[test]
fn a_line_under_the_title_is_moved_away() {
    let source = include_str!("fixtures/w018-title.toml");
    warned_and_mended(
        source,
        "The title is 9 units from the line of 'till>kitchen'",
    );
    let found = check(source);
    let edits = found
        .first()
        .and_then(|d| d.fixes.first())
        .map(|f| f.edits().len());
    assert_eq!(edits, Some(2), "{found:?}");
}

#[test]
fn a_line_by_a_heading_is_moved_away() {
    let source = include_str!("fixtures/w018-heading.toml");
    warned_and_mended(source, "The heading of 'room' is 5.9 units");
    // Just inside the clearance of 10 warns, just outside is quiet.
    assert_eq!(check(&source.replace("-34", "-30")).len(), 1);
    assert_eq!(check(&source.replace("-34", "-29")), []);
}

#[test]
fn a_label_as_near_to_another_line_is_brought_to_its_own() {
    let source = include_str!("fixtures/w018-label.toml");
    warned_and_mended(source, "The label of 'a>b~2' is");
    // Nearer to its own than to the other, however near the other is.
    assert_eq!(check(&source.replace("-9]", "-7]")).len(), 1);
    assert_eq!(check(&source.replace("-9]", "-6]")), []);
}

/// The placer of the labels of the ends keeps off other lines where it can; where it cannot,
/// the other line is what there is to move.
#[test]
fn a_label_of_an_end_that_cannot_be_helped_is_said() {
    let source = include_str!("fixtures/w018-end.toml");
    warned_and_mended(
        source,
        "move that line 2 units up, as a label of an end has no offset",
    );
}
