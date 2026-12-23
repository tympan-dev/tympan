//! Lines keep to the places a box's outline has for them.

use tympan_engine::{Options, Want, run};

/// Three lines into a store from above, one out below, and one back from a document.
const STORE: &str = r#"[figure]
title = "Into a store"
areas = """
web  kiosk  desk
.    store  .
.    sheet  .
"""
[box.web]
label = "Web"
[box.kiosk]
label = "Kiosk"
[box.desk]
label = "Desk"
[box.store]
label = "Bookings"
shape = "cylinder"
[box.sheet]
label = "Day sheet"
shape = "document"
[[edge]]
from = "web"
to = "store"
[[edge]]
from = "kiosk"
to = "store"
[[edge]]
from = "desk"
to = "store"
[[edge]]
from = "store"
to = "sheet"
[[edge]]
from = "sheet"
to = "web"
"#;

/// Lines round a hexagon, a queue and a document, whose foot takes none.
const SHAPES: &str = r#"[figure]
areas = """
a  hex    q
b  .      doc
"""
[box.a]
label = "Intake"
[box.hex]
label = "Sort"
shape = "hexagon"
[box.q]
label = "Jobs waiting"
shape = "queue"
[box.b]
label = "Errors"
[box.doc]
label = "Report"
shape = "document"
[[edge]]
from = "a"
to = "hex"
[[edge]]
from = "hex"
to = "q"
[[edge]]
from = "b"
to = "hex"
[[edge]]
from = "b"
to = "doc"
label = "weekly"
[[edge]]
from = "q"
to = "doc"
[[edge]]
from = "doc"
to = "hex"
"#;

/// A loop needs two sides that take a line by their corner, which a cylinder lacks.
const LOOP: &str = r#"[figure]
areas = "s"
[box.s]
label = "Store"
shape = "cylinder"
[[edge]]
from = "s"
to = "s"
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
fn a_line_goes_to_a_side_that_has_room() {
    assert_eq!(codes(STORE), [""; 0]);
    assert_eq!(codes(SHAPES), [""; 0]);
}

#[test]
fn a_line_with_nowhere_to_end_is_refused_before_it_is_drawn() {
    assert_eq!(codes(LOOP), ["G017"]);
}

/// What the one diagnostic of `source` says.
fn said(source: &str) -> String {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
        .report
        .diagnostics()
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

/// The refusal names the side, and the edge that holds its point.
#[test]
fn a_refusal_names_the_side_and_who_has_it() {
    let two = "[figure]\nareas = \"\"\"\na .\n. s\nb .\n\"\"\"\n[box.a]\nlabel = \"One\"\n\
               [box.b]\nlabel = \"Two\"\n[box.s]\nlabel = \"Store\"\nshape = \"diamond\"\n\
               [[edge]]\nfrom = \"a\"\nto = \"s\"\nto_port = \"w\"\n\
               [[edge]]\nfrom = \"b\"\nto = \"s\"\nto_port = \"w\"\n";
    let found = said(two);
    assert!(
        found.contains("its left (`w`) side takes one line, edge[0] has it"),
        "{found}"
    );
    let foot = "[figure]\nareas = \"\"\"\nd\nb\n\"\"\"\n[box.d]\nlabel = \"Slip\"\n\
                shape = \"document\"\n[box.b]\nlabel = \"Two\"\n\
                [[edge]]\nfrom = \"d\"\nto = \"b\"\nfrom_port = \"s\"\n";
    let found = said(foot);
    assert!(
        found.contains("its bottom (`s`) side takes no such line"),
        "{found}"
    );
    let found = said(LOOP);
    assert!(
        found.contains("top (`n`) and bottom (`s`) sides"),
        "{found}"
    );
}
