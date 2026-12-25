//! `table` of a box: one row to a line, `name: type`, then `PK`, `unique` and `-> box.row`
//! ([tables RFC, "Tables"]). What an author brings from Mermaid, D2 or SQL is answered with the line to write.
//!
//! [tables RFC, "Tables"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#tables

use std::collections::BTreeSet;

use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};
use tympan_model::table::{MAX_LINES, Reference, Row, Table, TableLine};

use crate::inside::{Repair, Spellings, Text};
use crate::sink::{Sink, quote};

/// First words that are types and no names: `int id` is the order of Mermaid.
const TYPES: [&str; 26] = [
    "bigint",
    "blob",
    "bool",
    "boolean",
    "bytea",
    "char",
    "date",
    "datetime",
    "decimal",
    "double",
    "float",
    "int",
    "integer",
    "json",
    "jsonb",
    "money",
    "number",
    "numeric",
    "real",
    "serial",
    "smallint",
    "string",
    "text",
    "time",
    "timestamp",
    "uuid",
];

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

/// A line that is read.
enum Read<'a> {
    Row(Said<'a>),
    Rest(&'a str),
}

struct Said<'a> {
    name: &'a str,
    /// The words of the type.
    kind: String,
    primary: bool,
    unique: bool,
    /// The box and the row after `->`.
    to: Option<(&'a str, &'a str)>,
}

impl Said<'_> {
    /// The row as it is written.
    fn written(&self) -> String {
        let mut line = format!("{}: {}", self.name, self.kind);
        if self.primary {
            line.push_str(" PK");
        }
        if self.unique {
            line.push_str(" unique");
        }
        if let Some((to, row)) = self.to {
            line.push_str(" -> ");
            line.push_str(to);
            line.push('.');
            line.push_str(row);
        }
        line
    }
}

/// Why a line is not read.
struct Refusal {
    /// The spelling: one finding is made of all the lines of one.
    kind: &'static str,
    advice: String,
    title: &'static str,
    /// The line that says the same, where one does.
    rewrite: Option<String>,
}

/// What the words after a name come to, whatever they are written in.
#[derive(Default)]
struct Words<'a> {
    kind: Vec<&'a str>,
    primary: bool,
    unique: bool,
    /// `FK`, `REFERENCES` or the like: the row refers to another.
    refers: bool,
    /// An arrow.
    arrow: bool,
    /// The box and the row referred to.
    to: Option<(&'a str, &'a str)>,
    /// A key word of another language.
    foreign: bool,
    /// `NOT NULL`.
    not_null: bool,
    /// `{constraint: ...}`.
    constraint: bool,
    /// A `,` or `;` after a word that is not one of its own.
    stop: bool,
    /// A comment in quotation marks, which a row has no place for.
    comment: bool,
}

/// `PK`, `unique` and what other languages write for them, from the start of `rest`: how many
/// words it is.
fn key_word<'a>(out: &mut Words<'a>, rest: &[&'a str]) -> usize {
    let lower = |n: usize| {
        let word = rest.get(n).copied().unwrap_or_default();
        word.trim_matches([',', ';']).to_ascii_lowercase()
    };
    let first = rest.first().copied().unwrap_or_default();
    match (lower(0).as_str(), lower(1).as_str()) {
        ("pk", _) => {
            out.foreign |= first != "PK";
            out.primary = true;
            1
        }
        ("primary", "key") => {
            (out.foreign, out.primary) = (true, true);
            2
        }
        ("unique" | "uq" | "uk", _) => {
            out.foreign |= first != "unique";
            out.unique = true;
            1
        }
        ("not", "null") => {
            out.not_null = true;
            2
        }
        ("fk", _) => {
            out.refers = true;
            1
        }
        // SQL's `REFERENCES member(id)`, with or without a space.
        ("references", _) => {
            out.refers = true;
            let mut parts = rest.iter().skip(1).flat_map(|word| {
                let word = word.trim_end_matches([',', ';']);
                word.split(['(', ')']).filter(|part| !part.is_empty())
            });
            out.to = parts.next().zip(parts.next()).filter(|to| names(*to));
            rest.len()
        }
        _ => 0,
    }
}

/// Whether these can be a box and a row of it.
fn names((to, row): (&str, &str)) -> bool {
    Name::new(to).is_some() && !row.is_empty() && !row.contains(['.', '"'])
}

fn words(after: &str) -> Words<'_> {
    let whole = after.len();
    let mut out = Words::default();
    let (after, tail) = match after.split_once("->") {
        Some((before, tail)) => (before, Some(tail)),
        None => (after, None),
    };
    // What the arrow points at is its first word; keys after it are read, and written before it.
    let mut tail = tail.unwrap_or_default().split_whitespace();
    out.arrow = after.len() < whole;
    if let Some(target) = tail.next() {
        let bare = target.trim_end_matches([',', ';']);
        out.stop = bare.len() != target.len();
        out.to = bare.split_once('.').filter(|to| names(*to));
    }
    // D2's `{constraint: primary_key}`, or a list of them between brackets.
    let after = match after.split_once('{') {
        Some((before, inside)) if inside.trim_start().starts_with("constraint") => {
            out.constraint = true;
            out.primary = inside.contains("primary_key");
            out.unique = inside.contains("unique");
            out.refers |= inside.contains("foreign_key");
            before
        }
        _ => after,
    };
    let after = match after.split_once('"') {
        Some((before, _)) => {
            out.comment = true;
            before
        }
        None => after,
    };
    let after = after.trim_end();
    let bare = after.trim_end_matches([',', ';']);
    out.stop |= bare.len() != after.len();
    let all: Vec<&str> = bare.split_whitespace().chain(tail).collect();
    let mut n = 0_usize;
    while let Some(word) = all.get(n) {
        let taken = key_word(&mut out, all.get(n..).unwrap_or_default());
        if taken == 0 {
            out.kind.push(word);
        }
        n = n.saturating_add(taken.max(1));
    }
    out
}

/// Reads one line that is neither blank nor a comment.
fn line(line: &str) -> Result<Read<'_>, Refusal> {
    if let Some(said) = line.strip_prefix("...") {
        if said.trim_matches(['.', ' ', '\t']).is_empty() {
            return Err(Refusal {
                kind: "bare",
                advice: "A bare `...` does not say what is left out: write it, as in `... 12 more \
                         columns`."
                    .to_owned(),
                title: "",
                rewrite: None,
            });
        }
        return Ok(Read::Rest(line));
    }
    // A name between quotation marks, as SQL writes one.
    if let Some((name, after)) = line.strip_prefix('"').and_then(|l| l.split_once('"')) {
        let after = after.trim_start();
        return colon_line(line, name, after.strip_prefix(':').unwrap_or(after));
    }
    // The colon of a constraint or of a comment ends no name.
    let own = line.find(['{', '"']).unwrap_or(line.len());
    let colon = line.get(..own).and_then(|own| own.split_once(':'));
    match colon {
        Some((name, _)) => {
            let after = line.get(name.len().saturating_add(1)..).unwrap_or_default();
            colon_line(line, name.trim(), after)
        }
        None => bare_line(line),
    }
}

/// `name: type` and its keys.
fn colon_line<'a>(line: &'a str, name: &'a str, after: &'a str) -> Result<Read<'a>, Refusal> {
    let words = words(after);
    let row = Said {
        name,
        kind: words.kind.join(" "),
        primary: words.primary,
        unique: words.unique,
        to: words.to,
    };
    if name.is_empty() {
        return Err(unreadable(line));
    }
    // A dot would give two things one id: a report calls the type of `due` `due.type`.
    let parts = name.split(|c: char| c.is_whitespace() || matches!(c, '.' | '"'));
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    if parts.is_empty() {
        return Err(unreadable(line));
    }
    if line.starts_with('"') || parts.concat() != name {
        let joined = parts.join("_");
        let one = Said {
            name: &joined,
            ..row
        };
        let advice = |to: &str| {
            format!(
                "The name of a row is one word without a dot or quotation marks, because \
                 `box.row.type` names the type of a row: write `{to}`."
            )
        };
        let title = "Write each name as one word";
        return Err(answer("name", &one, &words, advice, title));
    }
    if words.kind.is_empty() {
        return Err(no_type(name, &row));
    }
    if words.to.is_none() && (words.refers || words.arrow) {
        return Err(no_target(&words, &row));
    }
    let (kind, advice, title): (_, fn(&str) -> String, _) = if words.constraint {
        let advice = |to: &str| format!("A key is a word after the type: write `{to}`.");
        ("constraint", advice, "Write PK and unique after the type")
    } else if words.refers {
        let advice = |to: &str| {
            format!("A row says what it refers to by `->`, and `FK` is drawn for it: write `{to}`.")
        };
        ("foreign", advice, "Write -> for the references")
    } else if words.foreign || words.not_null {
        let advice = |to: &str| {
            format!(
                "The keys of a row are `PK` and `unique`, and a type is required unless it ends \
                 in `?`: write `{to}`."
            )
        };
        ("key", advice, "Write PK and unique for the keys")
    } else if words.stop {
        let advice = |to: &str| format!("Nothing ends a line of a table: write `{to}`.");
        ("stop", advice, "Take out the ends of the lines")
    } else if words.comment || !ends_with_keys(after, &row) {
        let advice = |to: &str| {
            format!("After the type come only `PK`, `unique` and `-> box.row`: write `{to}`.")
        };
        ("order", advice, "Write PK, unique and -> after the type")
    } else {
        return Ok(Read::Row(row));
    };
    Err(answer(kind, &row, &words, advice, title))
}

/// Whether the words after the colon are the type and then the keys, each once.
fn ends_with_keys(after: &str, row: &Said<'_>) -> bool {
    let words = after.split_whitespace().collect::<Vec<_>>().join(" ");
    let written = row.written();
    written
        .strip_prefix(row.name)
        .and_then(|rest| rest.strip_prefix(": "))
        .is_some_and(|rest| rest == words)
}

/// A line without a colon: `id integer`, or Mermaid's `int id PK`.
fn bare_line(line: &str) -> Result<Read<'_>, Refusal> {
    let mut all = line.split_whitespace();
    let (Some(first), Some(second)) = (all.next(), all.next()) else {
        let word = line.trim_end_matches([',', ';']);
        if word.is_empty() || word.contains(['{', '}', '(', ')']) {
            return Err(unreadable(line));
        }
        let row = Said {
            name: word,
            kind: String::new(),
            primary: false,
            unique: false,
            to: None,
        };
        return Err(no_type(word, &row));
    };
    if first.contains(['{', '}']) || second.starts_with('{') {
        return Err(unreadable(line));
    }
    // Where the word before is a type and the word after is none, the type comes first.
    let known = |word: &str| {
        let word = word.split('(').next().unwrap_or_default();
        TYPES.contains(&word.to_ascii_lowercase().as_str())
    };
    let turned = known(first) && !known(second) && !is_key(second);
    let from = |n: usize| {
        let mut rest = line;
        for _ in 0..n {
            rest = rest.trim_start();
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            rest = rest.get(end..).unwrap_or_default();
        }
        rest
    };
    let (name, after) = if turned {
        (second.trim_end_matches([',', ';']), from(2))
    } else {
        (first, from(1))
    };
    let mut words = words(after);
    if turned {
        words.kind.insert(0, first);
    }
    let row = Said {
        name,
        kind: words.kind.join(" "),
        primary: words.primary,
        unique: words.unique,
        to: words.to,
    };
    if words.kind.is_empty() {
        return Err(no_type(name, &row));
    }
    if words.to.is_none() && (words.refers || words.arrow) {
        return Err(no_target(&words, &row));
    }
    let (kind, advice, title): (_, fn(&str) -> String, _) = if turned {
        let advice = |to: &str| format!("A row is its name, a colon and its type: write `{to}`.");
        ("turned", advice, "Write the name first, and a colon")
    } else {
        let advice = |to: &str| format!("A colon ends the name of a row: write `{to}`.");
        ("colon", advice, "Write a colon after each name")
    };
    if name.contains(['.', '"']) {
        // Read again as if it had its colon, which says what is wrong with the name.
        return Err(match colon_line(line, name, after) {
            Err(refusal) => refusal,
            Ok(_) => unreadable(line),
        });
    }
    Err(answer(kind, &row, &words, advice, title))
}

fn is_key(word: &str) -> bool {
    key_word(&mut Words::default(), &[word]) > 0
}

/// A refusal that gives the line to write. A comment would be lost, so its line gets no rewrite.
fn answer(
    kind: &'static str,
    row: &Said<'_>,
    words: &Words<'_>,
    advice: impl FnOnce(&str) -> String,
    title: &'static str,
) -> Refusal {
    let to = row.written();
    let lost = words.to.is_none() && (words.refers || words.arrow);
    let whole = !words.comment && !lost && !row.kind.is_empty();
    Refusal {
        kind,
        advice: advice(&to),
        title,
        rewrite: whole.then_some(to),
    }
}

fn no_type(name: &str, row: &Said<'_>) -> Refusal {
    let example = Said {
        name,
        kind: "text".to_owned(),
        ..*row
    };
    Refusal {
        kind: "no type",
        advice: format!(
            "{} has no type: write one after a colon, as in `{}`.",
            quote(name),
            example.written()
        ),
        title: "",
        rewrite: None,
    }
}

/// A row that says that it refers to another, and not to which.
fn no_target(words: &Words<'_>, row: &Said<'_>) -> Refusal {
    let line = row.written();
    let advice = if words.arrow {
        format!("`->` is followed by a box and one of its rows: write `{line} -> box.row`.")
    } else {
        format!(
            "`FK` is drawn for a row that says what it refers to: write `{line} -> box.row`, with \
             the box and its row."
        )
    };
    Refusal {
        kind: "reference",
        advice,
        title: "",
        rewrite: None,
    }
}

fn unreadable(line: &str) -> Refusal {
    Refusal {
        kind: "unreadable",
        advice: format!(
            "{} is not a row: write `name: type`, then `PK`, `unique` and `-> box.row` where they \
             hold.",
            quote(line)
        ),
        title: "",
        rewrite: None,
    }
}
