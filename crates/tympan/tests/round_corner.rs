//! Nothing is drawn across the round corner of a box while the report says `ok` (#215).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const STACKED: &str =
    "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"HILLTOP\\nHILLTOP\\nHILLTOP\"\n";

fn scratch(name: &str, figure: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("k")).unwrap();
    fs::write(dir.join("f.toml"), figure).unwrap();
    dir
}

fn check(dir: &Path, kit: bool) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tympan"));
    command.args(["check", "f.toml"]).current_dir(dir);
    if kit {
        command.args(["--kit", "k"]);
    }
    serde_json::from_slice(&command.output().unwrap().stdout).unwrap()
}

/// The one K008 of `report`, and the value its tried fix writes.
fn fixed(report: &Value) -> &str {
    let found = report["diagnostics"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["code"], "K008", "{report}");
    let fix = &found[0]["fixes"][0];
    assert_eq!(fix["result"]["ok"], true, "{report}");
    fix["edits"][0]["value"].as_str().unwrap()
}

#[test]
fn a_kit_whose_corner_reaches_into_its_padding_is_refused_and_names_what_would_do() {
    let dir = scratch("round-kit", STACKED);
    let kit = |padding: &str| {
        let text = format!(
            "kit = 1\nname = \"round\"\nextends = \"tympan\"\n\n[box.plain]\nradius = 39\n\
             stroke = 10\npadding = {padding}\n"
        );
        fs::write(dir.join("k/kit.toml"), text).unwrap();
        check(&dir, true)
    };
    assert_eq!(fixed(&kit("[0, 0]")), "[9, 9, 9, 9]");
    assert_eq!(kit("[9, 9]")["ok"], true);
    // Two units short on one side is refused.
    assert_eq!(fixed(&kit("[9, 7]")), "[9, 9, 9, 9]");
    // A side as long as the round needs nothing of the other.
    assert_eq!(kit("[29, 0]")["ok"], true);
}

#[test]
fn a_container_whose_own_padding_lets_the_corner_cross_is_refused() {
    let figure = |padding: u32| {
        format!(
            "[figure]\nareas = \"group\"\n\n[box.group]\nlabel = \"HILLTOP\"\nareas = \"a b\"\n\
             padding = {padding}\n\n[box.a]\nlabel = \"Lids\"\n\n[box.b]\nlabel = \"Jars\"\n"
        )
    };
    let dir = scratch("round-own", &figure(0));
    assert_eq!(fixed(&check(&dir, false)), "[4, 4, 4, 4]");
    // What clears it as drawn passes, though it is under what a kit would have to write.
    let dir = scratch("round-clear", &figure(3));
    assert_eq!(check(&dir, false)["ok"], true);
}
