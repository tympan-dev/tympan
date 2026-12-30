//! The text as meant, and the spellings in it that are refused.

use tympan_model::span::Span;

use super::At;
use crate::inside::{Spelling, Spellings, Text};
use crate::sink::quote;

/// The text of `steps` and what has been refused of how it is written.
pub(super) struct Meant<'a> {
    pub(super) text: &'a Text,
    pub(super) source: &'a str,
    pub(super) math: bool,
    pub(super) spellings: Spellings,
}

impl Meant<'_> {
    pub(super) fn span(&self, from: usize, to: usize) -> Span {
        self.text.span(from, to)
    }

    /// Notes one line of a refused spelling. `edit` is what rewrites it, if anything does.
    pub(super) fn refuse(
        &mut self,
        kind: &'static str,
        at: At<'_>,
        advice: impl FnOnce() -> (String, &'static str),
        edits: Vec<(Span, String)>,
    ) {
        let place = self.span(at.from, at.to());
        self.spellings.add(kind, place, advice, edits);
    }

    /// `\n` between `"""` is a new line to TOML, so it is refused: `'''` keeps it.
    pub(super) fn escaped(&mut self) {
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
        self.spellings.set(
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

    /// The words of a step: `\n` breaks a line, outside math; `<br>` is told to.
    pub(super) fn words(&mut self, at: At<'_>, written: &str) -> String {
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

    pub(super) fn left_out(&mut self, at: At<'_>) {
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
}
