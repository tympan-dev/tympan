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
    found
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .filter(|&code| code != "W023")
        .collect()
}

#[test]
fn a_width_asked_for_that_makes_type_small_is_warned_of_and_no_other() {
    let dir = scratch("legible-width", &wide());
    let own = tympan(&dir, &["render", "f.toml", "-o", "f.png"]);
    // The file is natural size, but its default page is 830 pixels wide.
    assert_eq!(codes(&own), ["W014"], "{own}");
    let shown = &own["artifacts"][0];
    assert_eq!(shown["type_px"]["heading"], 11.0, "{own}");
    assert_eq!(shown["type_px"]["label"], 14.0, "{own}");
    assert_eq!(shown["border_px"], 1.0, "{own}");

    let small = tympan(&dir, &["render", "f.toml", "-o", "f.png", "--width", "830"]);
    assert_eq!(small["ok"], true, "{small}");
    assert_eq!(codes(&small), ["W014"], "{small}");
    let message = small["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.starts_with("Shown 830 pixels wide, a heading or table key is "),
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
    assert!(codes(&report).is_empty(), "{report}");
}

/// Scripts and the parts of a fraction are set smaller than their note by design: the note is
/// judged at its own size.
#[test]
fn a_script_is_not_small_type() {
    let figure = "[figure]\nmath = true\nareas = \"a b c d\"\n\n\
                  [box.a]\nlabel = \"Sluice\"\nnote = \"$x_i$\"\n\n\
                  [box.b]\nlabel = \"Weir\"\nnote = \"$\\\\frac{a}{b}$\"\n\n\
                  [box.c]\nlabel = \"Lock\"\n\n[box.d]\nlabel = \"Mill\"\n";
    let dir = scratch("legible-script", figure);
    let own = tympan(&dir, &["render", "f.toml", "-o", "f.png"]);
    assert_eq!(own["artifacts"][0]["type_px"]["note"], 12.0, "{own}");
    let canvas = own["canvas"]["width"].as_f64().unwrap();
    // Widths at which a note of 12 units is 10 pixels, and 7: a script of 9 units would be
    // under 8 at both.
    let shown = |share: f64| {
        let width = format!("{:.0}", canvas * share);
        tympan(
            &dir,
            &["render", "f.toml", "-o", "f.png", "--width", &width],
        )
    };
    let over = shown(10.0 / 12.0);
    assert!(!codes(&over).contains(&"W014"), "{over}");
    let under = shown(7.0 / 12.0);
    assert_eq!(codes(&under), ["W014"], "{under}");
    let message = under["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("a note is 6.9") || message.contains("a note is 7"),
        "{message}"
    );
    let note = under["artifacts"][0]["type_px"]["note"].as_f64().unwrap();
    assert!((6.5..7.5).contains(&note), "{under}");
}

/// The same on paper: G011 is about the note's own size, not its script's.
#[test]
fn a_script_is_not_small_type_on_paper() {
    let figure = "[figure]\nmath = true\nareas = \"a b\"\n\n\
                  [box.a]\nlabel = \"Sluice\"\nnote = \"$x_i$\"\n\n[box.b]\nlabel = \"Weir\"\n";
    let dir = scratch("legible-paper", figure);
    let own = tympan(&dir, &["check", "f.toml"]);
    let canvas = own["canvas"]["width"].as_f64().unwrap();
    // The width in millimetres at which a note of 12 units is `points` high, where 6 are asked
    // for: a script of 9 units would be under 6 at either.
    let placed = |points: f64| {
        // Lengths are held in 1024ths: an eighth of a millimetre is one.
        let mm = (points * canvas * 25.4 / (12.0 * 72.0) * 8.0).round() / 8.0;
        let target = format!("[figure]\ntarget = {{ width_mm = {mm}, min_pt = 6 }}");
        fs::write(dir.join("f.toml"), figure.replacen("[figure]", &target, 1)).unwrap();
        tympan(&dir, &["check", "f.toml"])
    };
    let over = placed(7.0);
    assert_eq!(over["ok"], true, "{over}");
    assert!(!codes(&over).contains(&"G011"), "{over}");
    let under = placed(5.0);
    assert_eq!(codes(&under), ["G011"], "{under}");
    let message = under["diagnostics"][0]["message"].as_str().unwrap();
    let said = message.split("smallest type is ").nth(1).unwrap();
    let points: f64 = said.split(' ').next().unwrap().parse().unwrap();
    assert!((4.8..5.2).contains(&points), "{message}");
}
