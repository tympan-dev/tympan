//! Tried fixes and causes ([diagnostics RFC, "Tried fixes"]).
//!
//! Everything here is one operation: replace some bytes of the figure's source, run the whole
//! pipeline on the new text and compare the errors. Nothing is offered that was not run
//! (hard rule 8), and what is offered is the very bytes that were run.
//!
//! - **Cause.** For each override that bears on an error, the figure is run without it. The
//!   errors that are then gone, with nothing new, follow from that override. They are one
//!   group: the most basic of them carries the fixes and the others name it as their `cause`.
//! - **Fixes.** A fix removes every error of its group and adds none. The override's value is
//!   corrected first, by the smallest step that works; removing it comes after. Where no
//!   override is at fault, an edge may be given a lane or another leg for its label.
//!
//! A fix never removes a box or an edge, never changes a text a reader sees and never adds an
//! `[[allow]]`. At most [`MAX_RUNS`] candidate figures are run for one report, and fewer for a
//! large figure ([`budget`]). Runs also stop once they have taken as much routing work as one
//! figure may ([`ROUTING_LIMIT`]), the first run included: a figure that is slow to route is not
//! run again and again. There is no clock: the same figure gets the same report.
//!
//! [diagnostics RFC, "Tried fixes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#tried-fixes

use std::collections::{BTreeMap, BTreeSet};

use tympan_layout::ROUTING_LIMIT;
use tympan_model::chart::{Chart, Kind as ChartKind};
use tympan_model::diag::{Class, Code, Diagnostic, Edit, EditOp, Fix, Severity, Size, Subject};
use tympan_model::figure::{Figure, Grid, Lane, Port, PortAt, Side, TrackSpec};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, Name};
use tympan_model::span::{LineIndex, Located, Span};
use tympan_model::timeline::Timeline;

use crate::findings::number;
use crate::math::Repair;
use crate::pipeline::unplaced;
use crate::wrap;

/// The most candidate figures run for one report.
pub const MAX_RUNS: usize = 64;
/// Boxes and edges times runs that a report may spend: a large figure takes longer to run.
const WORK: usize = 4_000;
/// The fewest runs a large figure gets.
const FEWEST_RUNS: usize = 10;
/// The most spent on finding which override an error follows from.
const MAX_CAUSE_RUNS: usize = 12;
/// The most spent on the fixes of one group.
const MAX_GROUP_RUNS: usize = 24;
/// The most fixes offered for one diagnostic.
const MAX_OFFERED: usize = 2;
/// Sizes and gaps are not searched beyond this many units.
const FAR: i64 = 20_000;

/// The candidate runs a report of this figure may spend.
#[must_use]
pub fn budget(figure: &Figure) -> usize {
    let items = figure.boxes.len().saturating_add(figure.edges.len());
    WORK.checked_div(items)
        .unwrap_or(MAX_RUNS)
        .clamp(FEWEST_RUNS, MAX_RUNS)
}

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
fn subject_key(code: Code, subject: &Subject) -> Option<&str> {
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

fn errors(found: &[Diagnostic]) -> BTreeMap<Key, usize> {
    let mut counted = BTreeMap::new();
    for d in found.iter().filter(|d| d.severity() == Severity::Error) {
        let n: &mut usize = counted.entry(key(d)).or_default();
        *n = n.saturating_add(1);
    }
    counted
}

/// What one candidate did.
#[derive(Clone)]
struct Outcome {
    after: BTreeMap<Key, usize>,
    clean: bool,
    /// What is wrong after and was not before: each error's subjects.
    new: Vec<Vec<String>>,
    canvas: Option<Size>,
    errors: usize,
}

impl Outcome {
    /// Every one of `target` is gone and nothing is new.
    fn solves(&self, target: &[Key]) -> bool {
        self.clean && self.gone(target)
    }

    fn gone(&self, target: &[Key]) -> bool {
        target.iter().all(|k| !self.after.contains_key(k))
    }

    /// Every one of `target` is gone, and what is new is about other items: a fault that was
    /// there already, met now that the run goes further.
    fn uncovers(&self, target: &[Key]) -> bool {
        let theirs: Vec<&String> = target.iter().flat_map(|(_, about)| about).collect();
        self.gone(target) && self.new.iter().flatten().all(|a| !theirs.contains(&a))
    }
}

/// The source, the pipeline and what is left of the budget.
struct Trial<'a> {
    source: &'a str,
    pipeline: &'a Pipeline<'a>,
    before: BTreeMap<Key, usize>,
    lines: LineIndex,
    runs: usize,
    /// Where the current task must stop.
    limit: usize,
    /// Where the report must stop.
    most: usize,
    /// The routing work of the runs so far.
    work: u64,
    /// The first run computed no scene, so that it did not look at everything.
    stopped: bool,
    /// Accept a fix that lets a stopped run go on and meet errors about other items.
    uncovering: bool,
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
    fn spent(&self) -> bool {
        self.runs >= self.limit.min(self.most) || self.work >= ROUTING_LIMIT
    }

    /// Runs the figure with `edits` made; `None` when the budget is spent.
    fn run(&mut self, edits: &[Edit]) -> Option<(Outcome, Ran)> {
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

    fn solved(&mut self, edits: &[Edit], target: &[Key]) -> Option<Outcome> {
        let (outcome, _) = self.run(edits)?;
        let uncovered = self.uncovering && self.stopped && outcome.uncovers(target);
        (outcome.solves(target) || uncovered).then_some(outcome)
    }

    fn line_of(&self, at: usize) -> usize {
        self.lines.position(at).line
    }

    fn edit(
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

    fn set(&self, path: &str, span: Span, value: String) -> Edit {
        self.edit(path, EditOp::Set, span, Some(value.clone()), value)
    }

    /// Takes out the line, or the pair, that gives `path` the value at `span`. A comment on the
    /// line stays.
    fn remove(&self, path: &str, span: Span) -> Option<Edit> {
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
    fn remove_after(&self, path: &str, span: Span) -> Option<Edit> {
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
    fn add(&self, path: &str, last: usize, value: String) -> Option<Edit> {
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

/// Standing bars whose names or values have no room are tried lying down.
fn lie_down(source: &str, pipeline: &Pipeline<'_>, chart: &Chart, found: &mut [Diagnostic]) {
    let crowded = |d: &Diagnostic| matches!(d.code(), Code::G002 | Code::G005);
    let target: Vec<Key> = found.iter().filter(|d| crowded(d)).map(key).collect();
    let standing = match chart.kind {
        ChartKind::Bar => !chart.bars.horizontal,
        ChartKind::Line
        | ChartKind::Area
        | ChartKind::Scatter
        | ChartKind::Heatmap
        | ChartKind::Waffle => false,
    };
    if !standing || target.is_empty() {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    let path = format!("chart.{}.horizontal", chart.name.value);
    let Some(edit) = trial.add(&path, chart.name.span.end(), "true".to_owned()) else {
        return;
    };
    let edits = vec![edit];
    let Some(outcome) = trial.solved(&edits, &target) else {
        return;
    };
    if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
        let fix = Fix::tried(
            format!("Set {path} to true"),
            edits,
            outcome.errors,
            outcome.canvas,
        );
        diagnostic.fixes.push(fix);
    }
}

/// A chart whose labels have no room is tried a quarter and a half larger, and the first size
/// that clears them all is offered.
fn enlarge(source: &str, pipeline: &Pipeline<'_>, chart: &Chart, found: &mut [Diagnostic]) {
    let crowded =
        |d: &Diagnostic| matches!(d.code(), Code::G002 | Code::G005 | Code::G013 | Code::G016);
    let target: Vec<Key> = found.iter().filter(|d| crowded(d)).map(key).collect();
    if target.is_empty() {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    // Fewer words before a larger chart: a mark without its note.
    for (n, mark) in chart.marks.iter().enumerate() {
        let Some(note) = &mark.note else { continue };
        let removal = trial.remove(&note.path, note.span);
        let Some(edit) = removal.or_else(|| trial.remove_after(&note.path, note.span)) else {
            continue;
        };
        let edits = vec![edit];
        let Some(outcome) = trial.solved(&edits, &target) else {
            continue;
        };
        if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
            let fix = Fix::tried(
                format!("Take out chart.{}.marks[{n}].note", chart.name.value),
                edits,
                outcome.errors,
                outcome.canvas,
            );
            diagnostic.fixes.push(fix);
        }
        break;
    }
    let units = |v: i32| v.checked_div(1024).unwrap_or(0);
    let (width, height) = chart.size.as_ref().map_or_else(
        || {
            let (width, height) = tympan_chart::default_size(chart);
            (units(width), units(height))
        },
        |s| (units(s.value.0), units(s.value.1)),
    );
    let path = format!("chart.{}.size", chart.name.value);
    for quarters in [5, 6] {
        let larger = |v: i32| v.saturating_mul(quarters) >> 2;
        let value = format!("[{}, {}]", larger(width), larger(height));
        let edit = match &chart.size {
            Some(stated) => Some(trial.set(&path, stated.span, value.clone())),
            None => trial.add(&path, chart.name.span.end(), value.clone()),
        };
        let Some(edit) = edit else { return };
        let edits = vec![edit];
        let Some(outcome) = trial.solved(&edits, &target) else {
            continue;
        };
        if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
            let fix = Fix::tried(
                format!("Set {path} to {value}"),
                edits,
                outcome.errors,
                outcome.canvas,
            );
            diagnostic.fixes.push(fix);
        }
        return;
    }
}

/// A bar chart that left values out is tried lying down, then a quarter and a half larger, and
/// the first that writes them all with no error is offered. Nothing to do without a W015.
pub fn offer_left_out(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let Some(left) = found.iter().position(|d| d.code() == Code::W015) else {
        return;
    };
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    let after = chart.name.span.end();
    let mut candidates = Vec::new();
    if chart.kind == ChartKind::Bar && !chart.bars.horizontal {
        let path = format!("chart.{}.horizontal", chart.name.value);
        let edit = trial.add(&path, after, "true".to_owned());
        candidates.push((format!("Set {path} to true"), edit));
    }
    let units = |v: i32| v.checked_div(1024).unwrap_or(0);
    let (width, height) = chart.size.as_ref().map_or_else(
        || {
            let (width, height) = tympan_chart::default_size(chart);
            (units(width), units(height))
        },
        |s| (units(s.value.0), units(s.value.1)),
    );
    let path = format!("chart.{}.size", chart.name.value);
    for quarters in [5, 6] {
        let larger = |v: i32| v.saturating_mul(quarters) >> 2;
        let value = format!("[{}, {}]", larger(width), larger(height));
        let edit = match &chart.size {
            Some(stated) => Some(trial.set(&path, stated.span, value.clone())),
            None => trial.add(&path, after, value.clone()),
        };
        candidates.push((format!("Set {path} to {value}"), edit));
    }
    for (what, edit) in candidates {
        let Some(edit) = edit else { continue };
        let edits = vec![edit];
        let Some((outcome, ran)) = trial.run(&edits) else {
            return;
        };
        if !outcome.clean || ran.found.iter().any(|d| d.code() == Code::W015) {
            continue;
        }
        if let Some(diagnostic) = found.get_mut(left) {
            let fix = Fix::tried(what, edits, outcome.errors, outcome.canvas);
            diagnostic.fixes.push(fix);
        }
        return;
    }
}

/// Numbers that look like Unix time are offered the key that reads them as times. Nothing to do
/// without a W016.
pub fn offer_unix_time(
    source: &str,
    pipeline: &Pipeline<'_>,
    chart: &Chart,
    found: &mut [Diagnostic],
) {
    let Some(warned) = found.iter().position(|d| d.code() == Code::W016) else {
        return;
    };
    let column = &chart.x_column;
    let written = source.get(column.span.start()..column.span.end());
    let (Some(kind), Some(written)) = (tympan_chart::looks_like_unix_time(chart), written) else {
        return;
    };
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    // `x = "t"` becomes a table; `x = { column = "t" }` takes one more key.
    let value = if column.path.ends_with(".column") {
        format!("{written}, time = \"{kind}\"")
    } else {
        format!("{{ column = {written}, time = \"{kind}\" }}")
    };
    let edits = vec![trial.set(&column.path, column.span, value)];
    let Some((outcome, ran)) = trial.run(&edits) else {
        return;
    };
    if outcome.clean
        && !ran.found.iter().any(|d| d.code() == Code::W016)
        && let Some(diagnostic) = found.get_mut(warned)
    {
        let what = format!("Add time = \"{kind}\" to chart.{}.x", chart.name.value);
        let fix = Fix::tried(what, edits, outcome.errors, outcome.canvas);
        diagnostic.fixes.push(fix);
    }
}

/// The byte offset just past the closing `]` of an array literal, starting at `after`.
fn array_close(source: &str, after: usize) -> Option<usize> {
    let rest = source.get(after..)?;
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            ']' => return Some(after.saturating_add(i).saturating_add(1)),
            '"' => {
                while let Some((_, q)) = chars.next() {
                    if q == '\\' {
                        chars.next();
                    } else if q == '"' {
                        break;
                    }
                }
            }
            '\'' => {
                for (_, q) in chars.by_ref() {
                    if q == '\'' {
                        break;
                    }
                }
            }
            '#' => {
                for (_, q) in chars.by_ref() {
                    if q == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    None
}

/// The byte offset at the end of the last key of `edge`'s table, outside any array literal.
pub(crate) fn edge_end(source: &str, edge: &tympan_model::figure::EdgeDecl) -> usize {
    let mut last = [edge.from.span, edge.to.span]
        .into_iter()
        .chain(edge.label.as_ref().map(|v| v.span))
        .chain(edge.from_label.as_ref().map(|v| v.span))
        .chain(edge.to_label.as_ref().map(|v| v.span))
        .chain(edge.color.as_ref().map(|v| v.span))
        .chain(edge.style.as_ref().map(|v| v.span))
        .chain(edge.id.as_ref().map(|v| v.span))
        .chain(edge.from_port.as_ref().map(|v| v.span))
        .chain(edge.to_port.as_ref().map(|v| v.span))
        .chain(edge.from_head.as_ref().map(|v| v.span))
        .chain(edge.to_head.as_ref().map(|v| v.span))
        .chain(edge.lane.as_ref().map(|v| v.span))
        .chain(edge.trunk.as_ref().map(|v| v.span))
        .chain(edge.via.as_ref().map(|v| v.span))
        .chain(edge.reveal.as_ref().map(|v| v.span))
        .map(Span::end)
        .max()
        .unwrap_or(0);
    if edge.list_entry().is_some() {
        let after = if edge.to.path.ends_with(']') {
            edge.to.span.end()
        } else {
            edge.from.span.end()
        };
        if let Some(close) = array_close(source, after) {
            last = last.max(close);
        }
    }
    last
}

/// The edit that takes out the key `path` gives at `stated`, when it has its own line or pair.
pub(crate) fn unassign(source: &str, path: &str, stated: Span) -> Option<Edit> {
    let trial = Trial {
        source,
        pipeline: &|_| unplaced(Vec::new()),
        before: BTreeMap::new(),
        lines: LineIndex::new(source),
        runs: 0,
        limit: 0,
        most: 0,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    trial.remove(path, stated)
}

/// The edit that gives `path` the value: in place of the one at `stated`, else as a new line
/// after the line on which `after` falls.
pub(crate) fn assign(
    source: &str,
    path: &str,
    stated: Option<Span>,
    after: usize,
    value: String,
) -> Option<Edit> {
    let trial = Trial {
        source,
        pipeline: &|_| unplaced(Vec::new()),
        before: BTreeMap::new(),
        lines: LineIndex::new(source),
        runs: 0,
        limit: 0,
        most: 0,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    match stated {
        Some(span) => Some(trial.set(path, span, value)),
        None => trial.add(path, after, value),
    }
}

/// A chart's one fix: an end of its y axis that leaves values out is moved past them, and
/// offered if that run has that error gone and nothing new.
fn widen(
    source: &str,
    pipeline: &Pipeline<'_>,
    candidates: &[tympan_chart::Widening],
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for candidate in candidates {
        let Some(diagnostic) = found.iter_mut().find(|d| {
            d.code() == Code::G014
                && d.subjects
                    .iter()
                    .any(|s| s.path.as_deref() == Some(&candidate.path))
        }) else {
            continue;
        };
        let target = [key(diagnostic)];
        let edits = vec![trial.set(&candidate.path, candidate.span, candidate.value.clone())];
        if let Some(outcome) = trial.solved(&edits, &target) {
            diagnostic.fixes.push(Fix::tried(
                format!("Widen {} to {}", candidate.path, candidate.value),
                edits,
                outcome.errors,
                outcome.canvas,
            ));
        }
    }
}

/// An end of the axis that leaves zero out of a bar or an area chart is put at zero, and
/// offered if that run has the error gone and nothing new.
fn from_zero(source: &str, pipeline: &Pipeline<'_>, chart: &Chart, found: &mut [Diagnostic]) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G015) {
        let ends = [&chart.y.from, &chart.y.to].into_iter().flatten();
        let Some(end) = ends.into_iter().find(|end| {
            let mut subjects = diagnostic.subjects.iter();
            subjects.any(|s| s.path.as_deref() == Some(&end.path))
        }) else {
            continue;
        };
        let target = [key(diagnostic)];
        let edits = vec![trial.set(&end.path, end.span, "0".to_owned())];
        if let Some(outcome) = trial.solved(&edits, &target) {
            diagnostic.fixes.push(Fix::tried(
                format!("Set {} to 0", end.path),
                edits,
                outcome.errors,
                outcome.canvas,
            ));
        }
    }
}

/// A label too long for its cloud is offered broken at the space nearest its middle.
fn broken(figure: &Figure, source: &str, pipeline: &Pipeline<'_>, found: &mut [Diagnostic]) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: budget(figure),
        most: budget(figure),
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G010) {
        let Some(decl) = figure.boxes.iter().find(|decl| {
            diagnostic
                .subjects
                .iter()
                .any(|s| s.path.as_deref() == Some(&decl.label.path))
        }) else {
            continue;
        };
        // A default label points at the box header, not a value we can replace.
        if decl.label.span == decl.name.span {
            continue;
        }
        let text = &decl.label.value;
        let middle = text.len() >> 1;
        let Some((at, _)) = text
            .match_indices(' ')
            .min_by_key(|(at, _)| at.abs_diff(middle))
        else {
            continue;
        };
        let (Some(first), Some(rest)) = (text.get(..at), text.get(at.saturating_add(1)..)) else {
            continue;
        };
        let value = format!("{first}\n{rest}")
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        let target = [key(diagnostic)];
        let edits = vec![trial.set(&decl.label.path, decl.label.span, format!("\"{value}\""))];
        if let Some(outcome) = trial.solved(&edits, &target) {
            let name = title(&edits);
            diagnostic
                .fixes
                .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
}

/// A box fixed at both sizes, too small for its outline, is offered both sizes at once: neither
/// alone would do.
fn both_sizes(figure: &Figure, source: &str, pipeline: &Pipeline<'_>, found: &mut [Diagnostic]) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: budget(figure),
        most: budget(figure),
        work: 0,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G010) {
        let needed = |key| diagnostic.measurements.get(key).map(|v| ceiling(v.0));
        let (Some(width), Some(height)) = (needed("width_needed"), needed("height_needed")) else {
            continue;
        };
        let Some(fixed) = figure.boxes.iter().find_map(|decl| {
            let fixed = (decl.width.as_ref()?, decl.height.as_ref()?);
            let named = diagnostic
                .subjects
                .iter()
                .any(|s| s.path.as_deref() == Some(&fixed.0.path));
            named.then_some(fixed)
        }) else {
            continue;
        };
        let target = [key(diagnostic)];
        let edits = vec![
            trial.set(&fixed.0.path, fixed.0.span, width.to_string()),
            trial.set(&fixed.1.path, fixed.1.span, height.to_string()),
        ];
        if let Some(outcome) = trial.solved(&edits, &target) {
            let name = title(&edits);
            diagnostic
                .fixes
                .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
}

/// An override the figure states.
#[derive(Clone)]
struct Knob {
    path: String,
    span: Span,
    owner: Owner,
    kind: Kind,
}

#[derive(Clone, PartialEq, Eq)]
enum Owner {
    Grid(Option<Name>),
    Box(Name),
    Edge(usize),
}

/// In the order in which one is preferred to another that explains the same errors.
#[derive(Clone)]
enum Kind {
    /// `offset` of a box or `label_offset` of an edge, in sub-units.
    Nudge(Point),
    /// A fixed or least width (`x`) or height.
    Size {
        x: bool,
        value: i32,
    },
    Track(i32),
    Gap(i32),
    Padding,
    Port(Port),
    Lane(Lane),
    Via(Vec<Point>),
    LabelAt(usize),
    /// `align` or `heading`.
    Place,
}

impl Kind {
    fn preference(&self) -> u8 {
        match self {
            Kind::Nudge(_) => 0,
            Kind::Size { .. } => 1,
            Kind::Track(_) | Kind::Gap(_) => 2,
            Kind::Padding => 3,
            Kind::Port(_) => 4,
            Kind::Lane(_) => 5,
            Kind::LabelAt(_) => 6,
            Kind::Via(_) => 7,
            Kind::Place => 8,
        }
    }
}

fn knob<T>(
    out: &mut Vec<Knob>,
    value: Option<&Located<T>>,
    owner: &Owner,
    kind: impl Fn(&T) -> Kind,
) {
    if let Some(value) = value {
        out.push(Knob {
            path: value.path.clone(),
            span: value.span,
            owner: owner.clone(),
            kind: kind(&value.value),
        });
    }
}

fn grid_knobs(out: &mut Vec<Knob>, grid: &Grid, name: Option<&Name>) {
    let owner = Owner::Grid(name.cloned());
    let lists = [
        (&grid.columns, false),
        (&grid.rows, false),
        (&grid.column_gaps, true),
        (&grid.row_gaps, true),
    ];
    for (list, gap) in lists {
        for entry in list.iter().flatten() {
            let TrackSpec::Fixed(size) = entry.value else {
                continue;
            };
            // A scalar `gap` stands in every entry: it is one override.
            if out.iter().all(|k| k.span != entry.span) {
                knob(out, Some(entry), &owner, |_| {
                    if gap {
                        Kind::Gap(size)
                    } else {
                        Kind::Track(size)
                    }
                });
            }
        }
    }
    knob(out, grid.padding.as_ref(), &owner, |_| Kind::Padding);
}

/// Every override of the figure, in source order.
fn knobs(figure: &Figure) -> Vec<Knob> {
    let mut out = Vec::new();
    grid_knobs(&mut out, &figure.grid, None);
    for decl in &figure.boxes {
        let owner = Owner::Box(decl.name.value.clone());
        let sizes = [
            (&decl.width, true),
            (&decl.height, false),
            (&decl.min_width, true),
            (&decl.min_height, false),
        ];
        for (size, x) in sizes {
            knob(&mut out, size.as_ref(), &owner, |&value| Kind::Size {
                x,
                value,
            });
        }
        knob(&mut out, decl.offset.as_ref(), &owner, |&p| Kind::Nudge(p));
        knob(&mut out, decl.align.as_ref(), &owner, |_| Kind::Place);
        if let Some(container) = &decl.container {
            grid_knobs(&mut out, &container.grid, Some(&decl.name.value));
            knob(&mut out, container.heading.as_ref(), &owner, |_| {
                Kind::Place
            });
        }
    }
    for (n, edge) in figure.edges.iter().enumerate() {
        let owner = Owner::Edge(n);
        let push_once = |out: &mut Vec<Knob>, span: Span| out.iter().all(|k| k.span != span);
        if let Some(p) = edge.from_port.as_ref()
            && push_once(&mut out, p.span)
        {
            knob(&mut out, Some(p), &owner, |&p| Kind::Port(p));
        }
        if let Some(p) = edge.to_port.as_ref()
            && push_once(&mut out, p.span)
        {
            knob(&mut out, Some(p), &owner, |&p| Kind::Port(p));
        }
        if let Some(l) = edge.lane.as_ref()
            && push_once(&mut out, l.span)
        {
            knob(&mut out, Some(l), &owner, |&l| Kind::Lane(l));
        }
        if let Some(via) = edge.via.as_ref()
            && push_once(&mut out, via.span)
        {
            knob(&mut out, Some(via), &owner, |v| Kind::Via(v.clone()));
        }
        if let Some(label_at) = edge.label_at.as_ref()
            && push_once(&mut out, label_at.span)
        {
            knob(&mut out, Some(label_at), &owner, |n| Kind::LabelAt(n.get()));
        }
        if let Some(label_offset) = edge.label_offset.as_ref()
            && push_once(&mut out, label_offset.span)
        {
            knob(&mut out, Some(label_offset), &owner, |&p| Kind::Nudge(p));
        }
    }
    out.sort_by_key(|k| k.span);
    out
}

/// The boxes and edges a diagnostic is about, by its subjects' paths.
fn about<'a>(figure: &Figure, diagnostic: &'a Diagnostic) -> (BTreeSet<&'a str>, BTreeSet<usize>) {
    let (mut boxes, mut edges) = (BTreeSet::new(), BTreeSet::new());
    for path in diagnostic.subjects.iter().filter_map(|s| s.path.as_deref()) {
        if let Some(rest) = path.strip_prefix("box.") {
            boxes.insert(rest.split('.').next().unwrap_or(rest));
        }
        if let Some(rest) = path.strip_prefix("edge[")
            && let Some((table_num, after)) = rest.split_once(']')
        {
            let table = format!("edge[{table_num}]");
            let mut matched = false;
            if after.starts_with(".to[") || after.starts_with(".from[") {
                for (i, edge) in figure.edges.iter().enumerate() {
                    if edge.list_entry() == Some(path) {
                        edges.insert(i);
                        matched = true;
                    }
                }
            } else {
                for (i, edge) in figure.edges.iter().enumerate() {
                    if edge.table_path() == Some(table.as_str()) {
                        edges.insert(i);
                        matched = true;
                    }
                }
            }
            if !matched && let Ok(n) = table_num.parse::<usize>() {
                edges.insert(n);
            }
        }
    }
    (boxes, edges)
}

/// How likely `knob` is to bear on `diagnostic`: 3 it is named, 2 it is on what the diagnostic
/// is about, 1 it is a grid's, 0 neither.
fn bears(figure: &Figure, knob: &Knob, diagnostic: &Diagnostic) -> u8 {
    let named = diagnostic.subjects.iter().any(|s| {
        s.path.as_deref() == Some(&knob.path) || s.location.is_some_and(|l| l.span() == knob.span)
    });
    if named {
        return 3;
    }
    let (boxes, edges) = about(figure, diagnostic);
    let ends = |n: usize, name: &Name| {
        figure
            .edges
            .get(n)
            .is_some_and(|e| &e.from.value == name || &e.to.value == name)
    };
    let on = match &knob.owner {
        Owner::Grid(_) => return 1,
        Owner::Box(name) => boxes.contains(name.as_str()) || edges.iter().any(|&n| ends(n, name)),
        Owner::Edge(n) => {
            edges.contains(n)
                || figure
                    .edges
                    .get(*n)
                    .and_then(tympan_model::figure::EdgeDecl::table_path)
                    .is_some_and(|table| {
                        edges.iter().any(|&m| {
                            figure
                                .edges
                                .get(m)
                                .and_then(tympan_model::figure::EdgeDecl::table_path)
                                == Some(table)
                        })
                    })
        }
    };
    if on { 2 } else { 0 }
}

/// G017's fix: the port of the end that misses its outline is put at the middle of a side, the
/// side it is on first, and offered if that run has the error gone and nothing new.
fn centred(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    work: u64,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: budget(figure),
        most: budget(figure),
        work,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G017) {
        // The subject is the edge's `from` or `to`, whichever end misses.
        let Some((n, end)) = diagnostic.subjects.iter().find_map(|s| {
            let path = s.path.as_deref()?;
            figure.edges.iter().enumerate().find_map(|(i, edge)| {
                if edge.from.path == path {
                    Some((i, "from"))
                } else if edge.to.path == path {
                    Some((i, "to"))
                } else {
                    None
                }
            })
        }) else {
            continue;
        };
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        let Some(table) = edge.table_path() else {
            continue;
        };
        let port = if end == "from" {
            edge.from_port.as_ref()
        } else {
            edge.to_port.as_ref()
        };
        let path = format!("{table}.{end}_port");
        let last = edge_end(source, edge);
        // The side the message names, then the others.
        let mut values: Vec<String> = diagnostic
            .message
            .split('"')
            .nth(1)
            .map(|v| format!("\"{v}\""))
            .into_iter()
            .collect();
        for side in ["n", "e", "s", "w"] {
            let value = format!("\"{side}:1/2\"");
            if !values.contains(&value) {
                values.push(value);
            }
        }
        let target = [key(diagnostic)];
        for value in values {
            if diagnostic.fixes.len() >= MAX_OFFERED {
                break;
            }
            let edit = match port {
                Some(port) => Some(trial.set(&path, port.span, value)),
                None => trial.add(&path, last, value),
            };
            let Some(edit) = edit else {
                continue;
            };
            let edits = vec![edit];
            if let Some(outcome) = trial.solved(&edits, &target) {
                let name = title(&edits);
                diagnostic
                    .fixes
                    .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
            }
        }
    }
}

/// One error's group: the override it follows from, if one was found.
struct Group {
    members: Vec<usize>,
    knobs: Vec<usize>,
}

/// The order in which the errors of one group are taken to cause one another.
fn basic(code: Code) -> u8 {
    let order = [
        Code::G010,
        Code::G012,
        Code::S017,
        Code::S013,
        Code::G003,
        Code::G004,
        Code::G002,
        Code::G006,
        Code::G009,
        Code::G008,
        Code::G007,
        Code::G001,
        Code::G005,
    ];
    let at = order.iter().position(|&c| c == code);
    at.and_then(|n| u8::try_from(n).ok()).unwrap_or(u8::MAX)
}

/// Which errors follow from which override. Each override that bears on an error is run
/// without; those that leave something gone and nothing new explain it.
fn grouped(
    trial: &mut Trial<'_>,
    figure: &Figure,
    knobs: &[Knob],
    found: &[Diagnostic],
    open: &[usize],
) -> (Vec<Group>, Vec<Option<Outcome>>) {
    let mut ranked: Vec<(u8, usize)> = knobs
        .iter()
        .enumerate()
        .filter_map(|(n, knob)| {
            let rank = open
                .iter()
                .filter_map(|&i| found.get(i))
                .map(|d| bears(figure, knob, d))
                .max()?;
            // An override that seems to bear on nothing is tried last: a wide box can leave
            // another box's loop without room.
            Some((rank, n))
        })
        .collect();
    ranked.sort_by_key(|&(rank, n)| (std::cmp::Reverse(rank), n));
    let mut without: Vec<Option<Outcome>> = knobs.iter().map(|_| None).collect();
    trial.limit = MAX_CAUSE_RUNS.min(trial.most.div_euclid(3));
    for &(_, n) in &ranked {
        let Some(edit) = knobs.get(n).and_then(|k| removal(trial, k)) else {
            continue;
        };
        let Some((outcome, _)) = trial.run(&[edit]) else {
            break;
        };
        if let Some(slot) = without.get_mut(n) {
            *slot = Some(outcome);
        }
    }
    let explains = |n: usize, i: usize| {
        without.get(n).and_then(Option::as_ref).is_some_and(|o| {
            o.clean && found.get(i).is_some_and(|d| !o.after.contains_key(&key(d)))
        })
    };
    let preference = |n: usize| knobs.get(n).map_or(u8::MAX, |k| k.kind.preference());
    let mut left: Vec<usize> = open.to_vec();
    let mut groups = Vec::new();
    loop {
        let best = ranked
            .iter()
            .map(|&(rank, n)| {
                let count = left.iter().filter(|&&i| explains(n, i)).count();
                (
                    count,
                    std::cmp::Reverse(preference(n)),
                    rank,
                    std::cmp::Reverse(n),
                )
            })
            .filter(|&(count, ..)| count > 0)
            .max();
        let Some((.., std::cmp::Reverse(n))) = best else {
            break;
        };
        let (members, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|&&i| explains(n, i));
        left = rest;
        // The others that would remove the whole group are alternatives.
        let mut all = vec![n];
        let mut others: Vec<usize> = ranked
            .iter()
            .map(|&(_, m)| m)
            .filter(|&m| m != n && members.iter().all(|&i| explains(m, i)))
            .collect();
        others.sort_by_key(|&m| preference(m));
        all.extend(others);
        groups.push(Group {
            members,
            knobs: all,
        });
    }
    groups.extend(left.into_iter().map(|i| {
        Group {
            members: vec![i],
            knobs: ranked
                .iter()
                .filter(|&&(rank, _)| rank > 1)
                .map(|&(_, n)| n)
                .filter(|&n| {
                    found
                        .get(i)
                        .is_some_and(|d| knobs.get(n).is_some_and(|k| bears(figure, k, d) > 1))
                })
                .collect(),
        }
    }));
    (groups, without)
}

/// The edit that makes `knob`'s default apply.
fn removal(trial: &Trial<'_>, knob: &Knob) -> Option<Edit> {
    if knob.path.ends_with(']') && matches!(knob.kind, Kind::Track(_) | Kind::Gap(_)) {
        return Some(trial.set(&knob.path, knob.span, "\"fit\"".to_owned()));
    }
    trial.remove(&knob.path, knob.span)
}

/// A fix as it is put together: the edits and what they did.
type Found = (Vec<Edit>, Outcome);

/// Whole units, rounded towards zero.
fn whole(subunits: i64) -> i64 {
    // The divisor is a positive constant.
    subunits.checked_div(1024).unwrap_or_default()
}

/// Whole units, rounded up.
fn ceiling(subunits: i32) -> i64 {
    i64::from(subunits).saturating_add(1023).div_euclid(1024)
}

/// The value nearest `from`, which does not work, on the way to `to`, which does: each value
/// run is a whole number, and the last that worked is returned.
fn nearest(
    from: i64,
    mut good: (i64, Found),
    mut test: impl FnMut(i64) -> Option<Option<Found>>,
) -> (i64, Found) {
    let mut bad = from;
    while good.0.abs_diff(bad) > 1 {
        let middle = bad.saturating_add(good.0.saturating_sub(bad).div_euclid(2));
        match test(middle) {
            Some(Some(found)) => good = (middle, found),
            Some(None) => bad = middle,
            None => break,
        }
    }
    good
}

/// Fixes that give a size, a gap, a track or a padding another value.
fn resized(
    trial: &mut Trial<'_>,
    knob: &Knob,
    target: &[Key],
    group: &[&Diagnostic],
    natural: Option<i64>,
) -> Option<Found> {
    let old = match knob.kind {
        Kind::Size { value, .. } | Kind::Track(value) | Kind::Gap(value) => whole(i64::from(value)),
        Kind::Padding => trial
            .source
            .get(knob.span.start()..knob.span.end())?
            .parse()
            .ok()?,
        Kind::Nudge(_)
        | Kind::Port(_)
        | Kind::Lane(_)
        | Kind::Via(_)
        | Kind::LabelAt(_)
        | Kind::Place => return None,
    };
    let mut test = |value: i64| -> Option<Option<Found>> {
        let edit = trial.set(&knob.path, knob.span, value.to_string());
        let (outcome, _) = trial.run(std::slice::from_ref(&edit))?;
        Some(outcome.solves(target).then(|| (vec![edit], outcome)))
    };
    let measured = |names: &[&str]| {
        group
            .iter()
            .flat_map(|d| d.measurements.iter())
            .filter(|(name, _)| names.contains(name))
            .map(|(_, v)| ceiling(v.0))
            .max()
    };
    if matches!(knob.kind, Kind::Padding) {
        let good = test(0)??;
        return Some(nearest(old, (0, good), test).1);
    }
    // A misfit says what is needed.
    let needed = group
        .iter()
        .filter(|d| d.code() == Code::G010)
        .filter(|d| {
            d.subjects
                .iter()
                .any(|s| s.location.is_some_and(|l| l.span() == knob.span))
        })
        .filter_map(|d| d.measurements.get("content"))
        .map(|v| ceiling(v.0))
        .max();
    if let Some(needed) = needed
        && let Some(found) = test(needed)?
    {
        return Some(found);
    }
    if let Some(natural) = natural
        && natural != old
        && let Some(found) = test(natural)?
    {
        return Some(nearest(old, (natural, found), test).1);
    }
    // Otherwise step outwards until something works, then come back.
    let step = measured(&[
        "overflow_x",
        "overflow_y",
        "missing_x",
        "missing_y",
        "shortfall",
    ])
    .unwrap_or(16)
    .max(16);
    let mut bad = old;
    for factor in [1, 2, 4, 16] {
        let value = old.saturating_add(step.saturating_mul(factor)).min(FAR);
        if let Some(found) = test(value)? {
            return Some(nearest(bad, (value, found), test).1);
        }
        bad = value;
    }
    None
}

fn pair(x: i64, y: i64) -> String {
    let of = |v: i64| number(i32::try_from(v).unwrap_or(i32::MAX));
    format!("[{}, {}]", of(x), of(y))
}

/// Fixes that shorten a nudge: across alone, down alone, or both in proportion. Each is the
/// largest that works, so it stays as near what was asked as it can.
fn nudged(trial: &mut Trial<'_>, knob: &Knob, at: Point, target: &[Key]) -> Vec<Found> {
    let (x, y) = (i64::from(at.x), i64::from(at.y));
    let mut test = |x: i64, y: i64| -> Option<Option<Found>> {
        let edit = trial.set(&knob.path, knob.span, pair(x, y));
        let (outcome, _) = trial.run(std::slice::from_ref(&edit))?;
        Some(outcome.solves(target).then(|| (vec![edit], outcome)))
    };
    let mut found: Vec<(u64, Found)> = Vec::new();
    // Whole units along one axis or along the line from nothing to what was asked.
    let longest = whole(x.saturating_abs().max(y.saturating_abs()));
    for (length, way) in [
        (whole(x.saturating_abs()), 0),
        (whole(y.saturating_abs()), 1),
        (longest, 2),
    ] {
        if length == 0 || (way == 2 && (x == 0 || y == 0)) {
            continue;
        }
        let along = |k: i64| {
            let part = |v: i64| match way {
                2 => {
                    let share = v.saturating_mul(k).checked_div(longest);
                    whole(share.unwrap_or_default()).saturating_mul(1024)
                }
                _ => k.saturating_mul(v.signum()).saturating_mul(1024),
            };
            match way {
                0 => (part(x), y),
                1 => (x, part(y)),
                _ => (part(x), part(y)),
            }
        };
        let zero = along(0);
        // A nudge of nothing is a removal, offered as one.
        let Some(Some(start)) = test(zero.0, zero.1) else {
            continue;
        };
        let (k, fix) = nearest(length.saturating_add(1), (0, start), |k| {
            let (x, y) = along(k);
            test(x, y)
        });
        let (nx, ny) = along(k);
        if (nx, ny) != (0, 0) {
            found.push((x.abs_diff(nx).saturating_add(y.abs_diff(ny)), fix));
        }
    }
    found.sort_by_key(|(change, _)| *change);
    found.into_iter().map(|(_, fix)| fix).collect()
}

fn lane_text(lane: Lane) -> String {
    let name = match lane {
        Lane::Above => "above".to_owned(),
        Lane::Below => "below".to_owned(),
        Lane::Left => "left".to_owned(),
        Lane::Right => "right".to_owned(),
        Lane::Row(n) => format!("row:{n}"),
        Lane::Column(n) => format!("column:{n}"),
    };
    format!("\"{name}\"")
}

/// The lanes an edge could name: the four ways round, then each gap of the figure's grid.
fn lanes(figure: &Figure) -> Vec<String> {
    let areas = &figure.grid.areas.value;
    let outer = [Lane::Above, Lane::Below, Lane::Left, Lane::Right]
        .into_iter()
        .map(lane_text);
    let rows = (1..areas.rows()).map(|n| format!("\"row:{n}\""));
    let columns = (1..areas.columns()).map(|n| format!("\"column:{n}\""));
    outer.chain(rows.take(3)).chain(columns.take(3)).collect()
}

/// Every candidate that works, the smallest canvas first.
fn best_of(trial: &mut Trial<'_>, candidates: Vec<Edit>, target: &[Key]) -> Vec<Found> {
    let mut found = Vec::new();
    for edit in candidates {
        if let Some(outcome) = trial.solved(std::slice::from_ref(&edit), target) {
            found.push((vec![edit], outcome));
        }
    }
    found.sort_by_key(|(_, o)| {
        o.canvas
            .map(|c| i64::from(c.width.0).saturating_mul(i64::from(c.height.0)))
    });
    found
}

/// Waypoints moved by the distance a message gives, one coordinate of one point at a time.
fn moved_waypoints(
    trial: &Trial<'_>,
    knob: &Knob,
    via: &[Point],
    group: &[&Diagnostic],
) -> Vec<Edit> {
    let by: BTreeSet<i64> = group
        .iter()
        .flat_map(|d| d.measurements.iter())
        .filter(|(name, _)| ["off", "beyond", "shortfall"].contains(name))
        .map(|(_, v)| ceiling(v.0).saturating_mul(1024))
        .collect();
    let mut out = Vec::new();
    for moved in 0..via.len() {
        for &distance in &by {
            let back = distance.saturating_neg();
            for (dx, dy) in [(distance, 0), (back, 0), (0, distance), (0, back)] {
                let points: Vec<String> = via
                    .iter()
                    .enumerate()
                    .map(|(n, p)| {
                        let (dx, dy) = if n == moved { (dx, dy) } else { (0, 0) };
                        pair(
                            i64::from(p.x).saturating_add(dx),
                            i64::from(p.y).saturating_add(dy),
                        )
                    })
                    .collect();
                let value = format!("[{}]", points.join(", "));
                out.push(trial.set(&knob.path, knob.span, value));
            }
        }
    }
    out
}

/// The fixes that correct the value of one override, smallest change first.
fn corrected(
    trial: &mut Trial<'_>,
    figure: &Figure,
    knob: &Knob,
    target: &[Key],
    group: &[&Diagnostic],
    natural: Option<i64>,
) -> Vec<Found> {
    let set = |trial: &Trial<'_>, value: String| trial.set(&knob.path, knob.span, value);
    match &knob.kind {
        Kind::Size { .. } | Kind::Track(_) | Kind::Gap(_) | Kind::Padding => {
            resized(trial, knob, target, group, natural)
                .into_iter()
                .collect()
        }
        Kind::Nudge(at) => nudged(trial, knob, *at, target),
        Kind::Port(port) => {
            let side = |side: Side| match side {
                Side::N => "n",
                Side::E => "e",
                Side::S => "s",
                Side::W => "w",
            };
            if port.at != PortAt::Auto {
                let edit = set(trial, format!("\"{}\"", side(port.side)));
                let found = best_of(trial, vec![edit], target);
                if !found.is_empty() {
                    return found;
                }
            }
            let others = [Side::N, Side::E, Side::S, Side::W]
                .into_iter()
                .filter(|&s| s != port.side)
                .map(|s| set(trial, format!("\"{}\"", side(s))))
                .collect();
            best_of(trial, others, target)
        }
        Kind::Lane(now) => {
            let now = lane_text(*now);
            let others = lanes(figure)
                .into_iter()
                .filter(|l| *l != now)
                .map(|l| set(trial, l))
                .collect();
            best_of(trial, others, target)
        }
        Kind::Via(via) => {
            let moved = moved_waypoints(trial, knob, via, group);
            best_of(trial, moved, target)
        }
        Kind::LabelAt(now) => {
            let others = (1..=4)
                .filter(|n| n != now)
                .map(|n: usize| set(trial, n.to_string()))
                .collect();
            best_of(trial, others, target)
        }
        Kind::Place => Vec::new(),
    }
}

/// Edits that add what may clear an edge that no override explains.
fn additions(trial: &Trial<'_>, figure: &Figure, group: &[&Diagnostic]) -> Vec<Vec<Edit>> {
    let routed = [Code::G005, Code::G006, Code::G007, Code::G008, Code::G012];
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for diagnostic in group.iter().filter(|d| routed.contains(&d.code())) {
        let (_, edges) = about(figure, diagnostic);
        for n in edges {
            let Some(edge) = figure.edges.get(n).filter(|edge| !edge.by_row) else {
                continue;
            };
            let table = edge
                .table_path()
                .map_or_else(|| format!("edge[{n}]"), str::to_owned);
            if !seen.insert(table.clone()) {
                continue;
            }
            let last = edge_end(trial.source, edge);
            let add = |key: &str, value: String| trial.add(&format!("{table}.{key}"), last, value);
            let labelled = edge.label.is_some() && edge.label_at.is_none();
            if labelled && matches!(diagnostic.code(), Code::G005 | Code::G008) {
                out.extend(
                    (1..=3)
                        .filter_map(|leg: u8| add("label_at", leg.to_string()))
                        .map(|e| vec![e]),
                );
            }
            if edge.lane.is_none() && edge.via.is_none() {
                out.extend(
                    lanes(figure)
                        .into_iter()
                        .filter_map(|l| add("lane", l))
                        .map(|e| vec![e]),
                );
            }
        }
    }
    out
}

fn title(edits: &[Edit]) -> String {
    let parts: Vec<String> = edits
        .iter()
        .map(|edit| {
            let (path, old) = (&edit.path, edit.old.as_deref().unwrap_or_default());
            let new = edit.value.as_deref().unwrap_or_default();
            match edit.op {
                EditOp::Set if path.rsplit('.').next() == Some(old) => {
                    format!("Rename {path} to {new}")
                }
                EditOp::Set => format!("Set {path} from {old} to {new}"),
                EditOp::Add => format!("Add {path} = {new}"),
                EditOp::Remove => format!("Remove {path} = {old}"),
            }
        })
        .collect();
    parts.join(" and ")
}

fn offered(found: Vec<Found>) -> Vec<Fix> {
    let mut fixes: Vec<Fix> = Vec::new();
    for (edits, outcome) in found {
        if fixes.len() < MAX_OFFERED && fixes.iter().all(|f| f.edits() != edits) {
            let name = title(&edits);
            fixes.push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
    fixes
}

/// The figure drawn without the trunks of the edges a group is about, as separate lines, where
/// that leaves no error at all. It takes out what the author asked for, so it comes after a fix
/// that keeps it.
fn unbundled(trial: &mut Trial<'_>, figure: &Figure, group: &[&Diagnostic]) -> Option<Found> {
    let routed = [Code::G005, Code::G007, Code::G008, Code::G012];
    let trunks: BTreeSet<&Name> = group
        .iter()
        .filter(|d| routed.contains(&d.code()))
        .flat_map(|d| about(figure, d).1)
        .filter_map(|n| figure.edges.get(n)?.trunk.as_ref())
        .map(|trunk| &trunk.value)
        .collect();
    if trunks.is_empty() {
        return None;
    }
    let mut edits = Vec::new();
    let mut seen_trunks = BTreeSet::new();
    for trunk in figure.edges.iter().filter_map(|edge| edge.trunk.as_ref()) {
        if trunks.contains(&trunk.value) && seen_trunks.insert(trunk.span) {
            let removal = trial.remove(&trunk.path, trunk.span);
            edits.push(removal.or_else(|| trial.remove_after(&trunk.path, trunk.span))?);
        }
    }
    let (outcome, _) = trial.run(&edits)?;
    (outcome.errors == 0).then_some((edits, outcome))
}

/// Runs one candidate that breaks labels and says what it did where it cures: `None` when no
/// more may be run.
type Cured<'a> = dyn Fn(&mut Trial<'_>, &[Edit]) -> Option<Option<Outcome>> + 'a;

/// A fix that breaks labels into lines: the edits of the fewest breaks that `cured` accepts,
/// each label named once, the widest first.
fn wrapped(trial: &mut Trial<'_>, labels: &[&wrap::Label], cured: &Cured<'_>) -> Option<Found> {
    let mut last = None;
    wrap::search(labels, &mut |chosen| {
        let edits: Vec<Edit> = chosen
            .iter()
            .filter_map(|&(label, more)| {
                let new = label.broken.get(more.checked_sub(1)?)?;
                Some(trial.set(&label.path, label.span, new.clone()))
            })
            .collect();
        let outcome = cured(trial, &edits)?;
        let cures = outcome.is_some();
        if let Some(outcome) = outcome {
            last = Some((edits, outcome));
        }
        Some(cures)
    })?;
    last
}

/// [`Trial::solved`] for [`wrapped`]: `None` when the budget is spent.
fn tried(trial: &mut Trial<'_>, edits: &[Edit], target: &[Key]) -> Option<Option<Outcome>> {
    let (outcome, _) = trial.run(edits)?;
    Some(outcome.solves(target).then_some(outcome))
}

/// A label too long for its place, G004, is tried broken into lines.
fn rewrapped(
    trial: &mut Trial<'_>,
    group: &[&Diagnostic],
    target: &[Key],
    labels: &Broken<'_>,
) -> Option<Found> {
    let long: BTreeSet<&str> = group
        .iter()
        .filter(|d| d.code() == Code::G004)
        .flat_map(|d| d.subjects.iter().filter_map(|s| s.path.as_deref()))
        .collect();
    // Nothing to measure where nothing is too long, or where no candidate may be run.
    if long.is_empty() || trial.spent() {
        return None;
    }
    let labels = labels(&long);
    let labels: Vec<&wrap::Label> = labels.iter().collect();
    wrapped(trial, &labels, &|trial, edits| tried(trial, edits, target))
}

fn wrap_title(edits: &[Edit]) -> String {
    let parts: Vec<String> = edits
        .iter()
        .map(|edit| {
            let new = edit.value.as_deref().unwrap_or_default();
            format!("{} to {new}", edit.path)
        })
        .collect();
    format!("Set {}", parts.join(" and "))
}

/// Type too small for where the figure is shown, W014 or G011, is tried with the widest
/// labels broken into lines. It comes after a fix that is there already, and `run`'s findings
/// say whether this one is gone.
pub(crate) fn offer_wrapped(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    labels: &dyn Fn() -> Vec<wrap::Label>,
    found: &mut [Diagnostic],
) {
    let open = |d: &Diagnostic| too_small(d.code()) && d.fixes.len() < MAX_OFFERED && within(d);
    if !found.iter().any(open) {
        return;
    }
    let before = errors(found);
    let labels = labels();
    if labels.is_empty() {
        return;
    }
    let labels: Vec<&wrap::Label> = labels.iter().collect();
    // Where each run costs much, the narrowest candidate there is goes first: where that does
    // not cure, none does, and one run has said so.
    let large = budget(figure) < MAX_RUNS;
    for diagnostic in found.iter_mut().filter(|d| open(d)) {
        let target = key(diagnostic);
        let mut trial = Trial {
            source,
            pipeline,
            before: before.clone(),
            lines: LineIndex::new(source),
            runs: 0,
            limit: budget(figure),
            most: budget(figure),
            work: 0,
            stopped: false,
            uncovering: false,
        };
        let cured = |trial: &mut Trial<'_>, edits: &[Edit]| {
            let (outcome, ran) = trial.run(edits)?;
            let gone = outcome.clean && ran.found.iter().all(|d| key(d) != target);
            Some(gone.then_some(outcome))
        };
        if large {
            let narrowest: Vec<Edit> = labels
                .iter()
                .filter_map(|l| Some(trial.set(&l.path, l.span, l.broken.last()?.clone())))
                .collect();
            if !matches!(cured(&mut trial, &narrowest), Some(Some(_))) {
                continue;
            }
        }
        let fix = wrapped(&mut trial, &labels, &cured);
        if let Some((edits, outcome)) = fix {
            let name = wrap_title(&edits);
            diagnostic
                .fixes
                .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
}

/// Whether breaks could cure `diagnostic` at all. A label of one line with [`wrap::MORE`] breaks
/// is no narrower than a part in one more than that of what it was, and nothing else of a canvas
/// shrinks: a canvas that many times too wide stays too wide.
fn within(diagnostic: &Diagnostic) -> bool {
    let measured = |name| diagnostic.measurements.get(name).map(|u| i64::from(u.0));
    let widest = measured("widest_canvas").unwrap_or(i64::MAX);
    let parts = i64::try_from(wrap::MORE).map_or(i64::MAX, |more| more.saturating_add(1));
    measured("canvas_width").is_none_or(|canvas| canvas <= widest.saturating_mul(parts))
}

/// Whether `code` says that type is too small for where the figure is shown.
pub(crate) fn too_small(code: Code) -> bool {
    matches!(code, Code::W014 | Code::G011)
}

/// What a group's fixes go by besides its errors: each box as placed, and each label.
struct Sizes<'a> {
    boxes: &'a BTreeMap<Name, (i64, i64)>,
    labels: &'a Broken<'a>,
}

/// The fixes of one group of errors.
fn fixes_of(
    trial: &mut Trial<'_>,
    figure: &Figure,
    knobs: &[Knob],
    without: &[Option<Outcome>],
    group: &Group,
    found: &[Diagnostic],
    size: &Sizes<'_>,
) -> Vec<Fix> {
    let members: Vec<&Diagnostic> = group.members.iter().filter_map(|&i| found.get(i)).collect();
    let target: Vec<Key> = members.iter().map(|d| key(d)).collect();
    // Run first, so that the search below cannot spend the group's runs before it.
    let apart = unbundled(trial, figure, &members);
    let broken = rewrapped(trial, &members, &target, size.labels);
    let mut all = Vec::new();
    for &n in group.knobs.iter().take(3) {
        if all.len() >= MAX_OFFERED {
            break;
        }
        let Some(knob) = knobs.get(n) else { continue };
        let natural = match (&knob.owner, &knob.kind) {
            (Owner::Box(name), Kind::Size { x, .. }) => {
                size.boxes.get(name).map(|&(w, h)| if *x { w } else { h })
            }
            _ => None,
        };
        all.extend(corrected(trial, figure, knob, &target, &members, natural));
        if all.len() < MAX_OFFERED
            && let Some(edit) = removal(trial, knob)
            && let Some(Some(outcome)) = without.get(n)
            && outcome.solves(&target)
        {
            all.push((vec![edit], outcome.clone()));
        }
    }
    if all.is_empty() {
        for edits in additions(trial, figure, &members) {
            if all.len() >= MAX_OFFERED {
                break;
            }
            if let Some(outcome) = trial.solved(&edits, &target) {
                all.push((edits, outcome));
            }
        }
    }
    // Two ports that only go together.
    if all.is_empty() {
        let ports: Vec<Edit> = group
            .knobs
            .iter()
            .filter_map(|&n| knobs.get(n))
            .filter(|k| matches!(k.kind, Kind::Port(_)))
            .filter_map(|k| removal(trial, k))
            .collect();
        if ports.len() > 1
            && let Some(outcome) = trial.solved(&ports, &target)
        {
            all.push((ports, outcome));
        }
    }
    // Nothing mends it without more being met: what was there before is better mended first.
    if all.is_empty() && trial.stopped {
        trial.uncovering = true;
        for &n in group.knobs.iter().take(3) {
            let Some(knob) = knobs.get(n) else { continue };
            all.extend(corrected(trial, figure, knob, &target, &members, None));
            if all.len() >= MAX_OFFERED {
                break;
            }
        }
        trial.uncovering = false;
    }
    // Each of these has one of the two places a list holds, after the best fix that keeps the
    // trunk and the words' lines as they are.
    let second = match (broken, apart) {
        (Some(broken), _) => Some((wrap_title(&broken.0), broken)),
        (None, Some(apart)) => Some((title(&apart.0), apart)),
        (None, None) => None,
    };
    let Some((name, (edits, outcome))) = second else {
        return offered(all);
    };
    all.truncate(MAX_OFFERED.saturating_sub(1));
    let mut fixes = offered(all);
    fixes.push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
    fixes
}

/// Says which override an error follows from, where its message does not.
fn name_cause(figure: &Figure, source: &str, knob: &Knob, diagnostic: &mut Diagnostic) {
    let name = knob.path.rsplit('.').next().unwrap_or(&knob.path);
    let said = diagnostic.message.contains(&format!("{name} = "))
        || diagnostic.message.contains(&knob.path);
    if said {
        return;
    }
    let value = source
        .get(knob.span.start()..knob.span.end())
        .unwrap_or_default();
    diagnostic.message = format!(
        "{} It goes away without {} = {value}.",
        diagnostic.message, knob.path
    );
    let item = match &knob.owner {
        Owner::Grid(name) => name.clone().map(ItemRef::Box),
        Owner::Box(name) => Some(ItemRef::Box(name.clone())),
        Owner::Edge(n) => Some(ItemRef::Edge(*n)),
    };
    diagnostic
        .subjects
        .push(figure.subject(item.as_ref(), &knob.path, knob.span));
}

/// The most items of a plan that is run again to try a fix: each run of a large one takes
/// seconds, and there its message says what to change.
const MOST_TRIED_ITEMS: usize = 60;
/// The most candidates tried for one plan.
const MOST_PLAN_RUNS: usize = 8;

/// A plan with an arrow that finds no way, words that find no place, or an arrow of too many
/// corners is tried a quarter and a half wider, then with each two neighbouring lanes the other
/// way about, and the first that clears them all is offered.
pub fn offer_timeline(
    source: &str,
    pipeline: &Pipeline<'_>,
    timeline: &Timeline,
    found: &mut [Diagnostic],
) {
    let failed = found.iter().any(|d| d.severity() == Severity::Error);
    let crowded = |d: &Diagnostic| {
        if failed {
            matches!(d.code(), Code::G004 | Code::G018)
        } else {
            d.code() == Code::W021
        }
    };
    let target: Vec<Key> = found.iter().filter(|d| crowded(d)).map(key).collect();
    // A label broken into lines, where that cures, is offered before this is tried.
    let offered = found.iter().any(|d| crowded(d) && !d.fixes.is_empty());
    if target.is_empty() || offered || timeline.items.len() > MOST_TRIED_ITEMS {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MOST_PLAN_RUNS,
        most: MOST_PLAN_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    let name = &timeline.name.value;
    let mut candidates = Vec::new();
    let path = format!("chart.{name}.size");
    let units = |v: i32| v >> 10;
    // Without a stated size any height that holds the lanes will do.
    let (width, height) = timeline
        .size
        .as_ref()
        .map_or((830, 2000), |s| (units(s.value.0), units(s.value.1)));
    for quarters in [5, 6] {
        let larger = width.saturating_mul(quarters) >> 2;
        let value = format!("[{larger}, {height}]");
        let edit = match &timeline.size {
            Some(stated) => Some(trial.set(&path, stated.span, value.clone())),
            None => trial.add(&path, timeline.name.span.end(), value.clone()),
        };
        if let Some(edit) = edit {
            candidates.push((format!("Set {path} to {value}"), vec![edit]));
        }
    }
    for (i, pair) in timeline.lanes.windows(2).enumerate() {
        let [a, b] = pair else { continue };
        // A lane with a colour of its own is a table, which is not moved by its name.
        if a.color.is_some() || b.color.is_some() {
            continue;
        }
        let written = |span: Span| source.get(span.start()..span.end());
        let (Some(first), Some(second)) = (written(a.name.span), written(b.name.span)) else {
            continue;
        };
        let lane = |n: usize| format!("chart.{name}.lanes[{n}]");
        let next = i.saturating_add(1);
        let edits = vec![
            trial.set(&lane(i), a.name.span, second.to_owned()),
            trial.set(&lane(next), b.name.span, first.to_owned()),
        ];
        let what = format!("Swap the lanes {first} and {second}");
        candidates.push((what, edits));
    }
    for (what, edits) in candidates {
        let Some((outcome, ran)) = trial.run(&edits) else {
            return;
        };
        let cleared = if failed {
            outcome.solves(&target)
        } else {
            outcome.clean && !ran.found.iter().any(&crowded)
        };
        if !cleared {
            continue;
        }
        if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
            let fix = Fix::tried(what, edits, outcome.errors, outcome.canvas);
            diagnostic.fixes.push(fix);
        }
        return;
    }
}

/// [`wrap::labels`] of the figure, for the paths given.
pub(crate) type Broken<'a> = dyn Fn(&BTreeSet<&str>) -> Vec<wrap::Label> + 'a;

/// What the run of the figure as it stands has found, beside its diagnostics.
pub(crate) struct First<'a> {
    /// The width and height of each box as placed.
    pub boxes: &'a BTreeMap<Name, (i64, i64)>,
    /// The routing work it took.
    pub work: u64,
    /// It computed no scene.
    pub stopped: bool,
    /// The labels at these paths that can be broken, measured and broken only where a fix asks.
    pub labels: &'a Broken<'a>,
}

/// Marks what each error follows from and adds the fixes that work to `found`, the diagnostics
/// of `source`.
pub(crate) fn offer(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    first: &First<'_>,
    found: &mut [Diagnostic],
) {
    let First {
        boxes,
        work,
        stopped,
        labels,
    } = *first;
    suggestions(source, None, pipeline, stopped, found);
    if let Some(chart) = figure.chart() {
        widen(source, pipeline, &tympan_chart::widenings(chart), found);
        from_zero(source, pipeline, chart, found);
        lie_down(source, pipeline, chart, found);
        enlarge(source, pipeline, chart, found);
        return;
    }
    for chart in figure.embedded_charts() {
        widen(source, pipeline, &tympan_chart::widenings(chart), found);
        from_zero(source, pipeline, chart, found);
        lie_down(source, pipeline, chart, found);
        enlarge(source, pipeline, chart, found);
    }
    centred(figure, source, pipeline, work, found);
    // Only what the arrangement causes is worth another run.
    let open: Vec<usize> = found
        .iter()
        .enumerate()
        .filter(|(_, d)| basic(d.code()) != u8::MAX)
        .map(|(i, _)| i)
        .collect();
    if open.is_empty() {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: budget(figure),
        work,
        stopped,
        uncovering: false,
    };
    let size = Sizes { boxes, labels };
    let knobs = knobs(figure);
    let (mut groups, without) = grouped(&mut trial, figure, &knobs, found, &open);
    let root = |group: &Group| {
        let first = group.knobs.first().and_then(|&n| knobs.get(n));
        group
            .members
            .iter()
            .copied()
            .min_by_key(|&i| {
                let Some(d) = found.get(i) else {
                    return (u8::MAX, true, i);
                };
                let named = first.is_some_and(|k| bears(figure, k, d) == 3);
                (basic(d.code()), !named, i)
            })
            .unwrap_or_default()
    };
    let roots: Vec<usize> = groups.iter().map(root).collect();
    // In the order of the report, so that the budget goes to what is read first.
    let mut ordered: Vec<(usize, Group)> = roots.into_iter().zip(groups.drain(..)).collect();
    ordered.sort_by_key(|(root, _)| *root);
    let mut done = Vec::new();
    let mut left = ordered.len();
    for (root, group) in &ordered {
        let free = trial.most.saturating_sub(trial.runs);
        let share = free.checked_div(left).unwrap_or(free);
        trial.limit = trial.runs.saturating_add(share.clamp(8, MAX_GROUP_RUNS));
        left = left.saturating_sub(1);
        done.push((
            *root,
            fixes_of(&mut trial, figure, &knobs, &without, group, found, &size),
        ));
    }
    for ((root, group), (_, fixes)) in ordered.iter().zip(done) {
        let explained = group.knobs.first().and_then(|&n| knobs.get(n)).filter(|_| {
            let first = group.knobs.first().and_then(|&n| without.get(n));
            first.and_then(Option::as_ref).is_some_and(|o| o.clean)
        });
        for &i in &group.members {
            let Some(diagnostic) = found.get_mut(i) else {
                continue;
            };
            if i == *root {
                diagnostic.fixes.clone_from(&fixes);
                if let Some(knob) = explained {
                    for &n in &group.knobs {
                        if let Some(other) = knobs.get(n)
                            && (other.span == knob.span || matches!(other.kind, Kind::Nudge(_)))
                        {
                            name_cause(figure, source, other, diagnostic);
                        }
                    }
                }
            } else {
                diagnostic.cause = Some(*root);
            }
        }
    }
    // Last: no override accounts for a label, so what the groups found for it is nothing.
    broken(figure, source, pipeline, found);
    both_sizes(figure, source, pipeline, found);
}

/// The word a message offers: what is between the backticks after `lead`.
fn suggested<'a>(message: &'a str, lead: &str) -> Option<&'a str> {
    message.split_once(lead)?.1.split('`').next()
}

/// Fixes for a source that does not parse, or a kit that has no theme of the name: a misspelt key
/// or name, put as the message suggests, and a lane or a port that cannot be read.
pub fn offer_for_source(
    source: &str,
    file: &str,
    pipeline: &Pipeline<'_>,
    found: &mut [Diagnostic],
) {
    suggestions(source, Some(file), pipeline, true, found);
}

/// The rewrites that the source proposes, each tried: one is offered
/// when its finding is gone and it brought no other.
pub fn offer_repairs(
    source: &str,
    pipeline: &Pipeline<'_>,
    repairs: &[tympan_source::Repair],
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: true,
        uncovering: false,
    };
    for repair in repairs {
        let Some(diagnostic) = found.iter_mut().find(|d| {
            d.code() == repair.code
                && d.subjects.first().is_some_and(|s| {
                    subject_key(repair.code, s) == Some(repair.id.as_str())
                        && s.path.as_deref() == Some(repair.path.as_str())
                })
        }) else {
            continue;
        };
        let edits: Vec<Edit> = repair
            .edits
            .iter()
            .enumerate()
            .map(|(n, (span, text))| {
                let path = repair.keys.get(n).unwrap_or(&repair.path);
                let op = if span.start() == span.end() {
                    EditOp::Add
                } else if text.is_empty() {
                    EditOp::Remove
                } else {
                    EditOp::Set
                };
                let value = (op != EditOp::Remove).then(|| text.clone());
                trial.edit(path, op, *span, value, text.clone())
            })
            .collect();
        let target = [key(diagnostic)];
        let Some((outcome, _)) = trial.run(&edits) else {
            break;
        };
        if outcome.solves(&target) {
            let title = repair.title.clone();
            diagnostic.fixes = vec![Fix::tried(title, edits, outcome.errors, outcome.canvas)];
        }
    }
}

/// For a colour value written where a name goes (S005): the value put in `[colors]`, under the
/// name that already has it or a new one, and the name written instead, tried.
pub fn offer_named(source: &str, pipeline: &Pipeline<'_>, found: &mut [Diagnostic]) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_CAUSE_RUNS,
        most: MAX_CAUSE_RUNS,
        work: 0,
        stopped: true,
        uncovering: false,
    };
    for i in 0..found.len() {
        let Some(diagnostic) = found.get(i) else {
            continue;
        };
        let Some(edits) = named_edits(&trial, diagnostic) else {
            continue;
        };
        let target = [key(diagnostic)];
        let Some((outcome, ran)) = trial.run(&edits) else {
            break;
        };
        let new_fault = edits
            .iter()
            .any(|e| caused(&ran.found, &trial.before, &e.path));
        if (outcome.solves(&target) || outcome.gone(&target) && !new_fault)
            && let Some(diagnostic) = found.get_mut(i)
        {
            diagnostic.fixes = offered(vec![(edits, outcome)]);
        }
    }
}

fn named_edits(trial: &Trial<'_>, diagnostic: &Diagnostic) -> Option<Vec<Edit>> {
    let subject = diagnostic.subjects.first()?;
    let path = subject.path.as_deref()?;
    if diagnostic.code() != Code::S005 || path.rsplit('.').next() != Some("color") {
        return None;
    }
    let span = subject.location?.span();
    let written = trial.source.get(span.start()..span.end())?;
    let value = written.trim_matches(['"', '\'']);
    let value = match value.strip_prefix('#') {
        Some(hex) if hex.len() == 3 => {
            let long: String = hex.chars().flat_map(|c| [c, c]).collect();
            format!("#{}", long.to_ascii_uppercase())
        }
        Some(_) => value.to_owned(),
        None if value.starts_with("oklch(") => value.to_owned(),
        None => return None,
    };
    let tympan_source::Written { entries, after } = tympan_source::stated_colors(trial.source)?;
    let known = entries
        .iter()
        .find(|(_, had)| had.eq_ignore_ascii_case(&value))
        .map(|(name, _)| name.clone());
    let new = known.is_none();
    let name = known.or_else(|| {
        let taken = |name: &str| entries.iter().any(|(had, _)| had == name);
        std::iter::once("custom".to_owned())
            .chain((2..=entries.len().saturating_add(2)).map(|n| format!("custom-{n}")))
            .find(|name| !taken(name))
    })?;
    let mut edits = vec![trial.set(path, span, format!("\"{name}\""))];
    if new {
        let entry = format!("colors.{name}");
        let quoted = format!("\"{value}\"");
        edits.push(match after {
            Some(after) => trial.add(&entry, after, quoted)?,
            None => {
                let end = trial.source.len();
                let gap = if trial.source.ends_with('\n') {
                    "\n"
                } else {
                    "\n\n"
                };
                let text = format!("{gap}[colors]\n{name} = {quoted}\n");
                trial.edit(&entry, EditOp::Add, Span::new(end, end), Some(quoted), text)
            }
        });
    }
    Some(edits)
}

/// The repairs of a figure's math, each tried, and the switch for a figure that lacks it.
pub(crate) fn offer_math(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    repairs: &[Repair],
    stopped: bool,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_CAUSE_RUNS,
        most: MAX_CAUSE_RUNS,
        work: 0,
        stopped,
        uncovering: false,
    };
    // Where `math = true` would go: after the last value the figure's table is known to hold.
    let last = [&figure.title, &figure.alt, &figure.kit, &figure.theme]
        .into_iter()
        .flatten()
        .map(|text| text.span.end())
        .chain(
            figure
                .chart()
                .is_none()
                .then(|| figure.grid.areas.span.end()),
        )
        .max();
    for diagnostic in found.iter_mut() {
        if !diagnostic.fixes.is_empty() {
            continue;
        }
        let code = diagnostic.code();
        let path = diagnostic.subjects.first().and_then(|s| s.path.as_deref());
        let span = diagnostic
            .subjects
            .first()
            .and_then(|s| s.location)
            .map(|l| l.span());
        let edits: Vec<Edit> = if code == Code::W013 {
            last.and_then(|last| trial.add("figure.math", last, "true".to_owned()))
                .into_iter()
                .collect()
        } else {
            repairs
                .iter()
                .filter(|r| {
                    r.code == code
                        && Some(r.path.as_str()) == path
                        && span.is_none_or(|s| s == r.span)
                })
                .map(|r| trial.set(&r.path, r.span, r.value.clone()))
                .collect()
        };
        let target = key(diagnostic);
        let mut worked = Vec::new();
        for edit in edits {
            let Some((outcome, ran)) = trial.run(std::slice::from_ref(&edit)) else {
                break;
            };
            // A warning is not counted among the errors, so what is left is read itself.
            let gone = ran.found.iter().all(|d| key(d) != target);
            let hidden = trial.stopped && !caused(&ran.found, &trial.before, &edit.path);
            if gone && (outcome.clean || hidden) {
                worked.push((vec![edit], outcome));
            }
        }
        if !worked.is_empty() {
            diagnostic.fixes = offered(worked);
        }
    }
}

/// Whether an edit at `path` itself made one of the errors that were not there `before`: one at
/// the very value it wrote, or a fault of the source in the table it wrote to. Anything else was
/// hidden behind what stopped the first run.
fn caused(found: &[Diagnostic], before: &BTreeMap<Key, usize>, path: &str) -> bool {
    let table = path.rsplit_once('.').map_or(path, |(table, _)| table);
    found
        .iter()
        .filter(|d| d.severity() == Severity::Error && !before.contains_key(&key(d)))
        .any(|d| {
            let at = d.subjects.first().and_then(|s| s.path.as_deref());
            at.is_some_and(|at| {
                at == path
                    || d.code().class() == Class::Source
                        && at
                            .strip_prefix(table)
                            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            })
        })
}

/// The fixes that a diagnostic's own words suggest, each tried. `stopped` says that the run
/// computed no scene.
/// Tries what a message suggests at the value or key it points to. With `file`, only for the
/// diagnostics about that file, which `source` is.
fn suggestions(
    source: &str,
    file: Option<&str>,
    pipeline: &Pipeline<'_>,
    stopped: bool,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_CAUSE_RUNS,
        most: MAX_CAUSE_RUNS,
        work: 0,
        stopped,
        uncovering: false,
    };
    for i in 0..found.len() {
        let Some(diagnostic) = found.get(i) else {
            continue;
        };
        if diagnostic.cause.is_some() || diagnostic.severity() != Severity::Error {
            continue;
        }
        // A command of math is part of a text, not the whole value: `offer_math` writes it.
        if diagnostic.code().class() == Class::Text {
            continue;
        }
        if file.is_some_and(|f| diagnostic.subjects.first().is_none_or(|s| s.file != f)) {
            continue;
        }
        let message = &diagnostic.message;
        let word = suggested(message, "did you mean `")
            .or_else(|| suggested(message, "; write `"))
            .or_else(|| {
                let its = message.split_once("; its ")?.1;
                suggested(its, " is `")
            });
        let span = diagnostic
            .subjects
            .first()
            .and_then(|s| s.location)
            .map(|l| l.span());
        let path = diagnostic.subjects.first().and_then(|s| s.path.clone());
        let (Some(span), Some(path)) = (span, path) else {
            continue;
        };
        // A key that is left out is added under the header of its table.
        let added = suggested(message, "; add `sha256 = \"")
            .filter(|_| diagnostic.code() == Code::K005)
            .map(|digest| digest.trim_end_matches('"'))
            .and_then(|digest| trial.add(&path, span.end(), format!("\"{digest}\"")));
        let quoted = source
            .get(span.start()..span.end())
            .is_some_and(|old| old.starts_with(['"', '\'']));
        // A lane or a port that cannot be read is one of four.
        let choices: &[&str] = match (diagnostic.code(), path.rsplit('.').next()) {
            (Code::S014, Some("lane")) => &["above", "below", "left", "right"],
            (Code::S014, Some("from_port" | "to_port")) => &["n", "e", "s", "w"],
            _ => &[],
        };
        let target = [key(diagnostic)];
        let mut edits: Vec<Edit> = word
            .into_iter()
            .chain(choices.iter().copied())
            .map(|word| {
                let value = if quoted {
                    format!("\"{word}\"")
                } else {
                    word.to_owned()
                };
                trial.set(&path, span, value)
            })
            .collect();
        // A style that was a box before `text` was a shape stays one.
        if diagnostic.code() == Code::K010 {
            edits.extend(trial.add(&path, span.end(), "\"rectangle\"".to_owned()));
        }
        if !choices.is_empty() {
            edits.extend(trial.remove(&path, span));
        }
        edits.extend(added);
        let mut worked = Vec::new();
        for (n, edit) in edits.into_iter().enumerate() {
            if worked.len() >= MAX_OFFERED {
                break;
            }
            let Some((outcome, ran)) = trial.run(std::slice::from_ref(&edit)) else {
                break;
            };
            // A suggested name is what the author meant to write, whatever a run that goes
            // further then finds.
            let meant = n == 0 && word.is_some();
            let hidden = meant && trial.stopped && outcome.gone(&target);
            if outcome.solves(&target) || (hidden && !caused(&ran.found, &trial.before, &path)) {
                worked.push((vec![edit], outcome));
            }
        }
        let Some((_, outcome)) = worked.first().cloned() else {
            continue;
        };
        // What the same edit removes follows from this.
        for (j, other) in found.iter_mut().enumerate() {
            if j != i && other.cause.is_none() && !outcome.after.contains_key(&key(other)) {
                other.cause = Some(i);
            }
        }
        if let Some(diagnostic) = found.get_mut(i) {
            diagnostic.fixes = offered(worked);
        }
    }
}

/// A subject of the figure's own theme, for a theme the kit does not have.
#[must_use]
pub fn theme_subject(figure: &Figure) -> Option<Subject> {
    let theme = figure.theme.as_ref()?;
    Some(figure.subject(None, &theme.path, theme.span))
}
