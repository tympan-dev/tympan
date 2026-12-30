//! What `fix` and `arrange` changed, in words.

use super::*;

pub(super) fn arranged_section(report: &Report) -> Option<String> {
    let summary = report.edits.arranged.as_ref()?;
    let wrote = if summary.written.is_empty() {
        "wrote nothing".to_owned()
    } else {
        format!("wrote {}", summary.written.join(", "))
    };
    Some(format!(
        "arranged: {} grids scored, {} checked; {wrote}\n",
        summary.scored, summary.checked
    ))
}

pub(super) fn edit_lines(edits: &[Edit]) -> String {
    let lines: Vec<String> = edits
        .iter()
        .map(|edit| format!("line {}", edit.line))
        .collect();
    lines.join(", ")
}

pub(super) fn applied_section(report: &Report) -> Option<String> {
    let applied = report.edits.fix.applied.as_deref()?;
    let lead = if report.findings().diagnostics.is_empty() && report.findings().excused.is_empty() {
        ""
    } else {
        "\n"
    };
    if applied.is_empty() {
        return Some(format!("{lead}applied 0 fixes\n"));
    }
    let noun = if applied.len() == 1 { "fix" } else { "fixes" };
    let mut out = format!("{lead}applied {} {noun}:\n", applied.len());
    for entry in applied {
        out.push_str(&applied_entry(entry));
    }
    Some(out)
}

pub(super) fn applied_entry(entry: &AppliedFix) -> String {
    format!(
        "  {} {} ({})\n",
        entry.code,
        entry.title,
        edit_lines(&entry.edits)
    )
}

pub(super) fn not_kept_section(report: &Report) -> Option<String> {
    let not_kept = report.edits.fix.not_kept.as_deref()?;
    if not_kept.is_empty() {
        return None;
    }
    let mut out = String::from("not kept:\n");
    for entry in not_kept {
        out.push_str(&not_kept_entry(entry));
    }
    Some(out)
}

pub(super) fn not_kept_entry(entry: &NotKeptFix) -> String {
    format!(
        "  {} {} ({}): {} error(s), {} warning(s) after\n",
        entry.code,
        entry.title,
        edit_lines(&entry.edits),
        entry.errors,
        entry.warnings
    )
}
