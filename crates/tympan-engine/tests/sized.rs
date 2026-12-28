//! Boxes of the shapes that are sized from their words.

use serde_json::Value;
use tympan_engine::{Options, Want, run};

const FLOW: &str = r#"[figure]
areas = """
check shelf
"""
[box.check]
label = "In stock?"
shape = "diamond"
[box.shelf]
label = "Shelf"
[[edge]]
from = "check"
to = "shelf"
"#;

fn report(source: &str) -> Value {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    let report = run("f.toml", source.as_bytes(), None, &options).report;
    serde_json::to_value(&report).unwrap_or_default()
}

/// The width and height of a box.
fn size(report: &Value, id: &str) -> (f64, f64) {
    let (_, width, height) = placed(report, id);
    (width, height)
}

/// The top, width and height of an item.
fn placed(report: &Value, id: &str) -> (f64, f64, f64) {
    let items = report["geometry"]["items"].as_array();
    let rect = items
        .into_iter()
        .flatten()
        .find(|item| item["id"].as_str() == Some(id))
        .map(|item| item["rect"].clone())
        .unwrap_or_default();
    (
        rect["y"].as_f64().unwrap_or_default(),
        rect["width"].as_f64().unwrap_or_default(),
        rect["height"].as_f64().unwrap_or_default(),
    )
}

/// The box beside a diamond is not made as tall as it, and the line between them is level.
#[test]
fn a_tall_shape_does_not_stretch_its_row() {
    let found = report(FLOW);
    assert_eq!(found["ok"], true, "{found}");
    assert!(size(&found, "shelf").1 * 1.5 < size(&found, "check").1);
}

/// A side the author leaves free grows until the diamond holds its words; two fixed sides that
/// cannot hold them are refused, with the size that does.
#[test]
fn a_fixed_diamond_grows_its_free_side_or_is_refused() {
    let narrow = FLOW.replace("shape = \"diamond\"", "shape = \"diamond\"\nwidth = 140");
    let found = report(&narrow);
    assert_eq!(found["ok"], true, "{found}");
    assert!((size(&found, "check").0 - 140.0).abs() < 0.5);
    assert!(size(&found, "check").1 > size(&report(FLOW), "check").1);
    let both = narrow.replace("width = 140", "width = 100\nheight = 40");
    let found = report(&both);
    assert_eq!(found["diagnostics"][0]["code"], "G010", "{found}");
}

/// The vertical middle of a person card (`headroom = 0`).
fn seat(report: &Value, id: &str) -> f64 {
    let (top, _, height) = placed(report, id);
    top + height / 2.0
}

/// A line runs level from a person to the box beside it, whatever that box's shape: the body
/// stands on the middle of the row.
#[test]
fn a_person_stands_level_with_its_neighbour() {
    for shape in ["rectangle", "pill", "cylinder", "diamond"] {
        let source = format!(
            "[figure]\ntitle = \"Borrowing\"\nareas = \"who what\"\n[box.who]\n\
             label = \"Gardener\"\nshape = \"person\"\n[box.what]\nlabel = \"Ask\"\n\
             shape = \"{shape}\"\n[[edge]]\nfrom = \"who\"\nto = \"what\"\n"
        );
        let found = report(&source);
        assert_eq!(found["ok"], true, "{found}");
        let warned = found["diagnostics"].as_array().map_or(0, Vec::len);
        assert_eq!(warned, 0, "{shape}: {found}");
        let (top, _, height) = placed(&found, "what");
        let middle = top + height / 2.0;
        assert!(
            (seat(&found, "who") - middle).abs() <= 1.0,
            "{shape}: {found}"
        );
    }
}

/// The row of a person takes the room for its head, so that it stays clear of what is above.
#[test]
fn a_person_alone_in_a_first_row_stays_under_the_title() {
    let source = "[figure]\ntitle = \"Borrowing\"\nareas = \"who\"\n[box.who]\n\
                  label = \"Gardener\"\nshape = \"person\"\n";
    let found = report(source);
    assert_eq!(found["ok"], true, "{found}");
    let (title, _, title_height) = placed(&found, "figure.title");
    let (top, _, _) = placed(&found, "who");
    assert!(top - (title + title_height) >= 16.0, "{found}");
}

/// A cloud is never stretched: a wide cell leaves room beside it, and its width stays between
/// 1.7 and 2.6 times its height whatever the words.
#[test]
fn a_cloud_keeps_its_proportion() {
    for label in ["A", "Public network", "The internet at large"] {
        let source = format!(
            "[figure]\nareas = \"\"\"\nnet\nwide\n\"\"\"\n[box.net]\nlabel = \"{label}\"\n\
             shape = \"cloud\"\n[box.wide]\nlabel = \"A box much wider than any cloud above it here\"\n"
        );
        let found = report(&source);
        assert_eq!(found["ok"], true, "{found}");
        let (width, height) = size(&found, "net");
        let times = width / height;
        assert!((1.65..=2.65).contains(&times), "{label}: {times}");
    }
}

/// Words too long for one line of a cloud are refused, with the label broken as a tried fix.
#[test]
fn a_cloud_refuses_a_long_line_and_breaks_it() {
    let source = "[figure]\nwrap = false\nareas = \"net\"\n[box.net]\n\
                  label = \"A very much longer line than any cloud holds\"\nshape = \"cloud\"\n";
    let found = report(source);
    let first = &found["diagnostics"][0];
    assert_eq!(first["code"], "G010", "{found}");
    let value = first["fixes"][0]["edits"][0]["value"]
        .as_str()
        .unwrap_or_default();
    assert!(value.contains("\\n"), "{found}");
}

/// Every shape refuses words too long for the width it is fixed at, and the first fix offered
/// mends it. The shapes sized from their words are also refused at two fixed sizes, and offered
/// both at once.
#[test]
fn every_shape_refuses_a_label_too_large_for_it() {
    let shapes = [
        ("cylinder", "G004"),
        ("document", "G004"),
        ("hexagon", "G004"),
        ("queue", "G004"),
        ("person", "G004"),
        ("diamond", "G010"),
        ("pill", "G010"),
        ("oval", "G010"),
        ("circle", "G010"),
        ("cloud", "G010"),
    ];
    for (shape, code) in shapes {
        let one = format!(
            "[figure]\nwrap = false\nareas = \"a\"\n[box.a]\nlabel = \"Keeper of the long ledger\"\n\
             shape = \"{shape}\"\nwidth = 60\n"
        );
        let found = report(&one);
        assert_eq!(found["diagnostics"][0]["code"], code, "{shape}: {found}");
        let fix = &found["diagnostics"][0]["fixes"][0];
        assert_eq!(fix["result"]["ok"], true, "{shape}: {found}");
        if code == "G004" {
            continue;
        }
        let found = report(&format!("{one}height = 30\n"));
        let fix = &found["diagnostics"][0]["fixes"][0];
        assert_eq!(fix["result"]["ok"], true, "{shape}: {found}");
        assert_eq!(fix["edits"][0]["path"], "box.a.width", "{shape}: {found}");
        assert_eq!(fix["edits"][1]["path"], "box.a.height", "{shape}: {found}");
    }
}

/// Two boxes one above the other: a diamond labelled `first`, and one of the keys `second`.
fn two(first: &str, second: &str) -> Value {
    report(&format!(
        "[figure]\nareas = \"\"\"\na\nb\n\"\"\"\n[box.a]\nlabel = \"{first}\"\n\
         shape = \"diamond\"\n[box.b]\n{second}\n"
    ))
}

fn column(second: &str) -> Value {
    two("Can you swim?", second)
}

/// Diamonds of one column take one height when doing so does not make any diamond wider than
/// 2.2 to 1, and each keeps its own width (no horizontal stretching). A box of another shape is
/// left alone. A height or width the author chose is kept.
#[test]
fn diamonds_in_a_column_take_one_height() {
    let found = column("label = \"Tide up?\"\nshape = \"diamond\"");
    assert_eq!(found["ok"], true, "{found}");
    let (wa, ha) = size(&found, "a");
    let (wb, hb) = size(&found, "b");
    assert_eq!(ha, hb, "{found}");
    assert!(wa > wb, "diamonds do not stretch to column width: {found}");
    assert!(wa / ha <= 2.201 && wb / hb <= 2.201, "{found}");
    let oval = column("label = \"Tide up?\"\nshape = \"oval\"");
    assert!(size(&oval, "a").1 > size(&found, "a").1, "{oval}");
    // A long question beside "Go?": the one height is above the lowest, so that the long one
    // stays within 2.2 to 1.
    let go = two(
        "Go?",
        "label = \"Has the ferry for the far island left the harbour yet today?\"\n\
         shape = \"diamond\"",
    );
    let alone = two("Go?", "label = \"Go?\"\nshape = \"diamond\"");
    assert_eq!(go["ok"], true, "{go}");
    assert_eq!(size(&go, "a").1, size(&go, "b").1, "{go}");
    assert!(size(&go, "b").0 / size(&go, "b").1 <= 2.201, "{go}");
    assert!(size(&go, "a").1 > size(&alone, "a").1 * 1.5, "{go}");

    // A chosen height is kept, and the other takes it.
    let chosen = column("label = \"Tide up?\"\nshape = \"diamond\"\nheight = 200");
    assert!((size(&chosen, "b").1 - 200.0).abs() < 0.5, "{chosen}");
    assert_eq!(size(&chosen, "a").1, size(&chosen, "b").1, "{chosen}");
    // Not where the other cannot hold its words at it without growing past the limit.
    let low = column("label = \"Tide up?\"\nshape = \"diamond\"\nheight = 60");
    assert!((size(&low, "b").1 - 60.0).abs() < 0.5, "{low}");
    assert!(size(&low, "a").1 > 80.0, "{low}");
    // A chosen width is kept, and the height goes up until it holds there.
    let narrow = column("label = \"Tide up?\"\nshape = \"diamond\"\nwidth = 230");
    assert_eq!(narrow["ok"], true, "{narrow}");
    assert_eq!(size(&narrow, "a").1, size(&narrow, "b").1, "{narrow}");
}
