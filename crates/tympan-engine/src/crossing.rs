//! The fix of a W001: a change to the source that was tried and leaves fewer edges crossing, with
//! nothing else worse ([diagnostics RFC, "Diagnostic codes"]). What layout can choose by itself
//! is layout's to choose; this is for the crossings that remain.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use std::collections::BTreeSet;

use tympan_model::diag::{Diagnostic, Edit, EditOp, Fix, Size};
use tympan_model::figure::{Area, EdgeDecl, Figure, Grid};
use tympan_model::id::Name;
use tympan_model::placed::Placed;
use tympan_model::span::LineIndex;

use crate::changes::crossed;
use crate::detour::lengths;
use crate::fixes::{assign, edge_end, unassign};
use crate::pipeline::{canvas_of, routes};
use crate::taste::{SHOWN, Tries};

/// The most candidates tried for one crossing, so that the first does not take every run.
const PER_PAIR: usize = 12;

/// A change and what it is called.
type Candidate = (String, Vec<Edit>);

/// What must not grow.
struct Measure {
    crossings: BTreeSet<(usize, usize)>,
    bends: usize,
    length: i64,
    canvas: Size,
}

fn measure(placed: &Placed) -> Measure {
    let all = routes(placed);
    Measure {
        crossings: crossed(placed),
        bends: all
            .iter()
            .map(|(_, p)| p.len().saturating_sub(2))
            .fold(0, usize::saturating_add),
        length: lengths(&all),
        canvas: canvas_of(placed),
    }
}

impl Measure {
    /// Whether `after` parts `pair`, crosses less in all and is nowhere worse.
    fn improved_by(&self, after: &Measure, pair: (usize, usize)) -> bool {
        !after.crossings.contains(&pair)
            && after.crossings.len() < self.crossings.len()
            && after.bends <= self.bends
            && after.length <= self.length
            && after.canvas.width.0 <= self.canvas.width.0
            && after.canvas.height.0 <= self.canvas.height.0
    }
}

/// Whether `name` is `end` or a container that holds it.
fn holds(figure: &Figure, name: &Name, end: &Name) -> bool {
    let mut at = Some(end);
    while let Some(inner) = at {
        if inner == name {
            return true;
        }
        at = figure.parent_of(inner);
    }
    false
}

/// The words of an `areas` literal that are `name`, as byte ranges within it. An escape such as
/// `\n` separates words as a space does.
fn words<'a>(literal: &'a str, name: &'a str) -> impl Iterator<Item = (usize, usize)> + 'a {
    let in_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut chars = literal.char_indices().peekable();
    let mut found = Vec::new();
    while let Some((start, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if in_name(c) {
            let mut end = start.saturating_add(c.len_utf8());
            while let Some(&(at, next)) = chars.peek() {
                if !in_name(next) {
                    break;
                }
                end = at.saturating_add(next.len_utf8());
                chars.next();
            }
            if literal.get(start..end) == Some(name) {
                found.push((start, end));
            }
        }
    }
    found.into_iter()
}

/// The edits that exchange two names wherever one `areas` has them.
fn exchange(source: &str, lines: &LineIndex, grid: &Grid, a: &Name, b: &Name) -> Vec<Edit> {
    let span = grid.areas.span;
    let literal = source.get(span.start()..span.end()).unwrap_or_default();
    let mut edits = Vec::new();
    for (old, new) in [(a, b), (b, a)] {
        for (start, end) in words(literal, old.as_str()) {
            let at = tympan_model::span::Span::new(
                span.start().saturating_add(start),
                span.start().saturating_add(end),
            );
            edits.push(Edit {
                path: grid.areas.path.clone(),
                op: EditOp::Set,
                old: Some(old.as_str().to_owned()),
                value: Some(new.as_str().to_owned()),
                line: lines.position(at.start()).line,
                span: at,
                text: new.as_str().to_owned(),
                file: None,
            });
        }
    }
    edits
}

/// Exchanges of two boxes of one size that share a row or a column, one of them an end of the
/// crossing edges or a container of one. Those that move two ends come first.
fn swaps(figure: &Figure, source: &str, ends: &[&Name]) -> Vec<Candidate> {
    let lines = LineIndex::new(source);
    let grids = std::iter::once(&figure.grid).chain(
        figure
            .boxes
            .iter()
            .filter_map(|b| Some(&b.inside.container.as_ref()?.grid)),
    );
    let mut found = Vec::new();
    for grid in grids {
        let areas: Vec<&Area> = grid.areas.value.areas().iter().collect();
        for (i, a) in areas.iter().enumerate() {
            for b in areas.iter().skip(i.saturating_add(1)) {
                let alike = (a.columns, a.rows) == (b.columns, b.rows);
                if !alike || (a.row != b.row && a.column != b.column) {
                    continue;
                }
                let moved = [&a.name, &b.name]
                    .into_iter()
                    .filter(|name| ends.iter().any(|end| holds(figure, name, end)))
                    .count();
                if moved == 0 {
                    continue;
                }
                let what = format!(
                    "Swap '{}' and '{}' in `areas`",
                    a.name.as_str(),
                    b.name.as_str()
                );
                let edits = exchange(source, &lines, grid, &a.name, &b.name);
                found.push((moved, (what, edits)));
            }
        }
    }
    found.sort_by_key(|&(moved, _)| std::cmp::Reverse(moved));
    found.into_iter().map(|(_, candidate)| candidate).collect()
}

/// For an edge with a `lane`, its removal; else each lane.
fn lanes(source: &str, n: usize, edge: &EdgeDecl) -> Vec<Candidate> {
    // A row that states an edge has no key for it.
    if edge.by_row {
        return Vec::new();
    }
    let table = edge
        .table_path()
        .map_or_else(|| format!("edge[{n}]"), str::to_owned);
    let path = format!("{table}.lane");
    if let Some(lane) = &edge.routing.lane {
        let edit = unassign(source, &path, lane.span);
        return edit
            .map(|e| (format!("Remove {table}.lane"), vec![e]))
            .into_iter()
            .collect();
    }
    let after = edge_end(source, edge);
    ["above", "below", "left", "right"]
        .into_iter()
        .filter_map(|side| {
            let value = format!("\"{side}\"");
            let edit = assign(source, &path, None, after, value)?;
            Some((format!("Set {table}.lane = \"{side}\""), vec![edit]))
        })
        .collect()
}

/// Each side for each end that has no port.
fn ports(source: &str, n: usize, edge: &EdgeDecl) -> Vec<Candidate> {
    if edge.by_row {
        return Vec::new();
    }
    let table = edge
        .table_path()
        .map_or_else(|| format!("edge[{n}]"), str::to_owned);
    let after = edge_end(source, edge);
    let mut found = Vec::new();
    let ends = [
        (
            "from_port",
            edge.from_end.port.is_some(),
            edge.from_end.row.is_some(),
        ),
        (
            "to_port",
            edge.to_end.port.is_some(),
            edge.to_end.row.is_some(),
        ),
    ];
    for (key, stated, at_row) in ends {
        if stated {
            continue;
        }
        let sides: &[&str] = if at_row {
            &["e", "w"]
        } else {
            &["n", "s", "e", "w"]
        };
        for side in sides {
            let path = format!("{table}.{key}");
            let value = format!("\"{side}\"");
            if let Some(edit) = assign(source, &path, None, after, value) {
                found.push((format!("Set {table}.{key} = \"{side}\""), vec![edit]));
            }
        }
    }
    found
}

/// Gives each W001 of `found` the first change that parts its two edges and leaves nothing worse.
/// `found` is in the order of [`crossed`].
pub(crate) fn offer(
    figure: &Figure,
    placed: &Placed,
    tries: &mut Tries<'_>,
    found: &mut [Diagnostic],
) {
    let before = measure(placed);
    // What was already accepted may part a second pair too, at no further run.
    let mut accepted: Vec<(Candidate, Measure)> = Vec::new();
    let mut open = 0_usize;
    for (&pair, diagnostic) in before.crossings.iter().zip(found) {
        if figure.accepting(diagnostic).is_some() {
            continue;
        }
        open = open.saturating_add(1);
        if open > SHOWN {
            break;
        }
        let known = accepted
            .iter()
            .find(|(_, after)| before.improved_by(after, pair));
        if let Some(((what, edits), after)) = known {
            let fix = Fix::tried(what.clone(), edits.clone(), 0, Some(after.canvas));
            diagnostic.fixes.push(fix);
            continue;
        }
        let edges = [pair.0, pair.1].map(|n| Some((n, figure.edges.get(n)?)));
        let [Some(a), Some(b)] = edges else {
            continue;
        };
        let ends = [
            &a.1.from.value,
            &a.1.to.value,
            &b.1.from.value,
            &b.1.to.value,
        ];
        let mut candidates = swaps(figure, tries.source, &ends);
        for (n, edge) in [a, b] {
            candidates.extend(lanes(tries.source, n, edge));
        }
        for (n, edge) in [a, b] {
            candidates.extend(ports(tries.source, n, edge));
        }
        let better = candidates
            .into_iter()
            .take(PER_PAIR)
            .find_map(|(what, edits)| {
                let after = measure(&tries.run(&edits)?);
                before
                    .improved_by(&after, pair)
                    .then_some(((what, edits), after))
            });
        if let Some(((what, edits), after)) = better {
            let canvas = after.canvas;
            diagnostic
                .fixes
                .push(Fix::tried(what.clone(), edits.clone(), 0, Some(canvas)));
            accepted.push(((what, edits), after));
        }
    }
}
