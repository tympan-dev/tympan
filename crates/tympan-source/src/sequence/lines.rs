//! One line of `steps` to one step, and Mermaid's spellings answered with what to write.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::near::closest;
use tympan_model::sequence::Group;
use tympan_model::span::Span;

use super::text::Text;
use super::{Found, MAX_PARTICIPANTS, MAX_STEPS, Repair};
use crate::sink::{list, plural, quote};

/// A line that is a step, before groups and bars are resolved.
pub(super) struct Line {
    pub(super) what: What,
    /// The line without its indentation.
    pub(super) span: Span,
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

/// The arrows, ours and Mermaid's, longest first where one begins another.
const ARROWS: [(&str, bool, Option<&str>); 10] = [
    ("<<-->>", true, Some("lost")),
    ("<<->>", false, Some("lost")),
    ("-->>", true, Some("-->>")),
    ("->>", false, Some("->>")),
    ("-->", true, None),
    ("->", false, None),
    (" --x ", true, Some("lost")),
    (" --) ", true, Some("lost")),
    (" -x ", false, Some("lost")),
    (" -) ", false, Some("lost")),
];

/// Every line with one refused spelling.
struct Spelling {
    count: usize,
    first: Span,
    /// What is wrong and what to write, of the first line.
    advice: String,
    title: &'static str,
    edits: Vec<(Span, String)>,
    /// Whether the edits answer every one of the lines.
    whole: bool,
}

/// What one reading of the lines gathers.
struct Reader<'a> {
    text: &'a Text,
    source: &'a str,
    names: &'a [&'a str],
    math: bool,
    spellings: BTreeMap<&'static str, Spelling>,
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
        text,
        source,
        names,
        math,
        spellings: BTreeMap::new(),
        lines: Vec::new(),
        declared: Vec::new(),
    };
    reader.escaped();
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
    reader.report(found);
    reader.lines
}

impl Reader<'_> {
    fn span(&self, from: usize, to: usize) -> Span {
        self.text.span(from, to)
    }

    /// Notes one line of a refused spelling. `edit` is what rewrites it, if anything does.
    fn refuse(
        &mut self,
        kind: &'static str,
        at: At<'_>,
        advice: impl FnOnce() -> (String, &'static str),
        edits: Vec<(Span, String)>,
    ) {
        let first = self.span(at.from, at.to());
        let spelling = self.spellings.entry(kind).or_insert_with(|| {
            let (advice, title) = advice();
            Spelling {
                count: 0,
                first,
                advice,
                title,
                edits: Vec::new(),
                whole: true,
            }
        });
        spelling.count = spelling.count.saturating_add(1);
        spelling.whole &= !edits.is_empty();
        spelling.edits.extend(edits);
    }

    /// `\n` between `"""` is a new line to TOML, so it is refused: `'''` keeps it.
    fn escaped(&mut self) {
        let Some(&first) = self.text.escapes.first() else {
            return;
        };
        let raw = self
            .source
            .get(self.text.whole.start()..self.text.whole.end())
            .unwrap_or_default();
        let mut inner = raw;
        for quotes in ["\"\"\"", "\""] {
            if let Some(rest) = raw.strip_prefix(quotes) {
                inner = rest.strip_suffix(quotes).unwrap_or(rest);
                break;
            }
        }
        // Between `'''` no escape is read, so only `\"` can be carried over.
        let kept = inner.replace("\\\"", "\"");
        let plain = !kept.contains("'''") && kept.replace("\\n", "").find('\\').is_none();
        let lead = if inner.starts_with('\n') { "" } else { "\n" };
        let edits = if plain {
            vec![(self.text.whole, format!("'''{lead}{kept}'''"))]
        } else {
            Vec::new()
        };
        let count = self.text.escapes.len();
        self.spellings.insert(
            "escape",
            Spelling {
                count,
                first,
                advice: "Between double quotes TOML reads `\\n` as a new line of the file, which \
                         would split the step. Write steps between ''' and `\\n` breaks a line \
                         of words."
                    .to_owned(),
                title: "Write steps between '''",
                edits,
                whole: plain,
            },
        );
    }

    fn line(&mut self, found: &mut Found, at: At<'_>) {
        if at.line.starts_with("%%") {
            let edit = (
                self.span(at.from, at.from.saturating_add(2)),
                "#".to_owned(),
            );
            let advice = || ("A comment starts with `#`.".to_owned(), "Write # for %%");
            self.refuse("%%", at, advice, vec![edit]);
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
            "end" if rest.is_empty() => self.push(at, What::End),
            "loop" => self.open(at, Group::Loop, rest),
            "opt" => self.open(at, Group::Opt, rest),
            "alt" => self.open(at, Group::Alt, rest),
            "else" => {
                let words = self.words(at, rest);
                self.push(at, What::Else(words));
            }
            "gap:" => {
                let words = self.words(at, rest);
                self.push(at, What::Gap(words));
            }
            "note" => self.note(found, at),
            "par" | "critical" | "break" | "rect" | "box" => {
                self.left_out(at);
                self.push(at, What::Unknown);
            }
            "and" | "option" | "create" | "destroy" | "links" | "link" => self.left_out(at),
            "sequencediagram" | "autonumber" => {
                let edit = (self.span(at.whole.0, at.whole.1), String::new());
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
                self.refuse("sequenceDiagram", at, advice, vec![edit]);
            }
            "title" => {
                let advice = || {
                    (
                        "The title is `title` in the [figure] table.".to_owned(),
                        "Move the title to [figure]",
                    )
                };
                self.refuse("title", at, advice, Vec::new());
            }
            "participant" | "actor" => {
                let (name, label) = match rest.split_once(" as ") {
                    Some((name, label)) => (name.trim(), Some(label.trim().to_owned())),
                    None => (rest, None),
                };
                // From the line's first word to its end with the newline.
                let span = self.span(at.from, at.whole.1);
                self.declared
                    .push((name.to_owned(), label, lower == "actor", span));
            }
            "activate" | "deactivate" => self.activation(at, rest, lower == "activate"),
            _ => return false,
        }
        true
    }

    fn push(&mut self, at: At<'_>, what: What) {
        let span = self.span(at.from, at.to());
        self.lines.push(Line {
            what,
            span,
            number: at.number,
        });
    }

    fn open(&mut self, at: At<'_>, group: Group, rest: &str) {
        let words = rest.to_owned().replace("\\n", "\n");
        self.push(at, What::Open(group, words));
    }

    fn left_out(&mut self, at: At<'_>) {
        let advice = || {
            (
                format!(
                    "{} is left out of sequences for now; write the steps without it.",
                    quote(at.line.split_whitespace().next().unwrap_or_default())
                ),
                "",
            )
        };
        self.refuse("left out", at, advice, Vec::new());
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
                    (self.text.span(at.whole.0, at.whole.1), String::new()),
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
        self.refuse("activate", at, advice, edits);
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
                self.span(at.from, at.from.saturating_add(head.trim_end().len())),
                written.clone(),
            );
            let advice = || (format!("Write `{written}:{said}`."), "Write note over");
            self.refuse("note", at, advice, vec![edit]);
        }
        let said_at = head.len().saturating_add(1);
        let words = self.words(at, at.line.get(said_at..).unwrap_or_default().trim());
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
        self.push(at, What::Note(first, last, words));
    }

    /// The place of a participant. An unknown name close to one is read as that one, so that
    /// nothing follows from the slip.
    fn who(&mut self, found: &mut Found, at: At<'_>, name: &str) -> Option<usize> {
        if let Some(place) = self.names.iter().position(|n| *n == name) {
            return Some(place);
        }
        let near = closest(name, self.names.iter().copied());
        let id = format!("steps:{}:{name}", at.number);
        let offset = at.line.find(name).unwrap_or(0);
        let start = at.from.saturating_add(offset);
        let span = self.span(start, start.saturating_add(name.len()));
        let hint = near.map_or_else(
            || format!("; lifelines names {}.", list(self.names.iter().copied())),
            |near| format!("; did you mean `{near}`?"),
        );
        let message = format!("{} is not in lifelines{hint}", quote(name));
        found.error(Code::S012, &id, span, message);
        let near = near?;
        found.repairs.push(Repair {
            code: Code::S012,
            id,
            title: format!("Write {near} for {name}"),
            edits: vec![(span, near.to_owned())],
        });
        self.names.iter().position(|n| *n == near)
    }

    fn unreadable(&mut self, found: &mut Found, at: At<'_>) {
        let span = self.span(at.from, at.to());
        let message = format!(
            "{} is not a step. A step is `a -> b: words`, `b --> a: words`, `loop`, `opt`, \
             `alt`, `else`, `end`, `note over a, b: words` or `gap: words`.",
            quote(at.line)
        );
        found.error(Code::S025, &format!("steps:{}", at.number), span, message);
    }

    /// The words of a step: `\n` breaks a line, outside math; `<br>` is told to.
    fn words(&mut self, at: At<'_>, written: &str) -> String {
        let offset = at
            .line
            .len()
            .saturating_sub(written.len())
            .saturating_add(at.from);
        let mut out = String::with_capacity(written.len());
        let mut in_math = false;
        let mut breaks = Vec::new();
        let mut chars = written.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let rest = written.get(i..).unwrap_or_default();
            if let Some(tag) = ["<br/>", "<br />", "<br>"]
                .into_iter()
                .find(|tag| rest.starts_with(tag))
            {
                let from = offset.saturating_add(i);
                let escape = if self
                    .source
                    .get(self.text.whole.start()..)
                    .is_some_and(|s| s.starts_with('"'))
                {
                    "\\\\n"
                } else {
                    "\\n"
                };
                breaks.push((
                    self.text.span(from, from.saturating_add(tag.len())),
                    escape.to_owned(),
                ));
                out.push('\n');
                for _ in 1..tag.len() {
                    chars.next();
                }
            } else if c == '\\' && chars.peek().is_some_and(|&(_, n)| n == '$') {
                out.push(c);
                out.extend(chars.next().map(|(_, n)| n));
            } else if c == '\\' && !in_math && chars.peek().is_some_and(|&(_, n)| n == 'n') {
                chars.next();
                out.push('\n');
            } else {
                in_math ^= self.math && c == '$';
                out.push(c);
            }
        }
        if !breaks.is_empty() {
            let advice = || {
                (
                    "A line of words is broken with `\\n`.".to_owned(),
                    "Write \\n for <br>",
                )
            };
            self.refuse("<br>", at, advice, breaks);
        }
        out.trim().to_owned()
    }

    fn message(&mut self, found: &mut Found, at: At<'_>) {
        let colon = at.line.find(':');
        let head = colon.and_then(|c| at.line.get(..c)).unwrap_or(at.line);
        let arrow = ARROWS
            .iter()
            .filter_map(|arrow| head.find(arrow.0).map(|i| (i, arrow)))
            .min_by_key(|(i, _)| *i);
        let Some((i, &(token, reply, refused))) = arrow else {
            self.unreadable(found, at);
            return;
        };
        let Some(colon) = colon else {
            let span = self.span(at.from, at.to());
            let id = format!("steps:{}", at.number);
            let message = format!(
                "{} has no colon: write `{}:`, with words after it or none.",
                quote(at.line),
                at.line
            );
            found.error(Code::S025, &id, span, message);
            found.repairs.push(Repair {
                code: Code::S025,
                id,
                title: "Add the colon".to_owned(),
                edits: vec![(self.span(at.to(), at.to()), ":".to_owned())],
            });
            return;
        };
        // The spaced tokens of `-x` carry their spaces.
        let start = i.saturating_add(token.len().saturating_sub(token.trim_start().len()));
        let end = start.saturating_add(token.trim().len());
        let tail = head.get(end..).unwrap_or_default();
        let mark = tail.chars().next().filter(|c| matches!(c, '+' | '-'));
        let mark_len = mark.map_or(0, char::len_utf8);
        let from = head.get(..i).unwrap_or_default().trim();
        let to = tail.get(mark_len..).unwrap_or_default().trim();
        let single = |name: &str| !name.is_empty() && !name.contains(char::is_whitespace);
        if !single(from) || !single(to) {
            self.unreadable(found, at);
            return;
        }
        let at_byte = |n: usize| at.from.saturating_add(n);
        if let Some(kind) = refused {
            let ours = if reply { "-->" } else { "->" };
            let line = format!(
                "{}{ours}{}",
                at.line.get(..start).unwrap_or_default(),
                at.line.get(end..).unwrap_or_default()
            );
            let edit = (self.span(at_byte(start), at_byte(end)), ours.to_owned());
            let advice = || {
                let why = match kind {
                    "->>" => "`->>` is Mermaid's spelling of a message",
                    "-->>" => "`-->>` is Mermaid's spelling of a reply",
                    _ => "A sequence has no lost, asynchronous or two-headed messages",
                };
                let title = match kind {
                    "->>" => "Write -> for ->>",
                    "-->>" => "Write --> for -->>",
                    _ => "Write a plain message or reply",
                };
                (format!("{why}: write `{line}`."), title)
            };
            self.refuse(kind, at, advice, vec![edit]);
        }
        let said = at
            .line
            .get(colon.saturating_add(1)..)
            .unwrap_or_default()
            .trim();
        let words = self.words(at, said);
        let from = self.who(found, at, from);
        let to = self.who(found, at, to);
        let (Some(from), Some(to)) = (from, to) else {
            return;
        };
        let mark_at = at_byte(end);
        self.push(
            at,
            What::Message(Arrow {
                from,
                to,
                reply,
                opens: mark == Some('+'),
                closes: mark == Some('-'),
                words,
                after: self.span(mark_at, mark_at),
                mark: self.span(mark_at, mark_at.saturating_add(mark_len)),
            }),
        );
    }

    /// `participant` lines: they go, and what they said goes to `[box.<id>]` tables.
    fn participants(&mut self) {
        let declared = std::mem::take(&mut self.declared);
        let Some(&(_, _, _, first)) = declared.first() else {
            return;
        };
        let mut edits = Vec::new();
        let mut tables = String::new();
        let mut advice = Vec::new();
        // More than a sequence takes are counted and not looked into, and nothing is rewritten.
        let mut whole = declared.len() <= MAX_PARTICIPANTS;
        for (name, label, actor, span) in declared.iter().take(MAX_PARTICIPANTS) {
            let mut table = Vec::new();
            if let Some(label) = label {
                let quoted = label.replace('\\', "\\\\").replace('"', "\\\"");
                table.push(format!("label = \"{quoted}\""));
            }
            if *actor {
                table.push("shape = \"person\"".to_owned());
            }
            let headed = !table.is_empty() && self.source.contains(&format!("[box.{name}]"));
            whole &= self.names.contains(&name.as_str()) && !headed;
            if advice.is_empty() {
                let keys = if table.is_empty() {
                    String::new()
                } else {
                    format!(", and [box.{name}] with {}", table.join(" and "))
                };
                advice.push(format!(
                    "Participants are named in lifelines: put \"{name}\" there{keys}, and delete \
                     this line."
                ));
            }
            if !table.is_empty() {
                tables.push_str(&format!("\n[box.{name}]\n{}\n", table.join("\n")));
            }
            edits.push((*span, String::new()));
        }
        if !tables.is_empty() {
            let end = self.source.len();
            let lead = if self.source.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            edits.push((Span::new(end, end), format!("{lead}{tables}")));
        }
        self.spellings.insert(
            "participant",
            Spelling {
                count: declared.len(),
                first,
                advice: advice.concat(),
                title: "Name the participants in lifelines and [box] tables",
                edits: if whole { edits } else { Vec::new() },
                whole,
            },
        );
    }

    /// One finding for each kind, with its fix.
    fn report(&mut self, found: &mut Found) {
        for (kind, spelling) in std::mem::take(&mut self.spellings) {
            let id = format!("steps:{kind}");
            let many = if spelling.count > 1 {
                format!(
                    " {} are written so; this is the first.",
                    plural(spelling.count, "line", "lines")
                )
            } else {
                String::new()
            };
            let message = format!("{}{many}", spelling.advice);
            found.error(Code::S025, &id, spelling.first, message);
            if spelling.whole && !spelling.edits.is_empty() {
                found.repairs.push(Repair {
                    code: Code::S025,
                    id,
                    title: spelling.title.to_owned(),
                    edits: spelling.edits,
                });
            }
        }
    }
}
