//! Typed access to the TOML tree, reporting what does not fit.

use toml::Spanned;
use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::near::closest;
use tympan_model::refined::{NonNegSubUnits, PositiveSubUnits, RevealFrame};
use tympan_model::span::{Located, Span};

use crate::number::{self, Refusal};
use crate::sink::{Sink, list, quote};

pub(crate) fn span_of<T>(spanned: &Spanned<T>) -> Span {
    let range = spanned.span();
    Span::new(range.start, range.end)
}

/// The entries of a table in source order (the parser keeps them in key order).
pub(crate) fn entries<'a, 'i>(table: &'a DeTable<'i>) -> Vec<(&'a str, Span, Node<'a, 'i>)> {
    let mut entries: Vec<_> = table
        .iter()
        .map(|(key, value)| {
            let node = Node {
                value: value.get_ref(),
                span: span_of(value),
            };
            (key.get_ref().as_ref(), span_of(key), node)
        })
        .collect();
    entries.sort_by_key(|(_, span, _)| *span);
    entries
}

/// A value and where it was written.
#[derive(Clone, Copy)]
pub(crate) struct Node<'a, 'i> {
    pub(crate) value: &'a DeValue<'i>,
    pub(crate) span: Span,
}

/// What an error inside one table is reported against.
pub(crate) struct Table<'a, 'i> {
    /// `box.a`, `edge[3]`; empty for the whole file.
    pub(crate) path: String,
    /// The item: `a`, `edge[3]`.
    pub(crate) id: Option<String>,
    /// The table's header.
    pub(crate) span: Span,
    entries: Vec<(&'a str, Span, Node<'a, 'i>)>,
}

/// A value found under a key.
pub(crate) struct Field<'a, 'i> {
    pub(crate) node: Node<'a, 'i>,
    pub(crate) path: String,
}

impl<'a, 'i> Table<'a, 'i> {
    pub(crate) fn new(
        table: &'a DeTable<'i>,
        path: String,
        id: Option<String>,
        span: Span,
    ) -> Table<'a, 'i> {
        Table {
            path,
            id,
            span,
            entries: entries(table),
        }
    }

    /// Every entry of the table, in source order.
    pub(crate) fn fields(&self) -> Vec<(&'a str, Field<'a, 'i>)> {
        self.entries
            .iter()
            .map(|(key, _, node)| {
                let field = Field {
                    node: *node,
                    path: self.path_of(key),
                };
                (*key, field)
            })
            .collect()
    }

    pub(crate) fn path_of(&self, key: &str) -> String {
        if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<Field<'a, 'i>> {
        let (_, _, node) = self.entries.iter().find(|(k, _, _)| *k == key)?;
        Some(Field {
            node: *node,
            path: self.path_of(key),
        })
    }

    /// Reports every key outside `valid`. `hint` may explain a key better than the list can.
    pub(crate) fn known_keys(
        &self,
        sink: &mut Sink,
        valid: &[&str],
        hint: impl Fn(&str, &DeValue<'i>) -> Option<String>,
    ) {
        for (key, span, node) in &self.entries {
            if valid.contains(key) {
                continue;
            }
            let path = self.path_of(key);
            sink.error(Code::S003, self.id.as_deref(), Some(&path), *span, || {
                let place = if self.path.is_empty() {
                    "at the top of the file".to_owned()
                } else {
                    format!("in {}", self.path)
                };
                let after = hint(key, node.value).unwrap_or_else(|| {
                    let keys = list(valid.iter().copied());
                    match closest(key, valid.iter().copied()) {
                        Some(near) => format!("; did you mean `{near}`? Valid keys: {keys}."),
                        None => format!(". Valid keys: {keys}."),
                    }
                });
                format!("Unknown key {} {place}{after}", quote(key))
            });
        }
    }

    /// Reports a required key that is absent.
    pub(crate) fn require(&self, sink: &mut Sink, key: &str, what: &str) -> Option<Field<'a, 'i>> {
        let found = self.get(key);
        if found.is_none() {
            let path = self.path_of(key);
            sink.error(
                Code::S004,
                self.id.as_deref(),
                Some(&path),
                self.span,
                || format!("{} needs the key `{key}`: {what}.", self.path),
            );
        }
        found
    }

    /// Reports a value of this table.
    pub(crate) fn error(
        &self,
        sink: &mut Sink,
        code: Code,
        field: &Field<'_, '_>,
        message: impl FnOnce() -> String,
    ) {
        let id = self.id.as_deref();
        sink.error(code, id, Some(&field.path), field.node.span, message);
    }

    pub(crate) fn wrong_type(&self, sink: &mut Sink, field: &Field<'_, '_>, expected: &str) {
        self.error(sink, Code::S004, field, || {
            format!(
                "{} must be {expected}, not {}.",
                field.path,
                kind(field.node.value)
            )
        });
    }

    pub(crate) fn text(&self, sink: &mut Sink, field: &Field<'a, 'i>) -> Option<&'a str> {
        let text = field.node.value.as_str();
        if text.is_none() {
            self.wrong_type(sink, field, "a string");
        }
        text
    }

    pub(crate) fn array(
        &self,
        sink: &mut Sink,
        field: &Field<'a, 'i>,
        expected: &str,
    ) -> Option<Vec<Field<'a, 'i>>> {
        let Some(array) = field.node.value.as_array() else {
            self.wrong_type(sink, field, expected);
            return None;
        };
        let elements = array.iter().enumerate().map(|(i, value)| Field {
            node: Node {
                value: value.get_ref(),
                span: span_of(value),
            },
            path: format!("{}[{i}]", field.path),
        });
        Some(elements.collect())
    }

    /// The optional string under `key`, located.
    pub(crate) fn string(&self, sink: &mut Sink, key: &str) -> Option<Located<String>> {
        let field = self.get(key)?;
        let text = self.text(sink, &field)?;
        Some(Located::new(text.to_owned(), field.node.span, field.path))
    }

    /// The optional boolean under `key`, located.
    pub(crate) fn boolean(&self, sink: &mut Sink, key: &str) -> Option<Located<bool>> {
        let field = self.get(key)?;
        match field.node.value {
            DeValue::Boolean(value) => Some(Located::new(*value, field.node.span, field.path)),
            DeValue::String(_)
            | DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Datetime(_)
            | DeValue::Array(_)
            | DeValue::Table(_) => {
                self.wrong_type(sink, &field, "true or false");
                None
            }
        }
    }

    /// A name matching `[a-z][a-z0-9_-]*`.
    pub(crate) fn name(&self, sink: &mut Sink, field: &Field<'a, 'i>) -> Option<Located<Name>> {
        let text = self.text(sink, field)?;
        let name = Name::new(text);
        if name.is_none() {
            self.error(sink, Code::S005, field, || bad_name(&field.path, text));
        }
        Some(Located::new(name?, field.node.span, field.path.clone()))
    }

    pub(crate) fn optional_name(&self, sink: &mut Sink, key: &str) -> Option<Located<Name>> {
        let field = self.get(key)?;
        self.name(sink, &field)
    }

    /// `reveal`: the first frame the thing is in.
    pub(crate) fn reveal(&self, sink: &mut Sink) -> Option<Located<u8>> {
        let field = self.get("reveal")?;
        let Some(written) = field.node.value.as_integer() else {
            self.wrong_type(sink, &field, "a whole number from 1 to 64");
            return None;
        };
        let value = u8::from_str_radix(written.as_str(), written.radix())
            .ok()
            .and_then(RevealFrame::try_new)
            .map(RevealFrame::get);
        if value.is_none() {
            self.error(sink, Code::S013, &field, || {
                format!("{} must be a whole number from 1 to 64.", field.path)
            });
        }
        Some(Located::new(value?, field.node.span, field.path))
    }

    /// `color`: the name of a colour. A value written there is told where values go.
    pub(crate) fn color(&self, sink: &mut Sink) -> Option<Located<Name>> {
        self.color_key(sink, "color")
    }

    /// A colour name under `key` (such as `color`, `low_color`, `high_color`).
    pub(crate) fn color_key(&self, sink: &mut Sink, key: &str) -> Option<Located<Name>> {
        let field = self.get(key)?;
        if let Some(text) = field.node.value.as_str()
            && is_value(text)
        {
            self.error(sink, Code::S005, &field, || {
                format!(
                    "{} takes the name of a colour, not a value: put the value under [colors] \
                     and name it.",
                    field.path
                )
            });
            return None;
        }
        self.name(sink, &field)
    }

    /// A length in sub-units, at least `least`.
    pub(crate) fn length(
        &self,
        sink: &mut Sink,
        field: &Field<'a, 'i>,
        least: Least,
    ) -> Option<i32> {
        let (text, held) = match field.node.value {
            DeValue::Integer(n) => (n.as_str(), number::integer(n.as_str(), n.radix())),
            DeValue::Float(n) => (n.as_str(), number::decimal(n.as_str())),
            DeValue::String(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)
            | DeValue::Array(_)
            | DeValue::Table(_) => {
                self.wrong_type(sink, field, "a number");
                return None;
            }
        };
        let broken = match held {
            Ok(v) if least == Least::Above0 => match PositiveSubUnits::try_new(v) {
                Some(refined) => return Some(refined.get()),
                None => "must be above 0".to_owned(),
            },
            Ok(v) if least == Least::Zero => match NonNegSubUnits::try_new(v) {
                Some(refined) => return Some(refined.get()),
                None => "must not be negative".to_owned(),
            },
            Ok(v) => return Some(v),
            Err(Refusal::TooLarge) => Refusal::TooLarge.explain(""),
            Err(refusal) => refusal.explain(text),
        };
        self.error(sink, Code::S013, field, || {
            let shown: String = text.chars().take(24).collect();
            format!("{} = {shown} {broken}.", field.path)
        });
        None
    }

    pub(crate) fn optional_length(
        &self,
        sink: &mut Sink,
        key: &str,
        least: Least,
    ) -> Option<Located<i32>> {
        let field = self.get(key)?;
        let value = self.length(sink, &field, least)?;
        Some(Located::new(value, field.node.span, field.path))
    }

    /// One of a fixed set of words.
    pub(crate) fn word<T: Copy>(
        &self,
        sink: &mut Sink,
        field: &Field<'a, 'i>,
        words: &[(&str, T)],
    ) -> Option<T> {
        let text = self.text(sink, field)?;
        let found = words.iter().find(|(w, _)| *w == text).map(|&(_, v)| v);
        if found.is_none() {
            self.error(sink, Code::S013, field, || {
                format!(
                    "{} is {}; it must be one of {}.",
                    field.path,
                    quote(text),
                    list(words.iter().map(|(w, _)| *w))
                )
            });
        }
        found
    }
}

/// The least a length may be.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Least {
    /// Positions and nudges.
    Any,
    /// Room.
    Zero,
    /// The size of a thing.
    Above0,
}

pub(crate) fn kind(value: &DeValue<'_>) -> &'static str {
    match value {
        DeValue::String(_) => "a string",
        DeValue::Integer(_) => "an integer",
        DeValue::Float(_) => "a decimal number",
        DeValue::Boolean(_) => "a boolean",
        DeValue::Datetime(_) => "a date or time",
        DeValue::Array(_) => "an array",
        DeValue::Table(_) => "a table",
    }
}

/// Whether a string is written as a colour value, whole or not.
pub(crate) fn is_value(text: &str) -> bool {
    text.starts_with('#') || text.starts_with("oklch(")
}

/// The message for a name that is not `[a-z][a-z0-9_-]*`.
pub(crate) fn bad_name(path: &str, text: &str) -> String {
    let fixed: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let fixed = fixed.trim_matches('_');
    let suggestion = if Name::new(fixed).is_some() {
        format!("; write `{fixed}`")
    } else {
        String::new()
    };
    format!(
        "{path}: {} is not a valid name (a lowercase letter, then lowercase letters, digits, \
         `_` or `-`){suggestion}.",
        quote(text)
    )
}

/// Words as part of a name: lower case, anything but letters and digits one hyphen, at most 32
/// characters.
pub(crate) fn slug(words: &str) -> String {
    let mut out = String::new();
    for c in words.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let short: String = out.chars().take(32).collect();
    short.trim_end_matches('-').to_owned()
}
