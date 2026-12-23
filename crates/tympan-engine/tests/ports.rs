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
