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

/// A loop on a cloud is refused with G017 naming the shapes that take one.
const LOOP: &str = r#"[figure]
areas = "s"
[box.s]
label = "Cloud"
shape = "cloud"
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
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code().to_string())
        .collect()
}

#[test]
fn a_line_goes_to_a_side_that_has_room() {
    assert!(
        codes(STORE).iter().all(
            |c| tympan_engine::Code::parse(c).is_some_and(tympan_engine::Code::is_reading_rule)
        )
    );
    assert!(
        codes(SHAPES).iter().all(
            |c| tympan_engine::Code::parse(c).is_some_and(tympan_engine::Code::is_reading_rule)
        )
    );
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
        .findings()
        .diagnostics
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
        found.contains("its left (`w`) side takes one line, a>s has it"),
        "{found}"
    );
    let foot = "[figure]\nareas = \"\"\"\n. d .\na . b\n\"\"\"\n[box.d]\nlabel = \"Slip\"\n\
                shape = \"document\"\n[box.a]\nlabel = \"One\"\n[box.b]\nlabel = \"Two\"\n\
                [[edge]]\nfrom = \"d\"\nto = \"a\"\nfrom_port = \"s\"\n\
                [[edge]]\nfrom = \"d\"\nto = \"b\"\nfrom_port = \"s\"\n";
    let found = said(foot);
    assert!(
        found.contains("its bottom (`s`) side takes one line, d>a has it"),
        "{found}"
    );
    let found = said(LOOP);
    assert!(found.contains("rectangle, pill, oval, circle"), "{found}");
}

#[test]
fn loops_work_on_pill_oval_circle_and_other_shapes() {
    for shape in [
        "pill", "oval", "circle", "cylinder", "queue", "hexagon", "diamond",
    ] {
        let solo = format!(
            "[figure]\nareas = \"idle\"\n[box.idle]\nlabel = \"Idle\"\nshape = \"{shape}\"\n\
             [[edge]]\nfrom = \"idle\"\nto = \"idle\"\n"
        );
        assert_eq!(codes(&solo), [""; 0], "solo loop on {shape}");
    }
    // Pill, oval and circle with a second edge on the same/adjacent side stay ok and apart.
    for shape in ["pill", "oval", "circle"] {
        let with_edge = format!(
            "[figure]\nareas = \"\"\"\ntop\nidle\n\"\"\"\n\
             [box.top]\nlabel = \"Start\"\n\
             [box.idle]\nlabel = \"Idle\"\nshape = \"{shape}\"\n\
             [[edge]]\nfrom = \"top\"\nto = \"idle\"\n\
             [[edge]]\nfrom = \"idle\"\nto = \"idle\"\nlabel = \"retry\"\n"
        );
        assert_eq!(codes(&with_edge), [""; 0], "loop + second edge on {shape}");
    }
    // Classic state machine: pill between two peers with a loop above and below.
    let state_machine = "[figure]\nareas = \"prev idle next\"\n\
                         [box.prev]\nlabel = \"Open\"\nshape = \"pill\"\n\
                         [box.idle]\nlabel = \"Idle\"\nshape = \"pill\"\n\
                         [box.next]\nlabel = \"Closed\"\nshape = \"pill\"\n\
                         [[edge]]\nfrom = \"prev\"\nto = \"idle\"\n\
                         [[edge]]\nfrom = \"idle\"\nto = \"next\"\n\
                         [[edge]]\nfrom = \"idle\"\nto = \"idle\"\nlabel = \"wait\"\n\
                         [[edge]]\nfrom = \"idle\"\nto = \"idle\"\nlabel = \"poll\"\nlane = \"below\"\n";
    assert!(
        codes(state_machine).iter().all(
            |c| tympan_engine::Code::parse(c).is_some_and(tympan_engine::Code::is_reading_rule)
        ),
        "pill state machine loops: {:?}",
        codes(state_machine)
    );
}

#[test]
fn a_document_takes_a_straight_line_at_its_bottom() {
    let source = "[figure]\nareas = \"\"\"\nproofs\npress\n\"\"\"\n\
                  [box.proofs]\nlabel = \"Proofs\"\nshape = \"document\"\n\
                  [box.press]\nlabel = \"Press hall\"\n\
                  [[edge]]\nfrom = \"proofs\"\nto = \"press\"\n";
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    let result = run("proofs.toml", source.as_bytes(), None, &options);
    assert!(
        result.report.ok(),
        "{:?}",
        result.report.findings().diagnostics.as_slice()
    );
    assert_eq!(result.report.findings().counts.error, 0);
    let json = serde_json::to_value(&result.report).expect("serialize report");
    let edges = json["geometry"]["routes"]
        .as_array()
        .expect("geometry.routes");
    let edge = edges
        .iter()
        .find(|e| e["id"] == "proofs>press")
        .expect("proofs>press edge");
    let points = edge["points"].as_array().expect("edge points");
    assert_eq!(
        points.len(),
        2,
        "expected a straight 2-point line, got {points:?}"
    );
    assert_eq!(points[0][0], points[1][0]);
}
