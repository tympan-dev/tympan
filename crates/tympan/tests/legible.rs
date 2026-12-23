//! How large the type is where a figure is shown (#191): said of every file of a size in pixels,
//! warned of at a width asked for, and held to where the figure states its page.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Boxes in a row under headings, wide enough that headings come under 8 pixels at 830.
fn wide() -> String {
    let areas = "a b c d e f g h i j";
    let mut figure = format!("[figure]\nareas = \"{areas}\"\n");
    for id in areas.split(' ') {
        figure.push_str(&format!(
            "\n[box.{id}]\nlabel = \"Lock {id}\"\nareas = \"{id}1\"\n\n[box.{id}1]\nlabel = \"Gate\"\n"
        ));
    }
    figure
}

fn scratch(name: &str, figure: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("f.toml"), figure).unwrap();
    dir
}

fn tympan(dir: &Path, arguments: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

fn codes(report: &Value) -> Vec<&str> {
    let found = report["diagnostics"].as_array().unwrap();
    found.iter().map(|d| d["code"].as_str().unwrap()).collect()
}

#[test]
fn a_width_asked_for_that_makes_type_small_is_warned_of_and_no_other() {
    let dir = scratch("legible-width", &wide());
    let own = tympan(&dir, &["render", "f.toml", "-o", "f.png"]);
    // At its own size only the older word about a page of 1000 is said.
    assert_eq!(codes(&own), ["W005"], "{own}");
    let shown = &own["artifacts"][0];
    assert_eq!(shown["type_px"]["heading"], 12.0, "{own}");
    assert_eq!(shown["type_px"]["label"], 17.0, "{own}");
    assert_eq!(shown["border_px"], 1.0, "{own}");

    let small = tympan(&dir, &["render", "f.toml", "-o", "f.png", "--width", "830"]);
    assert_eq!(small["ok"], true, "{small}");
    assert_eq!(codes(&small), ["W014"], "{small}");
    let message = small["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.starts_with("Shown 830 pixels wide, a container's heading is "),
        "{message}"
    );
    assert!(
        small["artifacts"][0]["type_px"]["heading"]
            .as_f64()
            .unwrap()
            < 8.0,
        "{small}"
    );

    // Twice the pixels of the same width is no larger to a reader.
    let twice = tympan(
        &dir,
        &[
            "render", "f.toml", "-o", "f.png", "--width", "830", "--scale", "2",
        ],
    );
    assert_eq!(codes(&twice), ["W014"], "{twice}");
    // The SVG has no size in pixels.
    let svg = tympan(&dir, &["render", "f.toml", "-o", "f.svg"]);
    assert_eq!(svg["artifacts"][0]["type_px"], Value::Null, "{svg}");
}

#[test]
fn a_figure_is_held_to_the_page_it_states() {
    let with =
        |target: &str| wide().replace("[figure]\n", &format!("[figure]\ntarget = {target}\n"));
    // The kit's floor is a warning.
    let dir = scratch("legible-page", &with("{ width_px = 830 }"));
    let report = tympan(&dir, &["check", "f.toml"]);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(codes(&report), ["W014"], "{report}");

    // The figure's own minimum is a requirement, with exact measurements.
    let dir = scratch("legible-own", &with("{ width_px = 830, min_px = 9 }"));
    let report = tympan(&dir, &["check", "f.toml"]);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(codes(&report), ["G011"], "{report}");
    let measured = &report["diagnostics"][0]["measurements"];
    let (has, may) = (
        measured["canvas_width"].as_f64().unwrap(),
        measured["widest_canvas"].as_f64().unwrap(),
    );
    assert!(has > may, "{report}");
    for fix in report["diagnostics"][0]["fixes"].as_array().unwrap() {
        assert_eq!(fix["result"]["ok"], true, "{report}");
    }

    // A figure narrower than its page is shown at its own size.
    let narrow = "[figure]\ntarget = { width_px = 830, min_px = 12 }\nareas = \"a\"\n\n\
                  [box.a]\nlabel = \"Weir\"\n";
    let dir = scratch("legible-narrow", narrow);
    assert_eq!(tympan(&dir, &["check", "f.toml"])["ok"], true);
}

#[test]
fn a_kit_states_its_own_floor() {
    let dir = scratch("legible-kit", &wide());
    fs::create_dir_all(dir.join("k")).unwrap();
    fs::write(
        dir.join("k/kit.toml"),
        "kit = 1\nname = \"small\"\nextends = \"tympan\"\nmin_px = 5\n",
    )
    .unwrap();
    let report = tympan(
        &dir,
        &[
            "render", "f.toml", "--kit", "k", "-o", "f.png", "--width", "830",
        ],
    );
    assert_eq!(codes(&report), ["W005"], "{report}");
}
