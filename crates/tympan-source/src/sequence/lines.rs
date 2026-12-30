//! One line of `steps` to one step, and Mermaid's spellings answered with what to write.

use tympan_model::diag::Code;
use tympan_model::sequence::Group;
use tympan_model::span::Span;

mod meant;
mod message;

use self::meant::Meant;
use super::{Found, MAX_STEPS};
use crate::inside::{Spellings, Text};
use crate::sink::quote;

/// A line that is a step, before groups and bars are resolved.
pub(super) struct Line {
    pub(super) what: What,
    /// The line without its indentation.
    pub(super) span: Span,
    /// Exact source span of trailing words on the line, when non-empty.
    pub(super) words_span: Option<Span>,
    /// Where the line stands, as `3`, counted from 1 within `steps`.
    pub(super) number: usize,
}

pub(super) enum What {
    Message(Arrow),
    Open(Group, String),
    /// A group this version does not draw, refused already; its `end` is still its own.
    Unknown,
    Else(String),
    End,
    Note(usize, usize, String),
    Gap(String),
}

pub(super) struct Arrow {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) reply: bool,
    /// `+` on the arrow: a bar opens on the receiver.
    pub(super) opens: bool,
    /// `-`: the sender's bar closes.
    pub(super) closes: bool,
    pub(super) words: String,
    /// Just past the arrow, where a mark is written.
    pub(super) after: Span,
    /// The mark written, empty when there is none.
    pub(super) mark: Span,
}

/// What one reading of the lines gathers.
struct Reader<'a> {
    meant: Meant<'a>,
    names: &'a [&'a str],
    lines: Vec<Line>,
    /// `participant` and `actor` lines: the name, its label, whether an actor, and the line.
    declared: Vec<(String, Option<String>, bool, Span)>,
}

/// Where one line lies in the meant text.
#[derive(Clone, Copy)]
struct At<'a> {
    /// Without its indentation and trailing space.
    line: &'a str,
    from: usize,
    /// The whole line with its end, as deleting it takes it.
    whole: (usize, usize),
    number: usize,
}

impl At<'_> {
    fn to(&self) -> usize {
        self.from.saturating_add(self.line.len())
    }
}

/// Reads every line. Refusals go to `found`, one for each kind of spelling.
pub(super) fn read(
    found: &mut Found,
    source: &str,
    text: &Text,
    names: &[&str],
    math: bool,
) -> Vec<Line> {
    let mut reader = Reader {
        meant: Meant {
            text,
            source,
            math,
            spellings: Spellings::default(),
        },
        names,
        lines: Vec::new(),
        declared: Vec::new(),
    };
    reader.meant.escaped();
    let mut start = 0_usize;
    for (n, piece) in text.meant.split_inclusive('\n').enumerate() {
        let next = start.saturating_add(piece.len());
        let line = piece.trim();
        let indent = piece.len().saturating_sub(piece.trim_start().len());
        let at = At {
            line,
            from: start.saturating_add(indent),
            whole: (start, next),
            number: n.saturating_add(1),
        };
        start = next;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        reader.line(found, at);
        if reader.lines.len() > MAX_STEPS {
            let span = text.span(at.from, at.to());
            let message = format!("A sequence takes at most {MAX_STEPS} steps.");
            found.error(Code::S016, "steps", span, message);
            reader.lines.truncate(MAX_STEPS);
            break;
        }
    }
    reader.participants();
    reader.meant.spellings.report(
        &mut found.sink,
        &mut found.repairs,
        Code::S025,
        "sequence.steps",
        "steps",
    );
    reader.lines
}

impl Reader<'_> {
    fn line(&mut self, found: &mut Found, at: At<'_>) {
        if at.line.starts_with("%%") {
            let edit = (
                self.meant.span(at.from, at.from.saturating_add(2)),
                "#".to_owned(),
            );
            let advice = || ("A comment starts with `#`.".to_owned(), "Write # for %%");
            self.meant.refuse("%%", at, advice, vec![edit]);
            return;
        }
        let mut words = at.line.split_whitespace();
        let first = words.next().unwrap_or_default();
        let second = words.next().unwrap_or_default();
        // A participant may be called `end` or `loop`: an arrow after the first word says so.
        let arrow_next = second.starts_with('-') || second.starts_with("<<");
        if !arrow_next && self.keyword(found, at, first) {
            return;
        }
        self.message(found, at);
    }

    /// A line that starts with a word of its own. `false` when `first` is no such word.
    fn keyword(&mut self, found: &mut Found, at: At<'_>, first: &str) -> bool {
        let rest = at.line.get(first.len()..).unwrap_or_default().trim();
        let lower = first.to_ascii_lowercase();
        if first.ends_with(':') && lower != "gap:" {
            return false;
        }
        match lower.as_str() {
            "end" if rest.is_empty() => self.push(at, What::End, None),
            "loop" => self.open(at, Group::Loop, rest),
            "opt" => self.open(at, Group::Opt, rest),
            "alt" => self.open(at, Group::Alt, rest),
            "else" => {
                let words = self.meant.words(at, rest);
                self.push(at, What::Else(words), words_span(self.meant.text, at, rest));
            }
            "gap:" => {
                let words = self.meant.words(at, rest);
                self.push(at, What::Gap(words), words_span(self.meant.text, at, rest));
            }
            "note" => self.note(found, at),
            "par" | "critical" | "break" | "rect" | "box" => {
                self.meant.left_out(at);
                self.push(at, What::Unknown, None);
            }
            "and" | "option" | "create" | "destroy" | "links" | "link" => self.meant.left_out(at),
            "sequencediagram" | "autonumber" => {
                let edit = (self.meant.span(at.whole.0, at.whole.1), String::new());
                let advice = || {
                    (
                        format!(
                            "{} is not a line of steps: delete it. Numbered steps are left out \
                             for now.",
                            quote(at.line)
                        ),
                        "Delete the line",
                    )
                };
                self.meant.refuse("sequenceDiagram", at, advice, vec![edit]);
            }
            "title" => {
                let advice = || {
                    (
                        "The title is `title` in the [figure] table.".to_owned(),
                        "Move the title to [figure]",
                    )
                };
                self.meant.refuse("title", at, advice, Vec::new());
            }
            "participant" | "actor" => {
                let (name, label) = match rest.split_once(" as ") {
                    Some((name, label)) => (name.trim(), Some(label.trim().to_owned())),
                    None => (rest, None),
                };
                // From the line's first word to its end with the newline.
                let span = self.meant.span(at.from, at.whole.1);
                self.declared
                    .push((name.to_owned(), label, lower == "actor", span));
            }
            "activate" | "deactivate" => self.activation(at, rest, lower == "activate"),
            _ => return false,
        }
        true
    }

    fn push(&mut self, at: At<'_>, what: What, words_span: Option<Span>) {
        let span = self.meant.span(at.from, at.to());
        self.lines.push(Line {
            what,
            span,
            words_span,
            number: at.number,
        });
    }

    fn open(&mut self, at: At<'_>, group: Group, rest: &str) {
        self.push(
            at,
            What::Open(group, rest.replace("\\n", "\n")),
            words_span(self.meant.text, at, rest),
        );
    }

    /// Mermaid's `activate x`: the arrow to `x` above it takes a `+`, and `deactivate x` the
    /// arrow from `x` a `-`. Read as meant, so that nothing follows from it.
    fn activation(&mut self, at: At<'_>, name: &str, opens: bool) {
        let who = self.names.iter().position(|n| *n == name);
        let arrow = who.and_then(|who| {
            self.lines
                .iter_mut()
                .rev()
                .find_map(|line| match &mut line.what {
                    What::Message(a) if (if opens { a.to } else { a.from }) == who => Some(a),
                    What::Message(_)
                    | What::Open(..)
                    | What::Unknown
                    | What::Else(_)
                    | What::End
                    | What::Note(..)
                    | What::Gap(_) => None,
                })
        });
        let edits = match arrow {
            Some(a) if !a.opens && !a.closes => {
                let mark = if opens { "+" } else { "-" };
                if opens {
                    a.opens = true;
                } else {
                    a.closes = true;
                }
                vec![
                    (a.after, mark.to_owned()),
                    (self.meant.text.span(at.whole.0, at.whole.1), String::new()),
                ]
            }
            Some(_) | None => Vec::new(),
        };
        let advice = || {
            (
                "Bars are marked on the arrows: `a ->+ b` opens one on b, `b -->- a` closes it; \
                 or leave both out, and a reply closes a bar by itself."
                    .to_owned(),
                "Mark the arrows in place of activate and deactivate",
            )
        };
        self.meant.refuse("activate", at, advice, edits);
    }

    fn note(&mut self, found: &mut Found, at: At<'_>) {
        let Some((head, said)) = at.line.split_once(':') else {
            self.unreadable(found, at);
            return;
        };
        let lower = head.to_ascii_lowercase();
        let mut head_words = lower.split_whitespace().skip(1);
        let side = head_words.next().unwrap_or_default();
        let skipped = match side {
            "over" => 2,
            "left" | "right" if head_words.next() == Some("of") => 3,
            _ => {
                self.unreadable(found, at);
                return;
            }
        };
        let over: String = head
            .split_whitespace()
            .skip(skipped)
            .collect::<Vec<_>>()
            .join(" ");
        let named: Vec<&str> = over.split(',').map(str::trim).collect();
        if !head.starts_with("note over ") {
            let written = format!("note over {}", named.join(", "));
            let edit = (
                self.meant
                    .span(at.from, at.from.saturating_add(head.trim_end().len())),
                written.clone(),
            );
            let advice = || (format!("Write `{written}:{said}`."), "Write note over");
            self.meant.refuse("note", at, advice, vec![edit]);
        }
        let said_at = head.len().saturating_add(1);
        let said_raw = at.line.get(said_at..).unwrap_or_default().trim();
        let words = self.meant.words(at, said_raw);
        let places: Vec<usize> = named
            .iter()
            .filter_map(|name| self.who(found, at, name))
            .collect();
        if places.len() != named.len() {
            return;
        }
        if places.len() > 2 || words.is_empty() {
            self.unreadable(found, at);
            return;
        }
        let first = places.iter().copied().min().unwrap_or(0);
        let last = places.iter().copied().max().unwrap_or(0);
        self.push(
            at,
            What::Note(first, last, words),
            words_span(self.meant.text, at, said_raw),
        );
    }

    fn unreadable(&mut self, found: &mut Found, at: At<'_>) {
        let span = self.meant.span(at.from, at.to());
        let message = format!(
            "{} is not a step. A step is `a -> b: words`, `b --> a: words`, `loop`, `opt`, \
             `alt`, `else`, `end`, `note over a, b: words` or `gap: words`.",
            quote(at.line)
        );
        found.error(Code::S025, &format!("steps:{}", at.number), span, message);
    }

    /// `participant` lines: they go, and what they said goes to `[box.<id>]` tables.
    fn participants(&mut self) {
        let declared = std::mem::take(&mut self.declared);
        if let Some(spelling) =
            super::participant_spelling(self.meant.source, self.names, &declared)
        {
            self.meant.spellings.set("participant", spelling);
        }
    }
}

/// Exact source span of `written` at the trimmed end of `at.line`, or `None` if empty.
fn words_span(text: &Text, at: At<'_>, written: &str) -> Option<Span> {
    (!written.is_empty()).then(|| text.span(at.to().saturating_sub(written.len()), at.to()))
}
