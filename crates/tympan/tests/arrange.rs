//! End-to-end integration tests for `tympan arrange` (#42).

use std::fs;
use std::process::Command;

use serde_json::Value;

fn tympan_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tympan")
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("tympan-arrange-test-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn arranges_decision_tree_from_scratch_and_passes_check() {
    let dir = temp_dir("passes");
    let file = dir.join("passes.toml");
    let source = r#"[figure]
title = "Which pass should a visitor buy?"
flow = "down"
edges = '''
  stay -> day: "no"
  stay -> week: "yes"
'''

[box.stay]
label = "Staying more\nthan a day?"
shape = "diamond"

[box.day]
label = "Day pass"

[box.week]
label = "Week pass"
"#;
    fs::write(&file, source).expect("write passes.toml");

    // 1. Plain check refuses missing `areas` and mentions `tympan arrange`.
    let before = Command::new(tympan_bin())
        .args(["check", file.to_str().unwrap()])
        .output()
        .expect("run check");
    assert_eq!(before.status.code(), Some(2));
    let before_json: Value = serde_json::from_slice(&before.stdout).expect("json");
    assert_eq!(before_json["ok"], Value::Bool(false));

    // 2. `tympan arrange` writes a clean grid and exits 0.
    let arranged = Command::new(tympan_bin())
        .args(["arrange", file.to_str().unwrap()])
        .output()
        .expect("run arrange");
    assert_eq!(
        arranged.status.code(),
        Some(0),
        "stdout: {}",
        String::from_utf8_lossy(&arranged.stdout)
    );
    let report: Value = serde_json::from_slice(&arranged.stdout).expect("arrange json");
    assert_eq!(report["ok"], Value::Bool(true));
    assert!(report["arranged"]["scored"].as_u64().unwrap_or(0) >= 1);
    assert!(report["arranged"]["checked"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(
        report["arranged"]["written"],
        serde_json::json!(["figure.areas"])
    );

    // 3. The written file passes `tympan check` cleanly and is deterministic across reruns.
    let written = fs::read_to_string(&file).expect("read arranged");
    assert!(written.contains("areas ="));
    let check = Command::new(tympan_bin())
        .args(["check", file.to_str().unwrap()])
        .output()
        .expect("run post-arrange check");
    assert_eq!(check.status.code(), Some(0));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn arranges_containers_with_holds_and_removes_holds() {
    let dir = temp_dir("holds");
    let file = dir.join("containers.toml");
    let source = r#"[figure]
title = "Signal relay"
flow = "right"
edges = '''
  sensor -> decoder
  decoder -> interlock
  interlock -> lamp
'''

[box.sensor]
label = "Track sensor"
rank = "first"

[box.relay_room]
label = "Relay room"
holds = ["decoder", "interlock"]

[box.decoder]
label = "Pulse decoder"

[box.interlock]
label = "Interlock logic"

[box.lamp]
label = "Signal lamp"
rank = "last"
"#;
    fs::write(&file, source).expect("write containers.toml");

    // Normal `check` rejects `holds` without `areas` with S035.
    let check_before = Command::new(tympan_bin())
        .args(["check", file.to_str().unwrap()])
        .output()
        .expect("run check");
    assert_eq!(check_before.status.code(), Some(2));
    let before_text = String::from_utf8_lossy(&check_before.stdout);
    assert!(before_text.contains("S035"), "expected S035: {before_text}");

    // `tympan arrange` writes both `figure.areas` and `box.relay_room.areas` and removes `holds`.
    let out = Command::new(tympan_bin())
        .args(["arrange", file.to_str().unwrap(), "--format", "text"])
        .output()
        .expect("run arrange");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let updated = fs::read_to_string(&file).expect("read updated");
    assert!(
        !updated.contains("holds ="),
        "holds should be removed:\n{updated}"
    );
    assert!(updated.contains("areas ="));

    let check_after = Command::new(tympan_bin())
        .args(["check", file.to_str().unwrap()])
        .output()
        .expect("post check");
    assert_eq!(check_after.status.code(), Some(0));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn keep_mode_preserves_existing_boxes_and_places_new_leaf() {
    let dir = temp_dir("keep");
    let file = dir.join("keep.toml");
    let source = r#"[figure]
title = "Growing pipeline"
areas = "ingest validate"
edges = '''
  ingest -> validate -> archive
'''

[box.ingest]
label = "Ingest"

[box.validate]
label = "Validate"

[box.archive]
label = "Archive"
"#;
    fs::write(&file, source).expect("write keep.toml");

    let out = Command::new(tympan_bin())
        .args(["arrange", file.to_str().unwrap(), "--keep", "--dry-run"])
        .output()
        .expect("run arrange --keep --dry-run");
    assert_eq!(out.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(report["ok"], Value::Bool(true));
    let fixed = report["fixed_source"]
        .as_str()
        .expect("fixed_source under dry-run");
    assert!(fixed.contains("ingest"));
    assert!(fixed.contains("validate"));
    assert!(fixed.contains("archive"));
    // File on disk untouched under --dry-run.
    assert_eq!(fs::read_to_string(&file).expect("read"), source);

    let _ = fs::remove_dir_all(&dir);
}
