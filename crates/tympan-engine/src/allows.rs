//! `[[allow]]` against a scene ([source and kit RFC, "Declared exceptions"]; decision D4).
//!
//! An author names things; the kernel's exceptions name items. One thing may be many items: a
//! route has a segment for each leg and a mark for each bend, and all of them are `edge[n]`. So
//! an exception is not expanded to every pair of items its names could mean, most of which the
//! checker never finds, each then an A001. It is expanded to the violations it actually names:
//! the scene is checked once without exceptions, every violation that some `[[allow]]` names
//! becomes one kernel exception, and an `[[allow]]` that names none is A001. The kernel then
//! checks the scene with those exceptions and remains the one that applies them.
//!
//! [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions

use tympan_kernel::{Allow, Finding, Rule};
use tympan_model::diag::{Code, Diagnostic, Edit, EditOp, Excuse, Excused, Fix, Size};
use tympan_model::figure::{AllowDecl, Figure, WarningAllow};
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::span::{LineIndex, Span};

use crate::findings::number;
use crate::{fixes, legible};

/// What the exceptions of a figure amount to on one scene.
#[derive(Debug, Default)]
pub struct Resolved {
    /// One kernel exception for each violation that an `[[allow]]` names, in violation order.
    pub allows: Vec<Allow>,
    /// One A001 for each `[[allow]]` that names no violation.
    pub unused: Vec<Diagnostic>,
}

/// The exception that excuses a violation, the first of them when several name it, as a report
/// gives it.
#[must_use]
pub(crate) fn excuse(figure: &Figure, items: &ItemTable, violation: Finding) -> Option<Excuse> {
    let mut decls = figure.allows.geometry.iter();
    let decl = decls.find(|decl| names(figure, decl, items, violation))?;
    Some(said(figure, decl.index, decl.span, &decl.reason.value))
}

/// Resolves the figure's exceptions against the violations of its scene, as `check` found them
/// with no exception in the scene. `items` says what each scene item stands for.
#[must_use]
pub fn resolve(figure: &Figure, items: &ItemTable, violations: &[Finding]) -> Resolved {
    let mut used = vec![false; figure.allows.geometry.len()];
    let mut allows = Vec::new();
    for violation in violations {
        let mut named = false;
        for (decl, used) in figure.allows.geometry.iter().zip(&mut used) {
            if names(figure, decl, items, *violation) {
                *used = true;
                named = true;
            }
        }
        if named {
            allows.push(Allow {
                rule: violation.rule,
                a: violation.a,
                b: violation.b,
            });
        }
    }
    let unused = figure
        .allows
        .geometry
        .iter()
        .zip(used)
        .filter(|(_, used)| !used)
        .map(|(decl, _)| excuses_nothing(figure, decl))
        .collect();
    Resolved { allows, unused }
}

/// Whether an exception names this violation: its rule, and its items in either order. An
/// exception about one thing names only violations about one item, as in the kernel.
/// A label on a line of a chart names the label and the line, whose index is of the stroke
/// group and not of an item.
fn names(figure: &Figure, decl: &AllowDecl, items: &ItemTable, violation: Finding) -> bool {
    if decl.rule.value.rule() != violation.rule {
        return false;
    }
    let is = |index: usize, item: &ItemRef| items.get(index) == Some(item);
    if violation.rule == Rule::LabelOnStroke {
        let (Some(group), Some(second)) = (violation.b, &decl.second) else {
            return false;
        };
        let Some((chart, local_group)) = figure.charts().for_group(group) else {
            return false;
        };
        let part = ChartPart::Drawn(chart.drawn(local_group));
        let line = ItemRef::Chart(chart.name.value.clone(), part);
        let (first, second) = (&decl.first.value, &second.value);
        return is(violation.a, first) && *second == line
            || is(violation.a, second) && *first == line;
    }
    let first = &decl.first.value;
    match (&decl.second, violation.b) {
        (None, None) => is(violation.a, first),
        (Some(second), Some(b)) => {
            let second = &second.value;
            is(violation.a, first) && is(b, second) || is(violation.a, second) && is(b, first)
        }
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// Builds an edit inserting `max = <value>` into `allow[n]` (standard table or inline table).
fn add_max_edit(source: &str, allow: &WarningAllow, value: String) -> Option<Edit> {
    let path = format!("allow[{}].max", allow.index);
    let table_text = source.get(allow.span.start()..allow.span.end())?;
    if table_text.starts_with('{') && table_text.ends_with('}') {
        let close = allow.span.end().saturating_sub(1);
        let before = source.get(allow.span.start()..close)?;
        let insert_at = before.trim_end().len().saturating_add(allow.span.start());
        let line = LineIndex::new(source).position(insert_at).line;
        let text = format!(", max = {value}");
        return Some(Edit {
            path,
            op: EditOp::Add,
            old: None,
            value: Some(value),
            line,
            span: Span::new(insert_at, insert_at),
            text,
            file: None,
        });
    }
    let last = allow
        .code
        .span
        .end()
        .max(allow.reason.span.end())
        .max(allow.span.end());
    fixes::assign(source, &path, None, last, value)
}

/// Applies the exceptions of warnings to `found`, the diagnostics of a figure with no error: each
/// warning that one accepts moves to `excused`, each reading-rule exception without `max` is
/// refused with S015 (and the measured value as a tried fix when the finding is present), and
/// each exception that names none is A001.
///
/// An exception is judged against what the figure says by itself, so `elsewhere` gives the
/// warnings of the kit's other themes; it is asked only when an exception for a warning of colour
/// names none here.
pub(crate) fn excuse_warnings(
    figure: &Figure,
    source: Option<&str>,
    found: &mut Vec<Diagnostic>,
    excused: &mut Vec<Excused>,
    elsewhere: impl FnOnce() -> Vec<Diagnostic>,
    mut retry: impl FnMut(&[u8]) -> Option<(Size, Vec<Diagnostic>)>,
) {
    let allows = &figure.allows.warnings;
    if allows.is_empty() {
        return;
    }
    let mut missing_max: Vec<&WarningAllow> = Vec::new();
    let mut unused: Vec<&WarningAllow> = Vec::new();
    for allow in allows {
        if allow.code.value.is_reading_rule() && allow.max.is_none() {
            missing_max.push(allow);
        } else {
            unused.push(allow);
        }
    }

    // Record measured values for any reading-rule allow missing `max` before retaining `found`.
    let missing_measures: Vec<(&WarningAllow, Option<(&'static str, i32)>)> = missing_max
        .into_iter()
        .map(|allow| {
            let measured = found
                .iter()
                .find(|d| allow.names(d))
                .and_then(|d| d.measurements.iter().next())
                .map(|(name, units)| (name, units.0));
            (allow, measured)
        })
        .collect();

    found.retain(|diagnostic| {
        unused.retain(|allow| !allow.names(diagnostic));
        let Some(allow) = figure.accepting(diagnostic) else {
            return true;
        };
        let mut finding = diagnostic.clone();
        finding.fixes.clear();
        finding.cause = None;
        excused.push(Excused {
            finding,
            allow: said(figure, allow.index, allow.span, &allow.reason.value),
        });
        false
    });
    let of_colour = [Code::W002, Code::W008, Code::W011, Code::W026];
    if unused.iter().any(|a| of_colour.contains(&a.code.value)) {
        let more = elsewhere();
        unused.retain(|allow| !more.iter().any(|d| allow.names(d)));
    }
    let unused_count = unused.len();
    found.extend(
        unused
            .into_iter()
            .map(|allow| unused_warning_allow(figure, allow)),
    );

    let others = missing_measures
        .len()
        .saturating_sub(1)
        .saturating_add(unused_count);
    for (allow, measured) in missing_measures {
        let mut diagnostic = without_max(figure, allow, measured);
        if let (Some(source), Some((_, val))) = (source, measured) {
            offer_max(source, allow, val, others, &mut retry, &mut diagnostic);
        }
        found.push(diagnostic);
    }
}

/// A001: an exception that names no finding.
fn unused_warning_allow(figure: &Figure, allow: &WarningAllow) -> Diagnostic {
    let items: Vec<String> = allow
        .items
        .iter()
        .map(|item| format!("'{}'", item.value))
        .collect();
    let n = allow.index;
    let mut diagnostic = Diagnostic::new(
        Code::A001,
        format!(
            "The exception allow[{n}] excuses nothing: there is no {} finding on {}.",
            allow.code.value,
            items.join(" and ")
        ),
    );
    let mut subject = figure.subject(None, &format!("allow[{n}]"), allow.span);
    subject.id = allow.items.first().map(|item| item.value.clone());
    diagnostic.subjects.push(subject);
    diagnostic
}

/// S015: an exception of a reading rule that does not state `max`.
fn without_max(
    figure: &Figure,
    allow: &WarningAllow,
    measured: Option<(&'static str, i32)>,
) -> Diagnostic {
    let path = format!("allow[{}]", allow.index);
    let message = match measured {
        Some((name, val)) => format!(
            "The exception {path} for {} must state `max`: the measured {name} is {}.",
            allow.code.value,
            number(val)
        ),
        None => format!(
            "The exception {path} for {} must state `max`.",
            allow.code.value
        ),
    };
    let mut diagnostic = Diagnostic::new(Code::S015, message);
    let mut subject = figure.subject(None, &path, allow.span);
    subject.id = allow.items.first().map(|item| item.value.clone());
    diagnostic.subjects.push(subject);
    diagnostic
}

/// The tried fix that states the measured value as `max`. `others` counts the errors of the
/// other exceptions; where there are none, those of the edited figure are counted.
fn offer_max(
    source: &str,
    allow: &WarningAllow,
    measured: i32,
    others: usize,
    retry: &mut impl FnMut(&[u8]) -> Option<(Size, Vec<Diagnostic>)>,
    diagnostic: &mut Diagnostic,
) {
    let val_text = number(measured);
    let Some(edit) = add_max_edit(source, allow, val_text.clone()) else {
        return;
    };
    let edits = vec![edit];
    let Some(text) = fixes::apply(source, &edits) else {
        return;
    };
    let Some((canvas, after)) = retry(text.as_bytes()) else {
        return;
    };
    let errors = if others == 0 {
        after
            .iter()
            .filter(|d| matches!(d.code(), Code::X001 | Code::X002))
            .count()
    } else {
        others
    };
    diagnostic.fixes.push(Fix::tried(
        format!("Set allow[{}].max = {val_text}", allow.index),
        edits,
        errors,
        Some(canvas),
    ));
}

/// Whether `allow`'s subjects match `diagnostic`'s subjects (in any order), regardless of code.
fn same_subjects(allow: &WarningAllow, diagnostic: &Diagnostic) -> bool {
    let mut had: Vec<&str> = diagnostic
        .subjects
        .iter()
        .filter_map(|s| s.id.as_deref().or(s.path.as_deref()))
        .collect();
    let mut named: Vec<&str> = allow.items.iter().map(|i| i.value.as_str()).collect();
    had.sort_unstable();
    named.sort_unstable();
    had == named
}

/// Retired warning exceptions (`W005` -> `W014`, `W004` -> `W029`, `W006` -> `W028`): migrate
/// the reason only when the replacement finding still applies to the same item, otherwise offer
/// removing the stale exception. Try one edit per run: a file may have arbitrarily many stale
/// exceptions.
pub(crate) fn retired(
    figure: &Figure,
    source: &str,
    found: &mut [Diagnostic],
    retry: impl FnOnce(&[u8]) -> Option<(Size, Vec<Diagnostic>)>,
) {
    let Some(old) = figure
        .allows
        .warnings
        .iter()
        .find(|a| matches!(a.code.value, Code::W004 | Code::W005 | Code::W006))
    else {
        return;
    };
    let path = format!("allow[{}]", old.index);
    let errors = found
        .iter()
        .filter(|d| d.code() == Code::A001)
        .count()
        .saturating_sub(1);

    let (note, replacement, measured) = match old.code.value {
        Code::W005 => {
            let replace = found.iter().any(legible::default_page)
                && old.items.first().is_some_and(|i| i.value == "figure");
            (
                " W005 has been retired; W014 now checks all text.",
                replace.then_some(Code::W014),
                None,
            )
        }
        Code::W004 => {
            let measure = found
                .iter()
                .find(|d| d.code() == Code::W029 && same_subjects(old, d))
                .and_then(|d| d.measurements.iter().next())
                .map(|(_, u)| u.0);
            (
                " W004 has been retired; W029 now measures edges that go a long way round.",
                measure.map(|_| Code::W029),
                measure,
            )
        }
        Code::W006 => {
            let measure = found
                .iter()
                .find(|d| d.code() == Code::W028 && same_subjects(old, d))
                .and_then(|d| d.measurements.iter().next())
                .map(|(_, u)| u.0);
            (
                " W006 has been retired; W028 now measures edges with more bends than needed.",
                measure.map(|_| Code::W028),
                measure,
            )
        }
        _ => return,
    };

    let Some(stale) = found.iter_mut().find(|d| {
        d.code() == Code::A001 && d.subjects.first().and_then(|s| s.path.as_ref()) == Some(&path)
    }) else {
        return;
    };
    stale.message.push_str(note);

    let (edits, title) = match (replacement, measured) {
        (Some(next_code), Some(val)) => {
            let Some(code_edit) = fixes::assign(
                source,
                &old.code.path,
                Some(old.code.span),
                0,
                format!("\"{next_code}\""),
            ) else {
                return;
            };
            let val_text = number(val);
            let Some(max_edit) = add_max_edit(source, old, val_text.clone()) else {
                return;
            };
            (
                vec![code_edit, max_edit],
                format!("Change {path}.code to {next_code} with max = {val_text}"),
            )
        }
        (Some(next_code), None) => {
            let Some(edit) = fixes::assign(
                source,
                &old.code.path,
                Some(old.code.span),
                0,
                format!("\"{next_code}\""),
            ) else {
                return;
            };
            (vec![edit], format!("Change {path}.code to {next_code}"))
        }
        (None, _) => {
            let span = old.span;
            let edit = Edit {
                path: path.clone(),
                op: EditOp::Remove,
                old: source.get(span.start()..span.end()).map(str::to_owned),
                value: None,
                line: LineIndex::new(source).position(span.start()).line,
                span,
                text: String::new(),
                file: None,
            };
            (vec![edit], format!("Remove the retired exception {path}"))
        }
    };
    let Some(text) = fixes::apply(source, &edits) else {
        return;
    };
    let Some((canvas, after)) = retry(text.as_bytes()) else {
        return;
    };
    if replacement == Some(Code::W014) && !after.iter().any(legible::default_page) {
        return;
    }
    if let Some(next_code) = replacement
        && next_code.is_reading_rule()
        && after
            .iter()
            .any(|d| d.code() == next_code && same_subjects(old, d))
    {
        return;
    }
    // Removing the last stale exception lets the run reach the pixel grid for the first time.
    let errors = if errors == 0 {
        after
            .iter()
            .filter(|d| matches!(d.code(), Code::X001 | Code::X002))
            .count()
    } else {
        errors
    };
    stale
        .fixes
        .push(Fix::tried(title, edits, errors, Some(canvas)));
}

/// The exception as an entry of `excused` gives it.
fn said(figure: &Figure, index: usize, span: Span, reason: &str) -> Excuse {
    let at = figure.subject(None, "allow", span).location;
    Excuse {
        index,
        line: at.map_or(0, |location| location.line()),
        reason: reason.to_owned(),
    }
}

/// The A001 of `allow[n]`.
fn excuses_nothing(figure: &Figure, decl: &AllowDecl) -> Diagnostic {
    let n = decl.index;
    let quoted = |item: &ItemRef| format!("'{}'", figure.report_id(item));
    let mut named = quoted(&decl.first.value);
    if let Some(second) = &decl.second {
        named = format!("{named} and {}", quoted(&second.value));
    }
    let code = Code::of_rule(decl.rule.value.rule());
    let mut diagnostic = Diagnostic::new(
        Code::A001,
        format!("The exception allow[{n}] excuses nothing: there is no {code} finding on {named}."),
    );
    diagnostic.subjects.push(figure.subject(
        Some(&decl.first.value),
        &format!("allow[{n}]"),
        decl.span,
    ));
    diagnostic
}
