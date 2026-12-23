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
    let items = report["geometry"]["items"].as_array();
    let rect = items
        .into_iter()
        .flatten()
        .find(|item| item["id"].as_str() == Some(id))
        .map(|item| item["rect"].clone())
        .unwrap_or_default();
    (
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

/// A line runs level from a person to the box beside it, whatever that box's shape.
#[test]
fn a_person_stands_level_with_its_neighbour() {
    for shape in ["rectangle", "pill", "cylinder"] {
        let source = format!(
            "[figure]\nareas = \"who what\"\n[box.who]\nlabel = \"Gardener\"\nshape = \"person\"\n\
             [box.what]\nlabel = \"Ask\"\nshape = \"{shape}\"\n[[edge]]\nfrom = \"who\"\n\
             to = \"what\"\n"
        );
        let found = report(&source);
        assert_eq!(found["ok"], true, "{found}");
        let warned = found["diagnostics"].as_array().map_or(0, Vec::len);
        assert_eq!(warned, 0, "{shape}: {found}");
    }
}
