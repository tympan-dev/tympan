//! What a key from another diagram language means here. These are S003, not aliases.

use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::span::Span;

use crate::edges::{head, heads};
use crate::inside::Repair;
use crate::read::span_of;

#[derive(Clone, Copy)]
pub(crate) enum Place {
    Figure,
    Box,
    Edge,
}

const BOTH: &str = r#"from_head = "triangle""#;

enum Answer<'a> {
    Both,
    Head(&'a str),
    Heads,
    Direction,
    Rename(&'static str),
    Container,
}

impl Place {
    fn answer<'a>(self, key: &str, value: &'a DeValue<'_>) -> Option<Answer<'a>> {
        match (self, key) {
            (Self::Edge, "bidirectional" | "both") if value.as_bool() == Some(true) => {
                Some(Answer::Both)
            }
            (Self::Edge, "dir") if value.as_str() == Some("both") => Some(Answer::Both),
            (Self::Edge, "arrow" | "arrowhead" | "head") => Some(match value.as_str() {
                Some(name) if head(name).is_some() => Answer::Head(name),
                _ => Answer::Heads,
            }),
            (Self::Figure, "direction" | "rankdir" | "layout") => Some(Answer::Direction),
            (Self::Edge, "source") => Some(Answer::Rename("from")),
            (Self::Edge, "target") => Some(Answer::Rename("to")),
            (Self::Box, "name" | "title") => Some(Answer::Rename("label")),
            (Self::Box, "group" | "parent" | "children") => Some(Answer::Container),
            _ => None,
        }
    }

    pub(crate) fn hint(self, key: &str, value: &DeValue<'_>) -> Option<String> {
        Some(match self.answer(key, value)? {
            Answer::Both => format!(": write `{BOTH}`."),
            Answer::Head(name) => format!(": write `to_head = \"{name}\"`."),
            Answer::Heads => format!(": `to_head` takes one of {}.", heads()),
            Answer::Direction => {
                ": the order in `areas` says the direction; remove the key.".to_owned()
            }
            Answer::Rename(name) => format!(": write `{name}` instead."),
            Answer::Container => ": a container is a box with its own `areas`.".to_owned(),
        })
    }

    pub(crate) fn repairs(
        self,
        out: &mut Vec<Repair>,
        source: &str,
        path: &str,
        table: &DeTable<'_>,
    ) {
        for (key, value) in table {
            let name = key.get_ref().as_ref();
            let Some(answer) = self.answer(name, value.get_ref()) else {
                continue;
            };
            let path = format!("{path}.{name}");
            let key_span = span_of(key);
            let value_span = span_of(value);
            let (title, span, text) = match answer {
                Answer::Both => (
                    format!("Replace {path} with {BOTH}"),
                    Span::new(key_span.start(), value_span.end()),
                    BOTH.to_owned(),
                ),
                Answer::Head(_) => (
                    format!("Rename {path} to to_head"),
                    key_span,
                    "to_head".to_owned(),
                ),
                Answer::Rename(to)
                    if value.get_ref().as_str().is_some()
                        || (matches!(self, Self::Edge) && value.get_ref().as_array().is_some()) =>
                {
                    (format!("Rename {path} to {to}"), key_span, to.to_owned())
                }
                Answer::Direction => {
                    let Some(span) = removal(source, key_span, value_span) else {
                        continue;
                    };
                    (format!("Remove {path}"), span, String::new())
                }
                Answer::Rename(_) | Answer::Heads | Answer::Container => continue,
            };
            out.push(Repair {
                code: Code::S003,
                id: path.clone(),
                path,
                title,
                edits: vec![(span, text)],
                keys: Vec::new(),
            });
        }
    }
}

/// Remove just the assignment, keeping a comment or the next key of an inline table.
fn removal(source: &str, key: Span, value: Span) -> Option<Span> {
    if source.get(key.end()..value.start())?.trim() != "=" {
        return None;
    }
    let before = source.get(..key.start())?;
    let line = before.rsplit('\n').next()?;
    let rest = source.get(value.end()..)?;
    let tail = rest.trim_start_matches([' ', '\t']);
    let at = source.len().saturating_sub(tail.len());
    let start = if line.trim().is_empty() || line.trim_end().ends_with('.') {
        key.start().saturating_sub(line.len())
    } else {
        key.start()
    };
    let end = if tail.starts_with("\r\n") {
        at.saturating_add(2)
    } else if tail.starts_with(['\n', ',']) {
        at.saturating_add(1)
    } else {
        at
    };
    Some(Span::new(start, end))
}
