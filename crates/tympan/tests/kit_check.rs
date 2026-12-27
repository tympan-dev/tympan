//! `tympan kit check`: the kits of the repository pass it, a faint colour and a fault are found
//! with their place in the kit, and the specimen it writes is a figure that draws.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("k")).unwrap();
    dir
}

fn run(dir: &Path, arguments: &[&str]) -> (Value, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .unwrap();
    let report = serde_json::from_slice(&output.stdout).unwrap();
    (report, output.status.code().unwrap())
}

fn codes(report: &Value) -> Vec<&str> {
    let found = report["diagnostics"].as_array().unwrap();
    found.iter().map(|d| d["code"].as_str().unwrap()).collect()
}

fn paths(report: &Value) -> Vec<&str> {
    let found = report["diagnostics"].as_array().unwrap();
    found
        .iter()
        .filter_map(|d| d["subjects"][0]["path"].as_str())
        .collect()
}

#[test]
fn the_kits_of_the_repository_pass_without_a_warning() {
    let kits = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits");
    for name in ["tympan", "drafting", "arimo"] {
        let kit = kits.join(name);
        let dir = scratch(&format!("kit-check-{name}"));
        let arguments = [
            "kit",
            "check",
            kit.to_str().unwrap(),
            "-o",
            "s.svg",
            "--deny-warnings",
        ];
        let (report, status) = run(&dir, &arguments);
        assert_eq!(status, 0, "{report}");
        for file in ["s.toml", "s.light.svg", "s.dark.svg"] {
            assert!(dir.join(file).is_file(), "{name}: {file}");
        }
        // The specimen is a figure like any other.
        let kit = kit.to_str().unwrap();
        let (again, status) = run(&dir, &["check", "s.toml", "--kit", kit]);
        assert_eq!(status, 0, "{again}");
    }
}

/// The kit for figures drawn again from a plan sets gallery figures, with a plan, in both themes.
#[test]
fn gallery_figures_have_a_plan_under_the_arimo_kit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let kit = root.join("kits/arimo");
    for name in [
        "01-bakery-bread",
        "05-school-timetable",
        "10-ferry-terminal",
    ] {
        let figure = root.join(format!("gallery/tympan/{name}.toml"));
        for theme in ["light", "dark"] {
            let dir = scratch(&format!("arimo-{name}-{theme}"));
            let arguments = [
                "check",
                figure.to_str().unwrap(),
                "--kit",
                kit.to_str().unwrap(),
                "--theme",
                theme,
                "--plan",
            ];
            let (report, status) = run(&dir, &arguments);
            assert_eq!(status, 0, "{report}");
            assert!(report["plan"].is_object(), "{name} {theme}: {report}");
        }
    }
}

#[test]
fn a_colour_that_reads_faintly_in_one_theme_is_named_with_its_theme() {
    let dir = scratch("kit-check-faint");
    let kit = "kit = 1\nname = \"faint\"\nextends = \"tympan\"\n\
               [theme.dark.color.blue]\ntext = \"#203050\"\n";
    fs::write(dir.join("k/kit.toml"), kit).unwrap();
    let (report, status) = run(&dir, &["kit", "check", "k"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["ok"], true);
    // Said once on the fill and once on paper, and not again of the specimen's box.
    assert_eq!(codes(&report), ["W002", "W002"], "{report}");
    assert_eq!(paths(&report), ["theme.dark.color.blue.text"; 2]);
    let (_, status) = run(&dir, &["kit", "check", "k", "--deny-warnings"]);
    assert_eq!(status, 1);
}

#[test]
fn a_faint_line_in_one_theme_is_w026_once_and_deduplicated_from_the_specimen() {
    let dir = scratch("kit-check-faint-line");
    let kit = "kit = 1\nname = \"faint-line\"\nextends = \"tympan\"\n\
               [theme.dark.color.blue]\nline = \"#1a2236\"\n";
    fs::write(dir.join("k/kit.toml"), kit).unwrap();
    let (report, status) = run(&dir, &["kit", "check", "k"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["ok"], true);
    // Said once for theme.dark.color.blue.line, and not repeated for the specimen's box.
    assert_eq!(codes(&report), ["W026"], "{report}");
    assert_eq!(paths(&report), ["theme.dark.color.blue.line"]);
    let (_, status) = run(&dir, &["kit", "check", "k", "--deny-warnings"]);
    assert_eq!(status, 1);
}

#[test]
fn a_fault_of_the_kit_is_reported_with_its_line_and_nothing_is_drawn() {
    let dir = scratch("kit-check-fault");
    let kit = "kit = 1\nname = \"odd\"\nextends = \"tympan\"\n\
               [box.plain]\nradius = 0\nstrok = 1\nstroke = 1\npadding = 8\n";
    fs::write(dir.join("k/kit.toml"), kit).unwrap();
    let (report, status) = run(&dir, &["kit", "check", "k", "-o", "s.svg"]);
    assert_eq!(status, 2, "{report}");
    assert_eq!(codes(&report), ["K005"], "{report}");
    assert_eq!(report["diagnostics"][0]["subjects"][0]["line"], 6);
    assert!(!dir.join("s.light.svg").exists());
}

#[test]
fn a_kit_is_not_written_into_and_a_missing_one_is_refused() {
    let dir = scratch("kit-check-refused");
    let kit = "kit = 1\nname = \"small\"\nextends = \"tympan\"\n";
    fs::write(dir.join("k/kit.toml"), kit).unwrap();
    let (report, status) = run(&dir, &["kit", "check", "k", "-o", "k/s.svg"]);
    assert_eq!((codes(&report), status), (vec!["S019"], 2));
    assert!(!dir.join("k/s.toml").exists());
    let (report, status) = run(&dir, &["kit", "check", "nowhere"]);
    assert_eq!((codes(&report), status), (vec!["S019"], 2));
}
