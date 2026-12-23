//! `[figure] kit`: a figure names a kit directory, within its repository, and the faults of
//! that kit say where they are and carry fixes of its `kit.toml`.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const HOUSE: &str =
    "kit = 1\nname = \"house\"\nextends = \"tympan\"\n\n[colors]\nbrand = \"#B4530F\"\n";

fn figure(kit: &str) -> String {
    format!(
        "[figure]\nalt = \"Two.\"\nareas = \"a b\"\nkit = \"{kit}\"\n\n[box]\n\
         a = {{ label = \"A\", color = \"brand\" }}\nb = {{ label = \"B\" }}\n"
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes `text` at `path` under `dir`, with the directories on the way.
fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn report(dir: &Path, arguments: &[&str]) -> Value {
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
fn a_figure_draws_with_the_kit_beside_it_or_above_it_in_its_repository() {
    let dir = scratch("kit-path");
    fs::create_dir_all(dir.join(".git")).unwrap();
    write(&dir, "house/kit.toml", HOUSE);
    write(&dir, "top.toml", &figure("house"));
    write(&dir, "docs/deep/low.toml", &figure("../../house"));
    for file in ["top.toml", "docs/deep/low.toml"] {
        let found = report(&dir, &["check", file]);
        assert_eq!(found["ok"], Value::Bool(true), "{found}");
        assert_eq!(found["kit"]["name"], "house");
    }
    // `--kit` comes first, and `tympan` is the built-in kit.
    write(&dir, "other.toml", &figure("nowhere"));
    let found = report(&dir, &["check", "other.toml", "--kit", "house"]);
    assert_eq!(found["kit"]["name"], "house", "{found}");
    write(
        &dir,
        "plain.toml",
        &figure("tympan").replace(", color = \"brand\"", ""),
    );
    let found = report(&dir, &["check", "plain.toml"]);
    assert_eq!(found["kit"]["name"], "tympan", "{found}");
    // The same in Markdown.
    let page = "<!-- tympan: docs/deep/low.toml -->\n";
    write(&dir, "page.md", page);
    let found = report(&dir, &["md", "render", "page.md"]);
    assert_eq!(found["counts"]["error"], 0, "{found}");
}

#[test]
fn a_kit_outside_the_repository_is_not_followed() {
    let dir = scratch("kit-outside");
    write(&dir, "house/kit.toml", HOUSE);
    write(&dir, "repo/.git/HEAD", "");
    write(&dir, "repo/up.toml", &figure("../house"));
    write(&dir, "repo/link.toml", &figure("linked"));
    symlink(dir.join("house"), dir.join("repo/linked")).unwrap();
    // Without a repository a figure's own directory is as far as it goes. The build's own
    // directory lies in one, so this is tried in the system's.
    let bare = std::env::temp_dir().join(format!("tympan-kit-{}", std::process::id()));
    write(&bare, "house/kit.toml", HOUSE);
    write(&bare, "plain/up.toml", &figure("../house"));
    let found = report(&bare.join("plain"), &["check", "up.toml"]);
    fs::remove_dir_all(&bare).unwrap();
    assert_eq!(codes(&found), ["K001"], "{found}");
    for (file, why) in [
        ("repo/up.toml", "leads outside"),
        ("repo/link.toml", "leads outside"),
    ] {
        let found = report(
            &dir.join(Path::new(file).parent().unwrap()),
            &[
                "check",
                Path::new(file).file_name().unwrap().to_str().unwrap(),
            ],
        );
        assert_eq!(codes(&found), ["K001"], "{found}");
        let fault = &found["diagnostics"][0];
        assert!(fault["message"].as_str().unwrap().contains(why), "{fault}");
        assert_eq!(fault["subjects"][0]["line"], 4);
    }
    for (kit, why) in [
        ("missing", "no such directory"),
        ("empty", "no kit.toml"),
        ("/etc", "relative"),
        ("a//b", "relative"),
    ] {
        fs::create_dir_all(dir.join("repo/empty")).unwrap();
        write(&dir, "repo/f.toml", &figure(kit));
        let found = report(&dir.join("repo"), &["check", "f.toml"]);
        assert_eq!(codes(&found), ["K001"], "{kit}: {found}");
        let message = found["diagnostics"][0]["message"].as_str().unwrap();
        assert!(message.contains(why), "{kit}: {message}");
    }
}

/// Every certain fault of a kit comes with a fix of its `kit.toml`, and with all of them made
/// the figure passes.
#[test]
fn a_fault_of_a_kit_says_where_it_is_and_is_mended_there() {
    let dir = scratch("kit-faults");
    let faulty = "kit = 1\nname = \"house\"\nextends = \"tympan\"\n\n[colors]\nbrand = \"#F60\"\n\n\
                  [box.plain]\npaddin = 12\n\n[spacing]\ncolumn_gap = 41.1\n\n\
                  [text.box]\nfont = \"sens\"\n";
    write(&dir, "house/kit.toml", faulty);
    write(&dir, "f.toml", &figure("house"));
    for _ in 0..4 {
        let found = report(&dir, &["check", "f.toml"]);
        let fault = &found["diagnostics"][0];
        assert_eq!(fault["subjects"][0]["file"], "house/kit.toml", "{found}");
        assert!(fault["subjects"][0]["line"].is_u64(), "{fault}");
        let edit = &fault["fixes"][0]["edits"][0];
        assert_eq!(edit["file"], "house/kit.toml", "{fault}");
        let text = fs::read_to_string(dir.join("house/kit.toml")).unwrap();
        let at = |i: usize| usize::try_from(edit["span"][i].as_u64().unwrap()).unwrap();
        let mended = format!(
            "{}{}{}",
            &text[..at(0)],
            edit["text"].as_str().unwrap(),
            &text[at(1)..]
        );
        write(&dir, "house/kit.toml", &mended);
    }
    let found = report(&dir, &["check", "f.toml"]);
    assert_eq!(found["ok"], Value::Bool(true), "{found}");
}
