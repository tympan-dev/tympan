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
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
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
        "[[allow]]\ncode = \"G005\"\nitems = [\"a>b.to_label\", \"a\"]\nreason = \"test\"\n";
    assert_eq!(codes(&format!("{PORTS}\n{allow}")), ["A001"]);
}

/// Where each label of an edge stands, by its id.
fn labels(source: &str) -> Vec<(String, f64, f64)> {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    let report = run("f.toml", source.as_bytes(), None, &options).report;
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let json = serde_json::to_value(&report).unwrap_or_default();
    let items = json["geometry"]["items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    items
        .iter()
        .filter_map(|item| {
            let id = item["id"].as_str()?;
            let x = item["rect"]["x"].as_f64()?;
            let width = item["rect"]["width"].as_f64()?;
            (id.contains('>') && id.ends_with("label")).then(|| (id.to_owned(), x, width))
        })
        .collect()
}

/// A loop whose label once stood in the figure's padding, a hair from the canvas edge.
#[test]
fn a_label_keeps_out_of_the_padding() {
    let found = labels(
        "[figure]\nareas = \"species\"\n[box.species]\nlabel = \"Species\"\nwidth = 142\n\
         note = \"latin name\\nfamily\\nhow it sleeps\"\n[[edge]]\nfrom = \"species\"\n\
         to = \"species\"\nlabel = \"subspecies of\"\nfrom_port = \"n\"\nto_port = \"e\"\n\
         from_label = \"0..*\"\nto_label = \"0..1\"\n",
    );
    assert_eq!(found.len(), 3);
    assert!(found.iter().all(|(_, x, _)| *x >= 28.0), "{found:?}");
}

/// An upright line with a head at its start, in a gap too tight for the name to stand in the
/// middle with both ends beside it: all three still take one side.
#[test]
fn the_three_labels_of_a_line_take_one_side() {
    let found = labels(
        "[figure]\nareas = \"\"\"\nrack\njar\n\"\"\"\nrow_gap = 88\n[box.rack]\n\
         label = \"Accession\"\n[box.jar]\nlabel = \"Jar\"\n[[edge]]\nfrom = \"rack\"\n\
         to = \"jar\"\nlabel = \"fills\"\nfrom_label = \"1\"\nto_label = \"1..*\"\n\
         from_head = \"diamond\"\nto_head = \"none\"\n",
    );
    assert_eq!(found.len(), 3);
    let first = found.first().map_or(0.0, |f| f.1);
    assert!(
        found.iter().all(|(_, x, _)| (x - first).abs() < 3.0),
        "{found:?}"
    );
}
