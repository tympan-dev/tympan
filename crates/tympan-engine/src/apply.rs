//! Applying tried fixes to a figure's source ([fix command RFC]).
//!
//! Each candidate fix is applied with [`fixes::apply`] and checked with the full pipeline. A fix
//! is kept only when its target diagnostic is gone and the figure is strictly better, and the loop
//! restarts from the first diagnostic of the new report. It stops once nothing more is kept, after
//! [`MAX_KEPT`] kept fixes, or once cumulative outer routing work reaches [`WORK_LIMIT`].
//!
//! [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md

use tympan_layout::ROUTING_LIMIT;
use tympan_model::diag::{
    AppliedFix, Code, Diagnostic, Edit, EditOp, Fix, NotKeptFix, Report, Severity,
};

use crate::fixes::{self, Key};
use crate::pipeline::Options;

/// The most fixes kept in one run of `fix`.
pub(crate) const MAX_KEPT: usize = 16;

/// Cumulative routing work across outer checks before the loop stops.
pub(crate) const WORK_LIMIT: u64 = ROUTING_LIMIT.saturating_mul(4);

/// How [`crate::fix`] selects and applies fixes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FixOptions<'a> {
    /// Options for each check of the figure (theme, checked width, scale and upscale).
    pub check: Options<'a>,
    /// When non-empty, only diagnostics with one of these codes are considered (`--code`).
    pub codes: Vec<Code>,
    /// 1-based index of the fix to apply (`--fix N`). Requires exactly one code in `codes` and
    /// one matching diagnostic.
    pub pick: Option<usize>,
    /// Include `fixed_source` in the report (`--dry-run`).
    pub dry_run: bool,
}

/// The result of [`crate::fix`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fixed {
    /// The report of the final figure, with `applied`, `not_kept`, `changes`, and (under
    /// `dry_run`) `fixed_source`.
    pub report: Report,
    /// The rewritten source text, `Some` only when at least one fix was kept.
    pub source: Option<String>,
}

/// One checked state of the source, with the metadata the fix loop inspects.
pub(crate) struct Step {
    pub(crate) report: Report,
    pub(crate) work: u64,
    /// Number of `[[allow]]` tables parsed in this source, when the source parsed.
    pub(crate) allows: Option<usize>,
}

/// The outcome of running the fix loop over a figure's text.
pub(crate) struct LoopOutcome<P> {
    pub(crate) final_step: Step,
    /// Payload of the last kept check, `None` when no fix was kept.
    pub(crate) final_payload: Option<P>,
    /// Final source text when at least one fix was kept.
    pub(crate) fixed_text: Option<String>,
    pub(crate) applied: Vec<AppliedFix>,
    pub(crate) not_kept: Vec<NotKeptFix>,
}

/// Lexicographical score: `(errors, unexcused_blocking_warnings, unexcused_warnings)`.
fn score(report: &Report) -> (usize, usize, usize) {
    let counts = report.findings().counts;
    let blocking_warnings = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.severity() == Severity::Warning && d.blocks)
        .count();
    (counts.error, blocking_warnings, counts.warning)
}

/// How many diagnostics in `diagnostics` share `(code, subjects)` with `target`.
fn count_key(diagnostics: &[Diagnostic], target: &Key) -> usize {
    diagnostics
        .iter()
        .filter(|d| fixes::key(d) == *target)
        .count()
}

/// Whether `after` improves on `before` while removing `target`.
fn is_kept(before: &Report, after: &Report, target: &Key) -> bool {
    if before.ok() && !after.ok() {
        return false;
    }
    // Removing `key[n]` shifts later `key[k]` indices down, so count A002 as a whole.
    let removed = if target.0 == Code::A002 {
        let count_a002 = |r: &Report| {
            r.findings()
                .diagnostics
                .iter()
                .filter(|d| d.code() == Code::A002)
                .count()
        };
        count_a002(after) < count_a002(before)
    } else {
        count_key(&after.findings().diagnostics, target)
            < count_key(&before.findings().diagnostics, target)
    };
    if !removed {
        return false;
    }
    score(after) < score(before)
}

/// Whether a single line (ignoring comments and ASCII spaces) opens a new `[[allow]]` table.
fn line_opens_allow(line: &str) -> bool {
    let code = line.split('#').next().unwrap_or(line);
    let compact: String = code.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    compact == "[[allow]]" || compact.starts_with("allow=[")
}

/// Counts `[[allow]]` table headers in raw source, used only when a side did not parse.
fn count_allow_headers(source: &str) -> usize {
    source.lines().filter(|line| line_opens_allow(line)).count()
}

/// Whether an edit's shape directly asks to add a new `[[allow]]` table.
///
/// Removing an unused `[[allow]]` (`EditOp::Remove`) and migrating keys inside an existing
/// `[[allow]]` (e.g. `allow[0].code`, `allow[0].items[0]`, `allow[0].max`) return `false`.
fn edit_adds_allow_table(edit: &Edit) -> bool {
    let targets_table =
        edit.path == "allow" || (edit.path.starts_with("allow[") && !edit.path.contains('.'));
    if edit.op == EditOp::Add && targets_table {
        return true;
    }
    if edit.op == EditOp::Add || edit.path == "allow" || edit.path.starts_with("allow[") {
        return edit.text.lines().any(line_opens_allow);
    }
    false
}

/// Whether applying `edits` added a new `[[allow]]` table compared to before.
pub(crate) fn adds_allow(
    edits: &[Edit],
    before_text: &str,
    after_text: &str,
    before_allows: Option<usize>,
    after_allows: Option<usize>,
) -> bool {
    if edits.iter().any(edit_adds_allow_table) {
        return true;
    }
    match (before_allows, after_allows) {
        (Some(was), Some(now)) => now > was,
        _ => count_allow_headers(after_text) > count_allow_headers(before_text),
    }
}

/// Whether a fix edits only the figure itself and does not directly add an `[[allow]]` table.
fn usable_fix(fix: &Fix) -> bool {
    let edits = fix.edits();
    !edits.is_empty()
        && edits.iter().all(|edit| edit.file.is_none())
        && !edits.iter().any(edit_adds_allow_table)
}

/// One candidate fix extracted from a report before trying it.
struct Candidate {
    code: Code,
    target: Key,
    title: String,
    edits: Vec<Edit>,
}

/// Runs the fix loop starting from `initial_text` and `initial_step`.
///
/// Returns `Err(message)` only for invalid `--fix` selection (which becomes `S019`).
pub(crate) fn loop_fixes<P>(
    initial_text: &str,
    initial_step: Step,
    options: &FixOptions<'_>,
    mut check: impl FnMut(&str) -> (Step, P),
) -> Result<LoopOutcome<P>, String> {
    if let Some(pick) = options.pick {
        return run_single_pick(initial_text, initial_step, options, pick, &mut check);
    }
    let mut current_text = initial_text.to_owned();
    let mut current = initial_step;
    let mut final_payload: Option<P> = None;
    let mut applied: Vec<AppliedFix> = Vec::new();
    let mut not_kept: Vec<NotKeptFix> = Vec::new();
    let mut total_work = current.work;

    while applied.len() < MAX_KEPT && total_work < WORK_LIMIT {
        let candidates: Vec<Candidate> = current
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.cause.is_none())
            .filter(|d| options.codes.is_empty() || options.codes.contains(&d.code()))
            .filter_map(|d| {
                let fix = d.fixes.first()?;
                usable_fix(fix).then(|| Candidate {
                    code: d.code(),
                    target: fixes::key(d),
                    title: fix.title().to_owned(),
                    edits: fix.edits().to_vec(),
                })
            })
            .collect();

        let mut kept_one = false;
        for candidate in candidates {
            if total_work >= WORK_LIMIT {
                break;
            }
            let Some(next_text) = fixes::apply(&current_text, &candidate.edits) else {
                continue;
            };
            let (next_step, next_payload) = check(&next_text);
            total_work = total_work.saturating_add(next_step.work);
            if adds_allow(
                &candidate.edits,
                &current_text,
                &next_text,
                current.allows,
                next_step.allows,
            ) {
                continue;
            }
            if is_kept(&current.report, &next_step.report, &candidate.target) {
                applied.push(AppliedFix {
                    code: candidate.code,
                    title: candidate.title,
                    edits: candidate.edits,
                });
                current_text = next_text;
                current = next_step;
                final_payload = Some(next_payload);
                kept_one = true;
                break;
            }
            let counts = next_step.report.findings().counts;
            not_kept.push(NotKeptFix {
                code: candidate.code,
                title: candidate.title,
                edits: candidate.edits,
                errors: counts.error,
                warnings: counts.warning,
            });
        }

        if !kept_one {
            break;
        }
    }

    let fixed_text = (!applied.is_empty()).then_some(current_text);
    Ok(LoopOutcome {
        final_step: current,
        final_payload,
        fixed_text,
        applied,
        not_kept,
    })
}

/// Applies the single `pick`-th (1-based) fix for the single `--code` diagnostic.
fn run_single_pick<P>(
    initial_text: &str,
    initial_step: Step,
    options: &FixOptions<'_>,
    pick: usize,
    check: &mut impl FnMut(&str) -> (Step, P),
) -> Result<LoopOutcome<P>, String> {
    if pick == 0 || options.codes.len() != 1 {
        return Err("'--fix' needs one '--code', such as --code G004 --fix 2.".to_owned());
    }
    let Some(&wanted) = options.codes.first() else {
        return Err("'--fix' needs one '--code', such as --code G004 --fix 2.".to_owned());
    };
    let matching: Vec<&Diagnostic> = initial_step
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.cause.is_none() && d.code() == wanted)
        .collect();
    if matching.len() != 1 {
        let found = if matching.is_empty() {
            "none".to_owned()
        } else {
            matching.len().to_string()
        };
        return Err(format!(
            "'--fix {pick}' requires one matching {wanted} diagnostic, but found {found}."
        ));
    }
    let Some(&diagnostic) = matching.first() else {
        return Err(format!(
            "'--fix {pick}' requires one matching {wanted} diagnostic, but found none."
        ));
    };
    let Some(fix) = diagnostic.fixes.get(pick.saturating_sub(1)) else {
        return Err(format!(
            "'--fix {pick}' was requested for {wanted}, which offers {} fix(es).",
            diagnostic.fixes.len()
        ));
    };
    if !usable_fix(fix) {
        return Err(format!(
            "'--fix {pick}' for {wanted} cannot be applied to this figure."
        ));
    }
    let candidate = Candidate {
        code: diagnostic.code(),
        target: fixes::key(diagnostic),
        title: fix.title().to_owned(),
        edits: fix.edits().to_vec(),
    };
    let mut current = initial_step;
    let mut final_payload = None;
    let mut applied = Vec::new();
    let mut not_kept = Vec::new();
    let mut fixed_text = None;

    if let Some(next_text) = fixes::apply(initial_text, &candidate.edits) {
        let (next_step, next_payload) = check(&next_text);
        if !adds_allow(
            &candidate.edits,
            initial_text,
            &next_text,
            current.allows,
            next_step.allows,
        ) {
            if is_kept(&current.report, &next_step.report, &candidate.target) {
                applied.push(AppliedFix {
                    code: candidate.code,
                    title: candidate.title,
                    edits: candidate.edits,
                });
                current = next_step;
                final_payload = Some(next_payload);
                fixed_text = Some(next_text);
            } else {
                let counts = next_step.report.findings().counts;
                not_kept.push(NotKeptFix {
                    code: candidate.code,
                    title: candidate.title,
                    edits: candidate.edits,
                    errors: counts.error,
                    warnings: counts.warning,
                });
            }
        }
    }

    Ok(LoopOutcome {
        final_step: current,
        final_payload,
        fixed_text,
        applied,
        not_kept,
    })
}

#[cfg(test)]
mod tests {
    use tympan_model::diag::{KitInfo, RunInfo, Size, Subject, Units};
    use tympan_model::span::Span;

    use super::*;
    use crate::pipeline::Want;
    use crate::report::build;

    fn report_with(diagnostics: Vec<Diagnostic>, has_scene: bool) -> Report {
        let info = RunInfo {
            tympan: "test".to_owned(),
            figure: "test.toml".to_owned(),
            kit: has_scene.then(|| KitInfo {
                name: "tympan".to_owned(),
                theme: "light".to_owned(),
                digest: "sha256:0".to_owned(),
            }),
            canvas: has_scene.then_some(Size {
                width: Units(1024),
                height: Units(1024),
            }),
        };
        build(info, diagnostics)
    }

    fn diag_with_fix(code: Code, id: &str, span: Span, text: &str) -> Diagnostic {
        let mut d = Diagnostic::new(code, "test");
        d.subjects.push(Subject {
            id: Some(id.to_owned()),
            path: Some(format!("box.{id}")),
            file: "test.toml".to_owned(),
            location: None,
        });
        let edit = Edit {
            path: format!("box.{id}.width"),
            op: EditOp::Set,
            old: Some("1".to_owned()),
            value: Some(text.to_owned()),
            line: 1,
            span,
            text: text.to_owned(),
            file: None,
        };
        d.fixes.push(Fix::tried(
            format!("fix {id}"),
            vec![edit],
            0,
            Some(Size {
                width: Units(1024),
                height: Units(1024),
            }),
        ));
        d
    }

    fn default_options() -> FixOptions<'static> {
        FixOptions {
            check: Options {
                theme: "",
                want: Want::ReportOnly,
                geometry: false,
            },
            codes: Vec::new(),
            pick: None,
            dry_run: false,
        }
    }

    #[test]
    fn stops_at_max_kept() {
        let make_step = |n: usize| {
            let mut diags = Vec::new();
            for i in n..25 {
                diags.push(diag_with_fix(
                    Code::G004,
                    &format!("b{i}"),
                    Span::new(0, 1),
                    &format!("{}", (n + 1) % 10),
                ));
            }
            Step {
                report: report_with(diags, true),
                work: 1,
                allows: Some(0),
            }
        };
        let mut count = 0;
        let out = loop_fixes("0", make_step(0), &default_options(), |_| {
            count += 1;
            (make_step(count), ())
        })
        .unwrap();
        assert_eq!(out.applied.len(), MAX_KEPT);
        assert!(out.not_kept.is_empty());
    }

    #[test]
    fn stops_at_work_limit() {
        let make_step = |done: usize| {
            let mut diags = Vec::new();
            for i in done..5 {
                diags.push(diag_with_fix(
                    Code::G004,
                    &format!("b{i}"),
                    Span::new(0, 1),
                    "1",
                ));
            }
            Step {
                report: report_with(diags, true),
                work: ROUTING_LIMIT.saturating_mul(2),
                allows: Some(0),
            }
        };
        let mut calls = 0;
        let out = loop_fixes("0", make_step(0), &default_options(), |_| {
            calls += 1;
            (make_step(calls), ())
        })
        .unwrap();
        // Initial work = 2*ROUTING_LIMIT; after 1 candidate check total_work = 4*ROUTING_LIMIT -> stop.
        assert_eq!(calls, 1);
        assert_eq!(out.applied.len(), 1);
    }

    #[test]
    fn never_applies_fix_adding_allow_table() {
        let mut d = Diagnostic::new(Code::W001, "cross");
        d.subjects.push(Subject {
            id: Some("a>b".to_owned()),
            path: Some("edge[0]".to_owned()),
            file: "test.toml".to_owned(),
            location: None,
        });
        let add_allow = Edit {
            path: "allow".to_owned(),
            op: EditOp::Add,
            old: None,
            value: Some("[[allow]]".to_owned()),
            line: 2,
            span: Span::new(1, 1),
            text: "\n[[allow]]\ncode = \"W001\"\n".to_owned(),
            file: None,
        };
        d.fixes.push(Fix::tried(
            "Add allow",
            vec![add_allow],
            0,
            Some(Size {
                width: Units(1024),
                height: Units(1024),
            }),
        ));
        let initial = Step {
            report: report_with(vec![d], true),
            work: 0,
            allows: Some(0),
        };
        let mut ran = 0;
        let out = loop_fixes("a", initial, &default_options(), |_| {
            ran += 1;
            (
                Step {
                    report: report_with(Vec::new(), true),
                    work: 0,
                    allows: Some(1),
                },
                (),
            )
        })
        .unwrap();
        assert_eq!(ran, 0);
        assert!(out.applied.is_empty());
        assert!(out.fixed_text.is_none());
    }

    #[test]
    fn allows_migrating_or_removing_existing_allow() {
        let migrate = Edit {
            path: "allow[0].code".to_owned(),
            op: EditOp::Set,
            old: Some("\"W005\"".to_owned()),
            value: Some("\"W014\"".to_owned()),
            line: 3,
            span: Span::new(0, 6),
            text: "\"W014\"".to_owned(),
            file: None,
        };
        assert!(!adds_allow(
            &[migrate],
            "[[allow]]\ncode = \"W005\"\n",
            "[[allow]]\ncode = \"W014\"\n",
            Some(1),
            Some(1),
        ));

        let remove = Edit {
            path: "allow[0]".to_owned(),
            op: EditOp::Remove,
            old: Some("[[allow]]\ncode = \"W005\"\n".to_owned()),
            value: None,
            line: 1,
            span: Span::new(0, 24),
            text: String::new(),
            file: None,
        };
        assert!(!adds_allow(
            &[remove],
            "[[allow]]\ncode = \"W005\"\n",
            "",
            Some(1),
            Some(0),
        ));

        let add_max = Edit {
            path: "allow[0].max".to_owned(),
            op: EditOp::Add,
            old: None,
            value: Some("2".to_owned()),
            line: 4,
            span: Span::new(24, 24),
            text: "\nmax = 2".to_owned(),
            file: None,
        };
        assert!(!adds_allow(
            &[add_max],
            "[[allow]]\ncode = \"W001\"\n",
            "[[allow]]\ncode = \"W001\"\nmax = 2\n",
            Some(1),
            Some(1),
        ));
    }

    #[test]
    fn first_not_kept_second_kept() {
        let d1 = diag_with_fix(Code::W006, "a", Span::new(0, 1), "x");
        let d2 = diag_with_fix(Code::W014, "b", Span::new(0, 1), "y");
        let initial = Step {
            report: report_with(vec![d1.clone(), d2.clone()], true),
            work: 0,
            allows: Some(0),
        };
        let out = loop_fixes("0", initial, &default_options(), |text| {
            let report = if text == "x" {
                // Target W006 gone, but two new warnings appear (score worsens: 2 -> 3).
                report_with(
                    vec![
                        d2.clone(),
                        Diagnostic::new(Code::W001, "new1"),
                        Diagnostic::new(Code::W003, "new2"),
                    ],
                    true,
                )
            } else {
                // Fixing d2 leaves only d1 with no fix (score drops: 2 -> 1).
                let mut left = Diagnostic::new(Code::W006, "left");
                left.subjects.push(Subject {
                    id: Some("a".to_owned()),
                    path: Some("box.a".to_owned()),
                    file: "test.toml".to_owned(),
                    location: None,
                });
                report_with(vec![left], true)
            };
            (
                Step {
                    report,
                    work: 0,
                    allows: Some(0),
                },
                (),
            )
        })
        .unwrap();
        assert_eq!(out.not_kept.len(), 1);
        assert_eq!(out.not_kept[0].code, Code::W006);
        assert_eq!(out.not_kept[0].warnings, 3);
        assert_eq!(out.applied.len(), 1);
        assert_eq!(out.applied[0].code, Code::W014);
        assert_eq!(out.fixed_text.as_deref(), Some("y"));
    }
}
