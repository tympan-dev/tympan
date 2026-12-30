//! The placing loop moves on: a line is given up once.

use std::collections::BTreeSet;

use tympan_engine::{Options, Want, run};

fn refused_once(source: &str) {
    let options = Options {
        theme: "light",
        want: Want::ReportOnly,
        geometry: false,
    };
    let report = run("f.toml", source.as_bytes(), None, &options).report;
    assert!(!report.ok(), "{report:?}");
    assert!(
        report.findings().diagnostics.len() <= 5,
        "{}",
        report.findings().diagnostics.len()
    );
    let mut given_up = BTreeSet::new();
    for diagnostic in report.findings().diagnostics.as_slice() {
        if diagnostic.code().to_string() == "G012" {
            let edge = diagnostic.subjects.first().and_then(|s| s.path.clone());
            assert!(given_up.insert(edge), "{report:?}");
        }
    }
}

#[test]
fn a_line_with_waypoints_beside_a_nudged_box_is_given_up_once() {
    refused_once(include_str!("fixtures/g012-nudged-via.toml"));
    refused_once(include_str!("fixtures/g012-nudged-loop.toml"));
}
