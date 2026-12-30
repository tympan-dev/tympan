//! The grammar of one row: its name, type, keys and target.

use crate::sink::quote;
use tympan_model::id::Name;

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

/// A line that is read.
pub(super) enum Read<'a> {
    Row(Said<'a>),
    Rest(&'a str),
}

pub(super) struct Said<'a> {
    pub(super) name: &'a str,
    /// The words of the type.
    pub(super) kind: String,
    pub(super) primary: bool,
    pub(super) unique: bool,
    /// The box and the row after `->`.
    pub(super) to: Option<(&'a str, &'a str)>,
}

impl Said<'_> {
    /// The row as it is written.
    pub(super) fn written(&self) -> String {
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
pub(super) struct Refusal {
    /// The spelling: one finding is made of all the lines of one.
    pub(super) kind: &'static str,
    pub(super) advice: String,
    pub(super) title: &'static str,
    /// The line that says the same, where one does.
    pub(super) rewrite: Option<String>,
}

/// What the words after a name come to, whatever they are written in.
#[derive(Default)]
pub(super) struct Words<'a> {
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
pub(super) fn names((to, row): (&str, &str)) -> bool {
    Name::new(to).is_some() && !row.is_empty() && !row.contains(['.', '"'])
}

pub(super) fn words(after: &str) -> Words<'_> {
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
pub(super) fn line(line: &str) -> Result<Read<'_>, Refusal> {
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
