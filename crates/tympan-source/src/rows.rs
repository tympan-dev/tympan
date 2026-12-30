//! `table` of a box: one row to a line, `name: type`, then `PK`, `unique` and `-> box.row`
//! ([tables RFC, "Tables"]). What an author brings from Mermaid, D2 or SQL is answered with the line to write.
//!
//! [tables RFC, "Tables"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#tables

mod line;

use self::line::{Read, Said, line};
use crate::inside::{Repair, Spellings, Text};
use crate::sink::{Sink, quote};
use std::collections::BTreeSet;
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};
use tympan_model::table::{MAX_LINES, Reference, Row, Table, TableLine};

/// Where the string is: its box and its path.
struct Place<'a> {
    id: &'a str,
    path: String,
}

/// One line of the string, without its indentation, and where it starts and ends in the meant
/// text; `whole` takes its end too, as deleting it does.
#[derive(Clone, Copy)]
struct At<'a> {
    line: &'a str,
    from: usize,
    whole: (usize, usize),
}

/// Reads the string written at `whole`. Every fault goes to `sink`, one for each kind of
/// spelling, and what might answer it to `repairs`.
pub(crate) fn read(
    sink: &mut Sink,
    repairs: &mut Vec<Repair>,
    source: &str,
    whole: Span,
    id: &str,
) -> Table {
    let text = Text::of(source, whole);
    let place = Place {
        id,
        path: format!("box.{id}.table"),
    };
    let mut spellings = Spellings::default();
    let mut table = Table { lines: Vec::new() };
    let mut names = BTreeSet::new();
    let mut count = 0_usize;
    let mut refused = false;
    for at in lines(&text) {
        if at.line.is_empty() || at.line.starts_with('#') {
            continue;
        }
        count = count.saturating_add(1);
        let to = at.from.saturating_add(at.line.len());
        let span = text.span(at.from, to);
        if count > MAX_LINES {
            sink.error(Code::S016, Some(id), Some(&place.path), span, || {
                format!(
                    "The table of {} has more than {MAX_LINES} lines, the most a box takes: leave \
                     rows out and say so in a line such as `... 12 more columns`.",
                    quote(id)
                )
            });
            break;
        }
        match line(at.line) {
            Ok(read) => {
                let located = |part: &str| {
                    let offset = at.line.find(part).unwrap_or(0);
                    let start = at.from.saturating_add(offset);
                    let end = start.saturating_add(part.len());
                    Located::new(part.to_owned(), text.span(start, end), place.path.clone())
                };
                let read = match read {
                    Read::Rest(said) => TableLine::Rest(located(said)),
                    Read::Row(row) => TableLine::Row(Row {
                        name: located(row.name),
                        kind: {
                            let (start, end) = type_in(at.line, &row);
                            let of = |n: usize| at.from.saturating_add(n);
                            let words = text.span(of(start), of(end));
                            Located::new(row.kind, words, place.path.clone())
                        },
                        primary: row.primary,
                        unique: row.unique,
                        refers: row.to.and_then(|to| reference(&text, &at, to, &place.path)),
                    }),
                };
                let name = read.name();
                if !names.insert(name.value.clone()) {
                    twice(
                        sink,
                        repairs,
                        &place,
                        name,
                        text.span(at.whole.0, at.whole.1),
                    );
                    refused = true;
                    continue;
                }
                table.lines.push(read);
            }
            Err(refusal) => {
                refused = true;
                let edits = refusal
                    .rewrite
                    .map(|line| (span, line))
                    .into_iter()
                    .collect();
                spellings.add(
                    refusal.kind,
                    span,
                    || (refusal.advice, refusal.title),
                    edits,
                );
            }
        }
    }
    spellings.report(sink, repairs, Code::S027, &place.path, &place.path);
    if table.lines.is_empty() && !refused {
        sink.error(Code::S027, Some(id), Some(&place.path), whole, || {
            format!(
                "The table of {} has no rows: write one to a line, as `name: text`.",
                quote(id)
            )
        });
    }
    table
}

/// The row a line refers to, each part where it stands in the file.
fn reference(text: &Text, at: &At<'_>, (to, row): (&str, &str), path: &str) -> Option<Reference> {
    let arrow = at.line.find("->")?.saturating_add(2);
    let tail = at.line.get(arrow..)?;
    let start = arrow.saturating_add(tail.find(to)?);
    let dot = start.saturating_add(to.len());
    let after = dot.saturating_add(1);
    let of = |n: usize| at.from.saturating_add(n);
    let end = after.saturating_add(row.len());
    Some(Reference {
        to: Located::new(
            Name::new(to)?,
            text.span(of(start), of(dot)),
            path.to_owned(),
        ),
        row: Located::new(
            row.to_owned(),
            text.span(of(after), of(end)),
            path.to_owned(),
        ),
    })
}

/// Where the words of the type stand in a line that is read.
fn type_in(line: &str, row: &Said<'_>) -> (usize, usize) {
    let after = row.name.len().saturating_add(1);
    let mut found: Option<(usize, usize)> = None;
    for word in row.kind.split(' ') {
        let from = found.map_or(after, |(_, end)| end);
        let rest = line.get(from..).unwrap_or_default();
        let start = from.saturating_add(rest.find(word).unwrap_or(0));
        let end = start.saturating_add(word.len());
        found = Some((found.map_or(start, |(first, _)| first), end));
    }
    found.unwrap_or((after, line.len()))
}

/// The lines of a text. A `\n` that a string between double quotes writes ends one too.
fn lines(text: &Text) -> Vec<At<'_>> {
    let meant = text.meant.as_str();
    let escaped: BTreeSet<Span> = text.escapes.iter().copied().collect();
    let mut found = Vec::new();
    let mut start = 0_usize;
    let mut end = |start: usize, stop: usize, next: usize| {
        let piece = meant.get(start..stop).unwrap_or_default();
        let indent = piece.len().saturating_sub(piece.trim_start().len());
        found.push(At {
            line: piece.trim(),
            from: start.saturating_add(indent),
            whole: (start, next),
        });
    };
    for (i, c) in meant.char_indices() {
        let taken = match c {
            '\n' => 1,
            '\\' if escaped.contains(&text.span(i, i.saturating_add(2))) => 2,
            _ => continue,
        };
        let next = i.saturating_add(taken);
        end(start, i, next);
        start = next;
    }
    end(start, meant.len(), meant.len());
    found
}

/// S011 for a row whose name an earlier one has, with its line taken out as the repair.
fn twice(
    sink: &mut Sink,
    repairs: &mut Vec<Repair>,
    place: &Place<'_>,
    name: &Located<String>,
    line: Span,
) {
    let id = format!("{}:{}", place.path, name.span.start());
    sink.error(Code::S011, Some(&id), Some(&place.path), name.span, || {
        format!(
            "The table of {} has the row {} twice; keep one.",
            quote(place.id),
            quote(&name.value)
        )
    });
    repairs.push(Repair {
        keys: Vec::new(),
        code: Code::S011,
        id,
        path: place.path.clone(),
        title: format!("Take out the second {}", name.value),
        edits: vec![(line, String::new())],
    });
}
