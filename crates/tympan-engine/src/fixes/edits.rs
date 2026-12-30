//! Edits to the text of a figure that several kinds of fix share.

use super::*;

/// The byte offset just past the closing `]` of an array literal, starting at `after`.
pub(super) fn array_close(source: &str, after: usize) -> Option<usize> {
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
        .chain(edge.labels.main.as_ref().map(|v| v.span))
        .chain(edge.labels.from.as_ref().map(|v| v.span))
        .chain(edge.labels.to.as_ref().map(|v| v.span))
        .chain(edge.look.color.as_ref().map(|v| v.span))
        .chain(edge.look.style.as_ref().map(|v| v.span))
        .chain(edge.id.as_ref().map(|v| v.span))
        .chain(edge.from_end.port.as_ref().map(|v| v.span))
        .chain(edge.to_end.port.as_ref().map(|v| v.span))
        .chain(edge.from_end.head.as_ref().map(|v| v.span))
        .chain(edge.to_end.head.as_ref().map(|v| v.span))
        .chain(edge.routing.lane.as_ref().map(|v| v.span))
        .chain(edge.routing.trunk.as_ref().map(|v| v.span))
        .chain(edge.routing.via.as_ref().map(|v| v.span))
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
pub(super) fn widen(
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
