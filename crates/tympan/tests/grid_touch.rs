//! A symbol and words that come to touch at a snapped width are never `ok` (#208), and a kit
//! with no side padding still parts them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// No room at the sides of a box, and no quantized width scale.
const KIT: &str = "kit = 1\nname = \"tight\"\nextends = \"tympan\"\n\n\
                   [box.plain]\nradius = 8\nstroke = 1\npadding = [12, 0]\nwidths = []\n\n\
                   [box.container]\nradius = 8\nstroke = 1\npadding = [12, 0]\n";

/// A container whose heading has a symbol beside its label and note.
const CONTAINER: &str = "[figure]\nareas = \"group\"\n\n[box.group]\nlabel = \"Jars\"\n\
                         note = \"Jars\"\nsymbol = \"screen\"\nheading = \"sw\"\nareas = \"a\"\n\n\
                         [box.a]\nlabel = \"Lids\"\n";

fn scratch(name: &str, figure: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("k")).unwrap();
    fs::write(dir.join("k/kit.toml"), KIT).unwrap();
    fs::write(dir.join("f.toml"), figure).unwrap();
    dir
}

fn leaf(symbol: &str, label: &str) -> String {
    format!("[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"{label}\"\nsymbol = \"{symbol}\"\n")
}

fn render(dir: &Path, width: u32) -> Value {
    let width = width.to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args([
            "render",
            "f.toml",
            "--kit",
            "k",
            "-o",
            "f.png",
            "--width",
            &width,
            "--upscale",
        ])
        .current_dir(dir)
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The report refuses the width, and says that it is the symbol of `id`.
fn refuses(report: &Value, id: &str) {
    assert_eq!(report["ok"], false, "{report}");
    let said = format!("brings the symbol of box '{id}' onto its border or its text");
    let found = report["diagnostics"].as_array().unwrap();
    assert!(
        found
            .iter()
            .any(|d| d["code"] == "X002" && d["message"].as_str().unwrap().contains(&said)),
        "{report}"
    );
}

#[test]
fn a_symbol_that_comes_to_touch_on_the_grid_is_refused_in_a_box_and_in_a_container() {
    let dir = scratch("touch-leaf", &leaf("screen", "Lids"));
    refuses(&render(&dir, 150), "a");
    let dir = scratch("touch-container", CONTAINER);
    refuses(&render(&dir, 500), "group");
}

#[test]
fn a_kit_with_no_side_padding_still_parts_a_symbol_from_its_words() {
    for (name, label) in [("queue", "jam"), ("store", "Jars")] {
        let dir = scratch(&format!("touch-gap-{name}"), &leaf(name, label));
        let report = render(&dir, 100);
        assert_eq!(report["ok"], true, "{name}: {report}");
    }
    // Four units stand between the symbol's room and the words'.
    let dir = scratch("touch-gap", &leaf("store", "Jars"));
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(["check", "f.toml", "--kit", "k", "--geometry"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let items = report["geometry"]["items"].as_array().unwrap();
    let rect = |id: &str| &items.iter().find(|i| i["id"] == id).unwrap()["rect"];
    let border = 1.0;
    let words = rect("a.label")["x"].as_f64().unwrap() - rect("a")["x"].as_f64().unwrap();
    assert!(words >= border + 22.0 + 4.0, "{words}: {report}");
}
