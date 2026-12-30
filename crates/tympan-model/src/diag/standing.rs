//! What decides whether a figure passed: the run, its findings and the verdict on them. The
//! verdict is computed here and nowhere else, so that it cannot be stated or left stale.

use serde::Serialize;

use super::{Code, Counts, Diagnostic, Excused, Fix, KitInfo, Severity, Size};

/// What the run was about.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Run {
    /// The figure's file.
    pub figure: String,
    /// The kit, when one was resolved.
    pub kit: Option<KitInfo>,
    /// The canvas, when a scene was computed.
    pub canvas: Option<Size>,
}

/// What was found in the figure, in report order. A report hands it out to be read; it is
/// changed only through [`Report::amend`](super::Report::amend).
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Findings {
    /// The counts by severity.
    pub counts: Counts,
    /// The diagnostics.
    pub diagnostics: Vec<Diagnostic>,
    /// What the figure's exceptions excuse, in the order of the diagnostics.
    pub excused: Vec<Excused>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub(super) struct Verdict {
    pub(super) ok: bool,
    pub(super) sound: bool,
    pub(super) clean: bool,
}

impl Verdict {
    pub(super) fn of(run: &Run, findings: &Findings) -> Verdict {
        let sound = findings.counts.error == 0 && run.canvas.is_some() && run.kit.is_some();
        let has_blocking = findings.diagnostics.iter().any(|d| d.blocks);
        let has_reading = findings
            .diagnostics
            .iter()
            .any(|d| d.code.is_reading_rule())
            || findings
                .excused
                .iter()
                .any(|e| e.finding.code.is_reading_rule());
        Verdict {
            ok: sound && !has_blocking,
            sound,
            clean: sound && !has_reading,
        }
    }
}

/// By severity, source position and code, each diagnostic followed by those it causes.
pub(super) fn sort(diagnostics: &mut Vec<Diagnostic>) {
    let root = |i: usize| {
        diagnostics
            .get(i)
            .and_then(|d| d.cause)
            .filter(|&c| c != i && diagnostics.get(c).is_some_and(|c| c.cause.is_none()))
    };
    let key = |i: usize| {
        let at = root(i).unwrap_or(i);
        (
            diagnostics.get(at).map(Diagnostic::order),
            at,
            root(i).is_some(),
            diagnostics.get(i).map(Diagnostic::order),
        )
    };
    let mut order: Vec<usize> = (0..diagnostics.len()).collect();
    order.sort_by(|&a, &b| key(a).cmp(&key(b)));
    let causes: Vec<Option<usize>> = order
        .iter()
        .map(|&old| root(old).and_then(|c| order.iter().position(|&o| o == c)))
        .collect();
    let mut left: Vec<Option<Diagnostic>> = diagnostics.drain(..).map(Some).collect();
    for (old, cause) in order.into_iter().zip(causes) {
        if let Some(mut diagnostic) = left.get_mut(old).and_then(Option::take) {
            diagnostic.cause = cause;
            diagnostics.push(diagnostic);
        }
    }
}

/// The changes that may be made to the findings of a report that exists. None of them takes an
/// error away.
#[derive(Debug)]
pub struct Amendment<'a>(pub(super) &'a mut Findings);

impl Amendment<'_> {
    /// Says what the figure's exceptions excuse: names each from the catalogue, sorts them and
    /// counts them. It bears on `clean`, and neither on `sound` nor on `ok`.
    pub fn excuse(&mut self, mut excused: Vec<Excused>, slug: impl Fn(Code) -> String) {
        for entry in &mut excused {
            entry.finding.slug = slug(entry.finding.code);
        }
        excused.sort_by(|a, b| a.finding.order().cmp(&b.finding.order()));
        self.0.counts.excused = excused.len();
        self.0.excused = excused;
    }

    /// Drops the warnings that `keep` does not; errors stay.
    pub fn retain_warnings(&mut self, keep: impl Fn(&Diagnostic) -> bool) {
        let found = &mut *self.0;
        found
            .diagnostics
            .retain(|d| d.severity() == Severity::Error || keep(d));
        found.counts.warning = found.diagnostics.len().saturating_sub(found.counts.error);
    }

    /// Adds the warnings of the same figure in another theme, each one that no diagnostic here
    /// is about already: by its code and subjects. `theme` is named in a message that names none.
    /// Errors are left to the report of their own theme.
    pub fn add_warnings(&mut self, more: &[Diagnostic], theme: &str) {
        let found = &mut *self.0;
        for diagnostic in more {
            let known = found
                .diagnostics
                .iter()
                .any(|d| d.code == diagnostic.code && d.subjects == diagnostic.subjects);
            if diagnostic.severity() != Severity::Warning || known {
                continue;
            }
            let mut diagnostic = diagnostic.clone();
            diagnostic.cause = None;
            if !diagnostic.message.contains(" theme") {
                diagnostic.message = format!("In the {theme} theme: {}", diagnostic.message);
            }
            found.diagnostics.push(diagnostic);
            found.counts.warning = found.counts.warning.saturating_add(1);
        }
        sort(&mut found.diagnostics);
    }

    /// Adds what the exceptions excuse in another theme, each entry that none here is about
    /// already, as [`Amendment::add_warnings`] does with warnings.
    pub fn add_excused(&mut self, more: &[Excused], theme: &str) {
        let found = &mut *self.0;
        for entry in more {
            let (finding, had) = (&entry.finding, &found.excused);
            let known = had
                .iter()
                .any(|d| d.finding.code == finding.code && d.finding.subjects == finding.subjects);
            if finding.severity() != Severity::Warning || known {
                continue;
            }
            let mut entry = entry.clone();
            if !entry.finding.message.contains(" theme") {
                let message = &entry.finding.message;
                entry.finding.message = format!("In the {theme} theme: {message}");
            }
            found.excused.push(entry);
        }
        found
            .excused
            .sort_by(|a, b| a.finding.order().cmp(&b.finding.order()));
        found.counts.excused = found.excused.len();
    }

    /// Takes away each fix that `keep` refuses.
    pub fn retain_fixes(&mut self, mut keep: impl FnMut(&Fix) -> bool) {
        for diagnostic in &mut self.0.diagnostics {
            diagnostic.fixes.retain(&mut keep);
        }
    }
}
