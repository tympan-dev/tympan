//! A source tried with edits applied: what was asked, what the pipeline said and what it
//! cost of the run budget.

use super::*;

/// What the pipeline says of one text of a figure.
pub struct Ran {
    /// Every diagnostic.
    pub found: Vec<Diagnostic>,
    /// The canvas, when a scene was computed.
    pub canvas: Option<Size>,
    /// The width and height of each box as placed, in scene units rounded up.
    pub boxes: BTreeMap<Name, (i64, i64)>,
    /// The routing work it took.
    pub work: u64,
}

/// The pipeline as fixes are tried on it.
pub type Pipeline<'a> = dyn Fn(&[u8]) -> Ran + 'a;

/// An error as two runs can compare it: its code and what it is about.
pub(crate) type Key = (Code, Vec<String>);

/// Two unknown keys on the same item (such as `source` and `target`) have independent fixes.
pub(super) fn subject_key(code: Code, subject: &Subject) -> Option<&str> {
    if code == Code::S003 {
        subject.path.as_deref()
    } else {
        subject.id.as_deref().or(subject.path.as_deref())
    }
}

pub(crate) fn key(diagnostic: &Diagnostic) -> Key {
    let mut about: Vec<String> = diagnostic
        .subjects
        .iter()
        .filter_map(|s| subject_key(diagnostic.code(), s).map(str::to_owned))
        .collect();
    about.sort();
    about.dedup();
    (diagnostic.code(), about)
}

pub(super) fn errors(found: &[Diagnostic]) -> BTreeMap<Key, usize> {
    let mut counted = BTreeMap::new();
    for d in found.iter().filter(|d| d.severity() == Severity::Error) {
        let n: &mut usize = counted.entry(key(d)).or_default();
        *n = n.saturating_add(1);
    }
    counted
}

/// What one candidate did.
#[derive(Clone)]
pub(super) struct Outcome {
    pub(super) after: BTreeMap<Key, usize>,
    pub(super) clean: bool,
    /// What is wrong after and was not before: each error's subjects.
    pub(super) new: Vec<Vec<String>>,
    pub(super) canvas: Option<Size>,
    pub(super) errors: usize,
}

impl Outcome {
    /// Every one of `target` is gone and nothing is new.
    pub(super) fn solves(&self, target: &[Key]) -> bool {
        self.clean && self.gone(target)
    }

    pub(super) fn gone(&self, target: &[Key]) -> bool {
        target.iter().all(|k| !self.after.contains_key(k))
    }

    /// Every one of `target` is gone, and what is new is about other items: a fault that was
    /// there already, met now that the run goes further.
    pub(super) fn uncovers(&self, target: &[Key]) -> bool {
        let theirs: Vec<&String> = target.iter().flat_map(|(_, about)| about).collect();
        self.gone(target) && self.new.iter().flatten().all(|a| !theirs.contains(&a))
    }
}

/// The source, the pipeline and what is left of the budget.
pub(super) struct Trial<'a> {
    pub(super) source: &'a str,
    pub(super) pipeline: &'a Pipeline<'a>,
    pub(super) before: BTreeMap<Key, usize>,
    pub(super) lines: LineIndex,
    pub(super) runs: usize,
    /// Where the current task must stop.
    pub(super) limit: usize,
    /// Where the report must stop.
    pub(super) most: usize,
    /// The routing work of the runs so far.
    pub(super) work: u64,
    /// The first run computed no scene, so that it did not look at everything.
    pub(super) stopped: bool,
    /// Accept a fix that lets a stopped run go on and meet errors about other items.
    pub(super) uncovering: bool,
}

/// The source with `edits` made, `None` if they do not fit it.
#[must_use]
pub fn apply(source: &str, edits: &[Edit]) -> Option<String> {
    let mut ordered: Vec<&Edit> = edits.iter().collect();
    ordered.sort_by_key(|e| e.span);
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    for edit in ordered {
        out.push_str(source.get(at..edit.span.start())?);
        out.push_str(&edit.text);
        at = edit.span.end();
    }
    out.push_str(source.get(at..)?);
    Some(out)
}

impl Trial<'_> {
    /// Whether no more candidates may be run.
    pub(super) fn spent(&self) -> bool {
        self.runs >= self.limit.min(self.most) || self.work >= ROUTING_LIMIT
    }

    /// Runs the figure with `edits` made; `None` when the budget is spent.
    pub(super) fn run(&mut self, edits: &[Edit]) -> Option<(Outcome, Ran)> {
        if self.spent() {
            return None;
        }
        let text = apply(self.source, edits)?;
        self.runs = self.runs.saturating_add(1);
        let ran = (self.pipeline)(text.as_bytes());
        self.work = self.work.saturating_add(ran.work);
        let after = errors(&ran.found);
        let clean = after
            .iter()
            .all(|(k, n)| self.before.get(k).is_some_and(|had| n <= had));
        let count = after.values().sum();
        let new = after
            .iter()
            .filter(|(k, n)| self.before.get(*k).is_none_or(|had| had < *n))
            .map(|((_, about), _)| about.clone())
            .collect();
        let outcome = Outcome {
            after,
            clean,
            new,
            canvas: ran.canvas,
            errors: count,
        };
        Some((outcome, ran))
    }

    pub(super) fn solved(&mut self, edits: &[Edit], target: &[Key]) -> Option<Outcome> {
        let (outcome, _) = self.run(edits)?;
        let uncovered = self.uncovering && self.stopped && outcome.uncovers(target);
        (outcome.solves(target) || uncovered).then_some(outcome)
    }

    pub(super) fn line_of(&self, at: usize) -> usize {
        self.lines.position(at).line
    }

    pub(super) fn edit(
        &self,
        path: &str,
        op: EditOp,
        span: Span,
        value: Option<String>,
        text: String,
    ) -> Edit {
        let old = (op != EditOp::Add)
            .then(|| self.source.get(span.start()..span.end()))
            .flatten()
            .map(str::to_owned);
        Edit {
            path: path.to_owned(),
            op,
            old,
            value,
            line: self.line_of(span.start()),
            span,
            text,
            file: None,
        }
    }

    pub(super) fn set(&self, path: &str, span: Span, value: String) -> Edit {
        self.edit(path, EditOp::Set, span, Some(value.clone()), value)
    }

    /// Takes out the line, or the pair, that gives `path` the value at `span`. A comment on the
    /// line stays.
    pub(super) fn remove(&self, path: &str, span: Span) -> Option<Edit> {
        let name = path.rsplit('.').next()?;
        let line_start = self
            .source
            .get(..span.start())?
            .rfind('\n')
            .map_or(0, |i| i.saturating_add(1));
        let before = self.source.get(line_start..span.start())?;
        let pair = before.trim_start();
        if pair.strip_prefix(name)?.trim() != "=" {
            return None;
        }
        let rest = self.source.get(span.end()..)?;
        let line_end = rest.find('\n').map_or(rest.len(), |i| i.saturating_add(1));
        let tail = rest.get(..line_end)?.trim_start();
        let (from, to) = if tail.is_empty() {
            (line_start, span.end().saturating_add(line_end))
        } else if tail.starts_with('#') {
            let start = span.start().saturating_sub(pair.len());
            let comment = span.end().saturating_add(rest.find('#')?);
            (start, comment)
        } else {
            return None;
        };
        let mut edit = self.edit(
            path,
            EditOp::Remove,
            Span::new(from, to),
            None,
            String::new(),
        );
        edit.old = self.source.get(span.start()..span.end()).map(str::to_owned);
        edit.line = self.line_of(span.start());
        Some(edit)
    }

    /// Takes a pair that follows another in an inline table out, with its comma.
    pub(super) fn remove_after(&self, path: &str, span: Span) -> Option<Edit> {
        let name = path.rsplit('.').next()?;
        let before = self.source.get(..span.start())?.trim_end();
        let head = before.strip_suffix('=')?.trim_end().strip_suffix(name)?;
        let from = head.trim_end().strip_suffix(',')?.len();
        let span_of_pair = Span::new(from, span.end());
        let mut edit = self.edit(path, EditOp::Remove, span_of_pair, None, String::new());
        edit.old = self.source.get(span.start()..span.end()).map(str::to_owned);
        edit.line = self.line_of(span.start());
        Some(edit)
    }

    /// A new line `name = value` after the line on which `last` ends.
    pub(super) fn add(&self, path: &str, last: usize, value: String) -> Option<Edit> {
        let name = path.rsplit('.').next()?;
        let rest = self.source.get(last..)?;
        let newline = rest.find('\n');
        let mut at = newline.map_or(self.source.len(), |i| last.saturating_add(i));
        let windows = self.source.get(..at)?.ends_with('\r');
        if windows {
            at = at.saturating_sub(1);
        }
        let end_of_line = if windows || self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let line_start = self
            .source
            .get(..last)?
            .rfind('\n')
            .map_or(0, |i| i.saturating_add(1));
        let line = self.source.get(line_start..)?;
        let indent = line.get(..line.len().checked_sub(line.trim_start().len())?)?;
        let text = format!("{end_of_line}{indent}{name} = {value}");
        let mut edit = self.edit(path, EditOp::Add, Span::new(at, at), Some(value), text);
        // The line the new one becomes.
        edit.line = self.line_of(at).saturating_add(1);
        Some(edit)
    }
}
