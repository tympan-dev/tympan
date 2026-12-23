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

/// The middle of a person's body, under a head 28 units high and 4 of air.
fn seat(report: &Value, id: &str) -> f64 {
    let (top, _, height) = placed(report, id);
    top + 32.0 + (height - 32.0) / 2.0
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
