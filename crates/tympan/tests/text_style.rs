//! A kit that had a box style named `text` before the built-in kit did (K010): the tried fix
//! keeps the boxes it drew.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

const FIGURE: &str = "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"Lids\"\nstyle = \"text\"\n";
const KIT: &str = "kit = 1\nname = \"house\"\nextends = \"tympan\"\n\n[box.text]\nradius = 6\n\
                   stroke = 1\npadding = [8, 12]\n";

fn check(dir: &Path) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tympan"));
    command
        .args(["check", "f.toml", "--kit", "k", "--geometry"])
        .current_dir(dir);
    serde_json::from_slice(&command.output().unwrap().stdout).unwrap()
}

#[test]
fn a_kit_with_a_text_style_of_its_own_is_told_and_the_fix_keeps_its_boxes() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("text-style");
    fs::create_dir_all(dir.join("k")).unwrap();
    fs::write(dir.join("f.toml"), FIGURE).unwrap();
    fs::write(dir.join("k/kit.toml"), KIT).unwrap();
    let refused = check(&dir);
    let found = refused["diagnostics"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{refused}");
    assert_eq!(found[0]["code"], "K010", "{refused}");
    let fix = &found[0]["fixes"][0];
    assert_eq!(fix["result"]["ok"], true, "{refused}");
    assert_eq!(fix["edits"][0]["value"], "\"rectangle\"", "{refused}");

    // The edit, applied to the kit as the report says.
    let edit = &fix["edits"][0];
    let at = |n: usize| usize::try_from(edit["span"][n].as_u64().unwrap()).unwrap();
    let text = edit["text"].as_str().unwrap();
    let mended = [&KIT[..at(0)], text, &KIT[at(1)..]].concat();
    assert!(
        mended.contains("[box.text]\nshape = \"rectangle\"\n"),
        "{mended}"
    );
    fs::write(dir.join("k/kit.toml"), mended).unwrap();
    let report = check(&dir);
    assert_eq!(report["ok"], true, "{report}");

    // Under this kit a figure's words without a box are K003, since its `text` is a box.
    fs::write(dir.join("f.toml"), FIGURE.replace("style", "shape")).unwrap();
    let report = check(&dir);
    let found = &report["diagnostics"][0];
    assert_eq!(found["code"], "K003", "{report}");
    assert!(
        found["message"]
            .as_str()
            .unwrap()
            .contains("is a rectangle"),
        "{report}"
    );
}
