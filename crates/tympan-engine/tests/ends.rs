//! Labels next to the ends of a line.

use tympan_engine::{Options, Want, run};

/// Ends and middles together, on a straight line, an upright one and a bent one.
const RECORDS: &str = r#"[figure]
title = "Library records"
areas = """
member  loan
.       copy
shelf   .
"""
[box.member]
label = "Member"
[box.loan]
label = "Loan"
[box.copy]
label = "Copy"
[box.shelf]
label = "Shelf"
[[edge]]
from = "member"
to = "loan"
label = "takes out"
from_label = "1"
to_label = "0..*"
[[edge]]
from = "loan"
to = "copy"
from_label = "0..*"
to_label = "exactly one"
[[edge]]
from = "shelf"
to = "copy"
label = "holds"
from_label = "1"
to_label = "0..*"
"#;

/// Two lines between neighbours, with labels at both ends of one.
const PORTS: &str = r#"[figure]
areas = """
a b
"""
[box.a]
label = "Primary"
[box.b]
label = "Replica"
[[edge]]
from = "a"
to = "b"
from_label = ":5432"
to_label = ":5433"
[[edge]]
from = "b"
to = "a"
from_label = "ack"
"#;

fn codes(source: &str) -> Vec<String> {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
        .report
        .diagnostics()
        .iter()
        .map(|d| d.code().to_string())
        .collect()
}

#[test]
fn end_labels_find_clear_places() {
    assert_eq!(codes(RECORDS), [""; 0]);
    assert_eq!(codes(PORTS), [""; 0]);
}

#[test]
fn an_allow_can_name_an_end_label() {
    let allow =
        "[[allow]]\ncode = \"G005\"\nitems = [\"edge[0].to_label\", \"a\"]\nreason = \"test\"\n";
    assert_eq!(codes(&format!("{PORTS}\n{allow}")), ["A001"]);
}
