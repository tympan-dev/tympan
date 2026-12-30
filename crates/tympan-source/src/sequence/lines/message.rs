//! A step that is a message: its arrow, its two ends and its words.

use tympan_model::diag::Code;
use tympan_model::near::closest;

use super::{Arrow, At, Reader, What, words_span};
use crate::inside::Repair;
use crate::sequence::Found;
use crate::sink::{list, quote};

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

impl Reader<'_> {
    pub(super) fn message(&mut self, found: &mut Found, at: At<'_>) {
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
            let span = self.meant.span(at.from, at.to());
            let id = format!("steps:{}", at.number);
            let message = format!(
                "{} has no colon: write `{}:`, with words after it or none.",
                quote(at.line),
                at.line
            );
            found.error(Code::S025, &id, span, message);
            found.repairs.push(Repair {
                keys: Vec::new(),
                path: "sequence.steps".to_owned(),
                code: Code::S025,
                id,
                title: "Add the colon".to_owned(),
                edits: vec![(self.meant.span(at.to(), at.to()), ":".to_owned())],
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
            let edit = (
                self.meant.span(at_byte(start), at_byte(end)),
                ours.to_owned(),
            );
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
            self.meant.refuse(kind, at, advice, vec![edit]);
        }
        let said = at
            .line
            .get(colon.saturating_add(1)..)
            .unwrap_or_default()
            .trim();
        let words = self.meant.words(at, said);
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
                after: self.meant.span(mark_at, mark_at),
                mark: self.meant.span(mark_at, mark_at.saturating_add(mark_len)),
            }),
            words_span(self.meant.text, at, said),
        );
    }

    /// The place of a participant. An unknown name close to one is read as that one, so that
    /// nothing follows from the slip.
    pub(super) fn who(&mut self, found: &mut Found, at: At<'_>, name: &str) -> Option<usize> {
        if let Some(place) = self.names.iter().position(|n| *n == name) {
            return Some(place);
        }
        let near = closest(name, self.names.iter().copied());
        let id = format!("steps:{}:{name}", at.number);
        let offset = at.line.find(name).unwrap_or(0);
        let start = at.from.saturating_add(offset);
        let span = self.meant.span(start, start.saturating_add(name.len()));
        let hint = near.map_or_else(
            || format!("; lifelines names {}.", list(self.names.iter().copied())),
            |near| format!("; did you mean `{near}`?"),
        );
        let message = format!("{} is not in lifelines{hint}", quote(name));
        found.error(Code::S012, &id, span, message);
        let near = near?;
        found.repairs.push(Repair {
            keys: Vec::new(),
            path: "sequence.steps".to_owned(),
            code: Code::S012,
            id,
            title: format!("Write {near} for {name}"),
            edits: vec![(span, near.to_owned())],
        });
        self.names.iter().position(|n| *n == near)
    }
}
