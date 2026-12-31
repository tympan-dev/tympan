//! `tympan fix` engine tests: fixtures, `arch-17.toml`, and the no-worse property test over the
//! gallery and fixtures with every `--code` subset ([fix command RFC]).
//!
//! [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use tympan_model::scale::Scale;

use tympan_engine::{Code, FixOptions, Options, Want, fix, report, run_with};
use tympan_model::chart::{DataFiles, NoData};

#[path = "report_schema_support/mod.rs"]
mod support;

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

const TWO_ON_ONE_LINE: &str = "\
box = { a = { label = \"A\", color = \"#224466\" }, b = { label = \"B\", color = \"#664422\" } }
[figure]
areas = \"a b\"
[[edge]]
from = \"a\"
to = \"b\"
";

const FIRST_NOT_KEPT_SECOND_KEPT: &str = "\
[figure]
areas = \"\"\"
k  l  m  r  tall1
.  p  q  .  tall2
.  .  v  w  z
\"\"\"
[box.tall1]
label = \"Tall\\ncolumn\\nthat\\nmakes\\nrow\\nhigh\"
[box.k]
label = \"Anchor\"
align = [\"center\", \"start\"]
[box.l]
label = \"Left\"
align = [\"center\", \"start\"]
[box.m]
label = \"Middle\"
align = [\"center\", \"end\"]
[box.r]
label = \"Right\"
align = [\"center\", \"end\"]

[box.tall2]
label = \"Tall\\ncolumn\\nthat\\nmakes\\nrow\\nhigh\"
[box.p]
label = \"Start\"
align = [\"center\", \"start\"]
[box.q]
label = \"End\"
align = [\"center\", \"end\"]
[box.v]
label = \"Hold\"
[box.w]
label = \"Mid\"
[box.z]
label = \"Out\"

[[edge]]
from = \"l\"
to = \"m\"
[[edge]]
from = \"m\"
to = \"r\"
[[edge]]
from = \"p\"
to = \"q\"
[[edge]]
from = \"v\"
to = \"w\"
label = \"by\"
[[edge]]
from = \"w\"
to = \"z\"
label = \"by\"
";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files beside a figure (data files and sibling kits).
struct Beside(PathBuf);

impl DataFiles for Beside {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(self.0.join(path)).ok()
    }

    fn kit(&self, directory: &str) -> Result<(), String> {
        let found = self.0.join(directory).is_dir();
        found.then_some(()).ok_or_else(|| "no such kit".to_owned())
    }

    fn kit_file(&self, directory: &str, path: &str) -> Option<Vec<u8>> {
        fs::read(self.0.join(directory).join(path)).ok()
    }
}

fn check_options() -> Options<'static> {
    Options {
        theme: "",
        want: Want::Check {
            width: None,
            scale: Scale::ONE,
            upscale: false,
            plan: false,
        },
        geometry: false,
    }
}

fn fix_options(codes: Vec<Code>, pick: Option<usize>, dry_run: bool) -> FixOptions<'static> {
    FixOptions {
        check: check_options(),
        codes,
        pick,
        dry_run,
    }
}

fn validate_report(report_val: &tympan_engine::Report) {
    let encoded = report::encode(report_val);
    let text = std::str::from_utf8(&encoded).unwrap();
    support::validate(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
}

#[test]
fn broken_fixture_fixes_in_one_step_and_supports_pick() {
    let fixed = fix(
        "broken.toml",
        BROKEN.as_bytes(),
        None,
        &NoData,
        &fix_options(Vec::new(), None, true),
    );
    validate_report(&fixed.report);
    assert!(fixed.report.ok());
    assert_eq!(fixed.report.findings().counts.error, 0);
    assert_eq!(fixed.report.findings().counts.warning, 0);
    let applied = fixed.report.edits.fix.applied.as_deref().unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].code, Code::G004);
    assert!(applied[0].title.contains("box.desk.width"));
    assert!(
        fixed
            .report
            .edits
            .fix
            .not_kept
            .as_deref()
            .unwrap()
            .is_empty()
    );
    let new_text = fixed.source.as_deref().unwrap();
    assert!(new_text.contains("width = 194"));
    assert_eq!(
        fixed
            .report
            .edits
            .fix
            .fixed_source
            .as_ref()
            .map(Option::as_deref),
        Some(Some(new_text))
    );

    // --code G004 --fix 2 chooses the label wrap instead of widening the box.
    let second = fix(
        "broken.toml",
        BROKEN.as_bytes(),
        None,
        &NoData,
        &fix_options(vec![Code::G004], Some(2), true),
    );
    validate_report(&second.report);
    assert!(second.report.ok());
    assert_eq!(second.report.findings().counts.error, 0);
    let wrapped = second.source.as_deref().unwrap();
    assert!(wrapped.contains("width = 120"));
    assert!(wrapped.contains("\\n"));

    // Out-of-range --fix N is refused with S019.
    let missing = fix(
        "broken.toml",
        BROKEN.as_bytes(),
        None,
        &NoData,
        &fix_options(vec![Code::G004], Some(9), false),
    );
    assert!(!missing.report.ok());
    assert_eq!(missing.report.findings().diagnostics[0].code(), Code::S019);
    assert!(missing.source.is_none());
}

#[test]
fn two_fixes_on_one_line_recheck_and_apply_both() {
    let fixed = fix(
        "two.toml",
        TWO_ON_ONE_LINE.as_bytes(),
        None,
        &NoData,
        &fix_options(Vec::new(), None, true),
    );
    validate_report(&fixed.report);
    assert!(fixed.report.ok());
    assert_eq!(fixed.report.findings().counts.error, 0);
    let applied = fixed.report.edits.fix.applied.as_deref().unwrap();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[0].code, Code::S005);
    assert_eq!(applied[1].code, Code::S005);
    let text = fixed.source.as_deref().unwrap();
    assert!(text.contains("color = \"custom\""));
    assert!(text.contains("color = \"custom-2\""));
    assert!(text.contains("[colors]"));
}

#[test]
fn first_fix_not_kept_and_second_kept() {
    let initial = run_with(
        "order.toml",
        FIRST_NOT_KEPT_SECOND_KEPT.as_bytes(),
        None,
        &NoData,
        &check_options(),
    );
    assert!(initial.report.ok());
    let before_warnings = initial.report.findings().counts.warning;
    assert!(before_warnings >= 5, "{before_warnings}");

    let fixed = fix(
        "order.toml",
        FIRST_NOT_KEPT_SECOND_KEPT.as_bytes(),
        None,
        &NoData,
        &fix_options(Vec::new(), None, false),
    );
    validate_report(&fixed.report);
    assert!(fixed.report.ok());
    assert_eq!(fixed.report.findings().counts.error, 0);
    assert!(
        fixed.report.findings().counts.warning < before_warnings,
        "expected fewer warnings after fix: {} vs {before_warnings}",
        fixed.report.findings().counts.warning
    );
    let not_kept = fixed.report.edits.fix.not_kept.as_deref().unwrap();
    assert_eq!(not_kept.len(), 1);
    assert_eq!(not_kept[0].code, Code::W028);
    assert_eq!(not_kept[0].errors, 0);
    assert_eq!(not_kept[0].warnings, before_warnings);
    let applied = fixed.report.edits.fix.applied.as_deref().unwrap();
    assert_eq!(applied.len(), 2);
    assert!(applied[0].title.contains("box 'q'"));
    assert!(applied[1].title.contains("box 'l'"));
    assert!(
        fixed
            .report
            .edits
            .fix
            .fixed_source
            .as_ref()
            .map(Option::as_deref)
            .is_none()
    );
}

#[test]
fn newsroom_18_drops_warnings_in_one_command() {
    let path = root().join("docs/studies/critique-0.4.0/newsroom-18.toml");
    let bytes = fs::read(&path).unwrap();
    let data = Beside(path.parent().unwrap().to_owned());

    let before = run_with("newsroom-18.toml", &bytes, None, &data, &check_options());
    assert!(before.report.ok());
    assert_eq!(before.report.findings().counts.error, 0);
    let before_warnings = before.report.findings().counts.warning;
    assert!(before_warnings >= 3, "{before_warnings}");

    let fixed = fix(
        "newsroom-18.toml",
        &bytes,
        None,
        &data,
        &fix_options(Vec::new(), None, true),
    );
    validate_report(&fixed.report);
    assert!(fixed.report.ok());
    assert_eq!(fixed.report.findings().counts.error, 0);
    assert!(
        fixed.report.findings().counts.warning < before_warnings,
        "expected warnings to drop: {} vs {before_warnings}",
        fixed.report.findings().counts.warning
    );
    assert!(
        !fixed
            .report
            .edits
            .fix
            .applied
            .as_deref()
            .unwrap()
            .is_empty()
    );
    assert!(fixed.source.is_some());
}

#[test]
fn existing_allow_migrations_are_applied() {
    let dir = root().join("crates/tympan-engine/tests/fixtures");
    for rel in ["s029-edge-by-position.toml", "accept/w005.toml"] {
        let path = dir.join(rel);
        let bytes = fs::read(&path).unwrap();
        let data = Beside(path.parent().unwrap().to_owned());
        let before = run_with(rel, &bytes, None, &data, &check_options());
        assert!(!before.report.ok(), "{rel}");
        let fixed = fix(
            rel,
            &bytes,
            None,
            &data,
            &fix_options(Vec::new(), None, false),
        );
        validate_report(&fixed.report);
        assert!(
            fixed.report.findings().counts.error < before.report.findings().counts.error,
            "{rel}: before={} after={}",
            before.report.findings().counts.error,
            fixed.report.findings().counts.error
        );
        assert!(
            !fixed
                .report
                .edits
                .fix
                .applied
                .as_deref()
                .unwrap()
                .is_empty(),
            "{rel}"
        );
    }
}

#[test]
fn invalid_toml_writes_nothing_and_leaves_fixed_source_null() {
    let bad = b"[figure\n";
    let fixed = fix(
        "bad.toml",
        bad,
        None,
        &NoData,
        &fix_options(Vec::new(), None, true),
    );
    validate_report(&fixed.report);
    assert!(!fixed.report.ok());
    assert_eq!(fixed.report.findings().diagnostics[0].code(), Code::S002);
    assert!(fixed.source.is_none());
    assert_eq!(
        fixed
            .report
            .edits
            .fix
            .fixed_source
            .as_ref()
            .map(Option::as_deref),
        Some(None)
    );
    assert!(
        fixed
            .report
            .edits
            .fix
            .applied
            .as_deref()
            .unwrap()
            .is_empty()
    );
    assert!(
        fixed
            .report
            .edits
            .fix
            .not_kept
            .as_deref()
            .unwrap()
            .is_empty()
    );
}

fn collect_figures(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_figures(&path, out);
        } else if path.extension().is_some_and(|e| e == "toml")
            && path.file_name().is_some_and(|n| n != "kit.toml")
        {
            out.push(path);
        }
    }
}

/// Property test: across the gallery and every engine fixture, with every `--code` subset of its
/// fixable codes, `fix` never leaves more errors, nor at equal errors more unexcused warnings,
/// nor turns `ok` from `true` to `false`.
#[test]
fn property_fix_never_makes_any_gallery_or_fixture_worse_for_any_code_subset() {
    let mut paths = Vec::new();
    collect_figures(&root().join("gallery/tympan"), &mut paths);
    collect_figures(
        &root().join("crates/tympan-engine/tests/fixtures"),
        &mut paths,
    );
    assert!(paths.len() > 50, "expected gallery + fixtures");

    let mut checked_runs = 0usize;
    let mut non_empty_subsets = 0usize;
    for path in paths {
        let bytes = fs::read(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let data = Beside(path.parent().unwrap().to_owned());
        let initial = run_with(&name, &bytes, None, &data, &check_options());
        let before_counts = initial.report.findings().counts;
        let before_ok = initial.report.ok();

        let fixable_codes: Vec<Code> = initial
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.cause.is_none() && !d.fixes.is_empty())
            .map(tympan_engine::Diagnostic::code)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        // Cap subset enumeration to 4 codes (16 subsets) in case a future fixture has many codes.
        let capped: &[Code] = &fixable_codes[..fixable_codes.len().min(4)];
        let subset_count = 1usize << capped.len();
        for mask in 0..subset_count {
            let codes: Vec<Code> = capped
                .iter()
                .enumerate()
                .filter_map(|(bit, &code)| ((mask & (1 << bit)) != 0).then_some(code))
                .collect();
            if !codes.is_empty() {
                non_empty_subsets += 1;
            }
            let fixed = fix(
                &name,
                &bytes,
                None,
                &data,
                &fix_options(codes.clone(), None, true),
            );
            checked_runs += 1;
            validate_report(&fixed.report);

            let after_counts = fixed.report.findings().counts;
            assert!(
                !(before_ok && !fixed.report.ok()),
                "{} (codes={codes:?}): ok went true -> false",
                path.display()
            );
            assert!(
                (after_counts.error, after_counts.warning)
                    <= (before_counts.error, before_counts.warning),
                "{} (codes={codes:?}): before=({}, {}) after=({}, {})",
                path.display(),
                before_counts.error,
                before_counts.warning,
                after_counts.error,
                after_counts.warning
            );

            // If changes were made, a fresh `check` on the resulting source agrees with the report.
            if let Some(new_text) = &fixed.source {
                let recheck = run_with(&name, new_text.as_bytes(), None, &data, &check_options());
                assert_eq!(recheck.report.ok(), fixed.report.ok(), "{}", path.display());
                assert_eq!(
                    recheck.report.findings().counts,
                    fixed.report.findings().counts,
                    "{}",
                    path.display()
                );
            }
        }
    }
    assert!(checked_runs > 70, "{checked_runs}");
    assert!(non_empty_subsets > 15, "{non_empty_subsets}");
}
