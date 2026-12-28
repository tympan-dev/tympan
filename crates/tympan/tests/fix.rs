//! Integration tests for `tympan fix` through the real binary: in-place atomic writes,
//! `--dry-run` JSON and unified diff, `-o`, `--code`, `--fix`, exit statuses, and `arch-17.toml`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../tympan-engine/tests/report_schema_support/mod.rs"]
mod report_schema_support;

const BROKEN: &str = "\
[figure]
wrap = false
areas = \"desk loan\"
[box.desk]
label = \"Front desk of the library\"
width = 120
[box.loan]
label = \"Loan\"
[[edge]]
from = \"desk\"
to = \"loan\"
";

const GOOD: &str = include_str!("../../../examples/boxes.toml");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn tympan(dir: &Path, arguments: &[&str]) -> (i32, Vec<u8>) {
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap(), output.stdout)
}

fn report(stdout: &[u8]) -> Value {
    let text = std::str::from_utf8(stdout).unwrap();
    report_schema_support::validate(text).unwrap();
    serde_json::from_str(text).unwrap()
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn fix_rewrites_in_place_atomically_and_prints_text_report() {
    let dir = scratch("fix-in-place");
    fs::write(dir.join("broken.toml"), BROKEN).unwrap();

    let (status, stdout) = tympan(&dir, &["fix", "broken.toml", "--format", "text"]);
    assert_eq!(status, 0);
    let text = String::from_utf8(stdout).unwrap();
    assert!(
        text.starts_with("broken.toml: ok, 0 error(s), 0 warning(s), canvas 324 x 80\n"),
        "{text}"
    );
    assert!(text.contains("applied 1 fix:\n  G004 Set box.desk.width from 120 to 188 (line 6)\n"));
    assert!(text.contains("changes against the file as it was:\n"));
    assert!(text.contains("  source: box.desk.width 120 -> 188\n"));
    assert!(!text.contains("--- broken.toml"));

    // Only broken.toml exists (no leftover temp files) and it holds the fixed text.
    assert_eq!(files_in(&dir), ["broken.toml"]);
    let after = fs::read_to_string(dir.join("broken.toml")).unwrap();
    assert!(after.contains("width = 188"));

    // A second check on the rewritten file passes cleanly without applied/not_kept keys.
    let (status, check_out) = tympan(&dir, &["check", "broken.toml"]);
    assert_eq!(status, 0);
    let parsed = report(&check_out);
    assert_eq!(parsed["ok"], Value::Bool(true));
    assert!(parsed.get("applied").is_none());
    assert!(parsed.get("not_kept").is_none());
    assert!(parsed.get("fixed_source").is_none());
}

#[test]
fn fix_dry_run_writes_nothing_and_shows_json_source_or_unified_diff() {
    let dir = scratch("fix-dry-run");
    fs::write(dir.join("broken.toml"), BROKEN).unwrap();
    fs::write(dir.join("good.toml"), GOOD).unwrap();

    // JSON dry-run on broken.toml: fixed_source holds the new text, file untouched.
    let (status, stdout) = tympan(&dir, &["fix", "broken.toml", "--dry-run"]);
    assert_eq!(status, 0);
    let parsed = report(&stdout);
    assert_eq!(parsed["ok"], Value::Bool(true));
    assert_eq!(parsed["applied"].as_array().unwrap().len(), 1);
    assert_eq!(parsed["not_kept"].as_array().unwrap().len(), 0);
    assert!(
        parsed["fixed_source"]
            .as_str()
            .unwrap()
            .contains("width = 188")
    );
    assert_eq!(fs::read_to_string(dir.join("broken.toml")).unwrap(), BROKEN);

    // Text dry-run on broken.toml: includes unified diff, file untouched.
    let (status, stdout) = tympan(
        &dir,
        &["fix", "broken.toml", "--dry-run", "--format", "text"],
    );
    assert_eq!(status, 0);
    let text = String::from_utf8(stdout).unwrap();
    assert!(
        text.contains("--- broken.toml\n+++ broken.toml\n"),
        "{text}"
    );
    assert!(text.contains("-width = 120\n+width = 188\n"), "{text}");
    assert_eq!(fs::read_to_string(dir.join("broken.toml")).unwrap(), BROKEN);

    // JSON dry-run on an already clean figure: fixed_source is null.
    let (status, stdout) = tympan(&dir, &["fix", "good.toml", "--dry-run"]);
    assert_eq!(status, 0);
    let parsed = report(&stdout);
    assert_eq!(parsed["ok"], Value::Bool(true));
    assert_eq!(parsed["fixed_source"], Value::Null);
    assert_eq!(parsed["applied"].as_array().unwrap().len(), 0);
}

#[test]
fn fix_output_flag_leaves_source_alone_and_writes_only_when_kept() {
    let dir = scratch("fix-out");
    fs::write(dir.join("broken.toml"), BROKEN).unwrap();
    fs::write(dir.join("good.toml"), GOOD).unwrap();

    // With kept > 0, -o writes OUT and leaves broken.toml untouched.
    let (status, stdout) = tympan(&dir, &["fix", "broken.toml", "-o", "fixed.toml"]);
    assert_eq!(status, 0);
    let parsed = report(&stdout);
    assert!(parsed.get("fixed_source").is_none());
    assert_eq!(fs::read_to_string(dir.join("broken.toml")).unwrap(), BROKEN);
    assert!(
        fs::read_to_string(dir.join("fixed.toml"))
            .unwrap()
            .contains("width = 188")
    );

    // With kept == 0, -o writes nothing.
    let (status, _) = tympan(&dir, &["fix", "good.toml", "-o", "untouched.toml"]);
    assert_eq!(status, 0);
    assert!(!dir.join("untouched.toml").exists());
}

#[test]
fn fix_code_and_fix_index_and_error_statuses() {
    let dir = scratch("fix-options");
    fs::write(dir.join("broken.toml"), BROKEN).unwrap();
    fs::write(dir.join("invalid.toml"), "[figure\n").unwrap();

    // --code G004 --fix 2 applies the second fix (wrapping the label).
    let (status, stdout) = tympan(
        &dir,
        &[
            "fix",
            "broken.toml",
            "--code",
            "G004",
            "--fix",
            "2",
            "-o",
            "wrapped.toml",
        ],
    );
    assert_eq!(status, 0);
    let parsed = report(&stdout);
    assert_eq!(parsed["ok"], Value::Bool(true));
    let wrapped = fs::read_to_string(dir.join("wrapped.toml")).unwrap();
    assert!(wrapped.contains("width = 120"));
    assert!(wrapped.contains("\\n"));

    // Invalid TOML exits 2 and writes nothing.
    let (status, stdout) = tympan(&dir, &["fix", "invalid.toml"]);
    assert_eq!(status, 2);
    let parsed = report(&stdout);
    assert_eq!(parsed["diagnostics"][0]["code"], "S002");
    assert_eq!(
        fs::read_to_string(dir.join("invalid.toml")).unwrap(),
        "[figure\n"
    );

    // --fix without --code exits 2 (S019).
    let (status, stdout) = tympan(&dir, &["fix", "broken.toml", "--fix", "2"]);
    assert_eq!(status, 2);
    let parsed = report(&stdout);
    assert_eq!(parsed["diagnostics"][0]["code"], "S019");
}

#[test]
fn newsroom_18_cli_fixes_warnings_and_respects_deny_warnings() {
    let (status, stdout) = tympan(
        &root(),
        &[
            "fix",
            "docs/studies/critique-0.4.0/newsroom-18.toml",
            "--dry-run",
            "--deny-warnings",
        ],
    );
    assert_eq!(status, 1);
    let parsed = report(&stdout);
    assert_eq!(parsed["ok"], Value::Bool(true));
    assert_eq!(parsed["counts"]["error"], 0);
    // W014 resolved by Kit v2 (#393/#388) and W025 cured by #390+#391; one warning remains.
    assert_eq!(parsed["counts"]["warning"], 1);
    assert!(parsed["fixed_source"].is_string());
}
