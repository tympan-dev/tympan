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
use tympan_model::diag::{Code, Diagnostic, Excuse, Excused};
use tympan_model::figure::{AllowDecl, Figure, WarningAllow};
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::span::Span;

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
    let mut decls = figure.allows.iter();
    let decl = decls.find(|decl| names(figure, decl, items, violation))?;
    Some(said(figure, decl.index, decl.span, &decl.reason.value))
}

/// Resolves the figure's exceptions against the violations of its scene, as `check` found them
/// with no exception in the scene. `items` says what each scene item stands for.
#[must_use]
pub fn resolve(figure: &Figure, items: &ItemTable, violations: &[Finding]) -> Resolved {
    let mut used = vec![false; figure.allows.len()];
    let mut allows = Vec::new();
    for violation in violations {
        let mut named = false;
        for (decl, used) in figure.allows.iter().zip(&mut used) {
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
        let (Some(chart), Some(group), Some(second)) = (figure.chart(), violation.b, &decl.second)
        else {
            return false;
        };
        let part = ChartPart::Drawn(chart.drawn(group));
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

/// Applies the exceptions of warnings to `found`, the diagnostics of a figure with no error: each
/// warning that one names moves to `excused`, and each exception that names none is A001.
///
/// An exception is judged against what the figure says by itself, so `elsewhere` gives the
/// warnings of the kit's other themes; it is asked only when an exception for a warning of colour
/// names none here.
pub(crate) fn excuse_warnings(
    figure: &Figure,
    found: &mut Vec<Diagnostic>,
    excused: &mut Vec<Excused>,
    elsewhere: impl FnOnce() -> Vec<Diagnostic>,
) {
    let allows = &figure.warning_allows;
    if allows.is_empty() {
        return;
    }
    let mut unused: Vec<&WarningAllow> = allows.iter().collect();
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
    let of_colour = [Code::W002, Code::W008, Code::W011];
    if unused.iter().any(|a| of_colour.contains(&a.code.value)) {
        let more = elsewhere();
        unused.retain(|allow| !more.iter().any(|d| allow.names(d)));
    }
    found.extend(unused.into_iter().map(|allow| {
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
    }));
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
