//! A round corner is judged for what its box holds; what a neighbour paints over it is a fault of
//! where the two stand, and is said as that (#359).

use tympan_engine::{Options, Report, Want, run};

const NEIGHBOUR: &str = include_str!("fixtures/g003-round-corner-of-a-neighbour.toml");
const OWN: &str = include_str!("fixtures/k009-round-corner.toml");

fn checked(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

/// Each finding's code and the ids it is about.
fn found(source: &str) -> Vec<(String, Vec<String>)> {
    let report = checked(source);
    let of = |d: &tympan_engine::Diagnostic| {
        let ids = d.subjects.iter().filter_map(|s| s.id.clone()).collect();
        (d.code().to_string(), ids)
    };
    report.findings().diagnostics.iter().map(of).collect()
}

#[test]
fn a_box_over_its_neighbours_corner_is_too_near_it() {
    let found = found(NEIGHBOUR);
    assert!(found.iter().all(|(code, _)| code != "K009"), "{found:?}");
    let both = vec!["a".to_owned(), "b".to_owned()];
    assert!(found.contains(&("G003".to_owned(), both)), "{found:?}");
}

#[test]
fn what_a_box_holds_across_its_own_corner_is_still_refused() {
    let found = found(OWN);
    assert_eq!(found, [("K009".to_owned(), vec!["crate".to_owned()])]);
}

/// Where exceptions let the two stand so, what one paints is still not drawn across the other's
/// corner.
#[test]
fn exceptions_do_not_let_ink_over_a_corner() {
    let allow = |code: &str, items: &str| {
        format!("\n[[allow]]\ncode = \"{code}\"\nitems = [{items}]\nreason = \"meant\"\n")
    };
    let excused = [
        NEIGHBOUR.to_owned(),
        allow("G003", "\"a\", \"b\""),
        allow("G005", "\"a.label\", \"b\""),
        allow("G005", "\"a.label\", \"b.label\""),
        allow("G005", "\"b.label\", \"a\""),
    ]
    .concat();
    let report = checked(&excused);
    assert!(
        !report.ok() && report.findings().diagnostics.len() == 1,
        "{report:?}"
    );
    let only = &report.findings().diagnostics[0];
    assert_eq!(only.code().to_string(), "K009");
    assert!(
        only.message
            .contains("'b.label' is drawn across the round corner of the border of 'a'"),
        "{}",
        only.message
    );
}
