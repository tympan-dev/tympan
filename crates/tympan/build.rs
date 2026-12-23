//! Puts the commit into `tympan --version`. A release build is told it in `TYMPAN_COMMIT`
//! (its source tree has no Git directory); any other build asks Git, and a tree with no Git has
//! no commit to name. Nothing here reads a clock, and no figure or report carries the commit.

use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    (output.status.success() && !text.trim().is_empty()).then(|| text.trim().to_owned())
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=TYMPAN_COMMIT");
    // `logs/HEAD` grows with every commit and checkout, in a worktree too.
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo::rerun-if-changed={log}");
    }
    let commit = std::env::var("TYMPAN_COMMIT")
        .ok()
        .or_else(|| git(&["rev-parse", "HEAD"]))
        .filter(|c| c.len() >= 12 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|c| c.get(..12).map(str::to_owned));
    let suffix = commit.map(|c| format!(" ({c})")).unwrap_or_default();
    println!("cargo::rustc-env=TYMPAN_COMMIT_SUFFIX={suffix}");
}
