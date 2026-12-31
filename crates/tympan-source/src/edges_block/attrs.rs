//! The `[key = value, ...]` block of an edge line.

use std::num::NonZeroUsize;

use tympan_model::diag::Code;
use tympan_model::figure::{EdgeDecl, JoinStyle, Lane, Port, RouteStyle, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

use super::scan::unquote;
use crate::edges::{parse_lane, parse_port};
use crate::inside::Text;
use crate::sink::{Sink, list, quote};

/// The attributes of a line, as [`EdgeAttrs::set`] reads them.
const ATTRIBUTES: [&str; 18] = [
    "id",
    "color",
    "style",
    "trunk",
    "lane",
    "from_port",
    "to_port",
    "from_head",
    "to_head",
    "from_label",
    "to_label",
    "route",
    "join",
    "quiet",
    "bow",
    "label_at",
    "reveal",
    "wrap",
];

/// What the attributes of a line say of each of its edges.
#[derive(Default)]
pub(super) struct EdgeAttrs {
    id: Option<Located<Name>>,
    color: Option<Located<Name>>,
    style: Option<Located<Name>>,
    from: EndAttrs,
    to: EndAttrs,
    path: PathAttrs,
    quiet: Option<bool>,
    label_at: Option<Located<NonZeroUsize>>,
    reveal: Option<Located<u8>>,
    wrap: Option<Located<bool>>,
}

/// The attributes of one end.
#[derive(Default)]
struct EndAttrs {
    port: Option<Located<Port>>,
    head: Option<Located<Option<HeadKind>>>,
    label: Option<Located<String>>,
}

/// The attributes of the way between the ends.
#[derive(Default)]
struct PathAttrs {
    lane: Option<Located<Lane>>,
    trunk: Option<Located<Name>>,
    route: Option<Located<RouteStyle>>,
    join: Option<Located<JoinStyle>>,
    bow: Option<Located<Side>>,
}

/// Replaces `slot` by what the line says, when it says it.
fn given<T: Clone>(slot: &mut Option<T>, said: &Option<T>) {
    if let Some(v) = said {
        *slot = Some(v.clone());
    }
}

impl EdgeAttrs {
    /// Whether the line names a style.
    pub(super) fn styled(&self) -> bool {
        self.style.is_some()
    }

    pub(super) fn apply(&self, decl: &mut EdgeDecl) {
        given(&mut decl.id, &self.id);
        given(&mut decl.look.color, &self.color);
        given(&mut decl.look.style, &self.style);
        given(&mut decl.routing.lane, &self.path.lane);
        given(&mut decl.routing.trunk, &self.path.trunk);
        given(&mut decl.from_end.port, &self.from.port);
        given(&mut decl.to_end.port, &self.to.port);
        given(&mut decl.from_end.head, &self.from.head);
        given(&mut decl.to_end.head, &self.to.head);
        given(&mut decl.labels.from, &self.from.label);
        given(&mut decl.labels.to, &self.to.label);
        given(&mut decl.routing.style, &self.path.route);
        given(&mut decl.routing.join, &self.path.join);
        if let Some(q) = self.quiet {
            decl.look.quiet = q;
        }
        if let Some(b) = &self.path.bow {
            bow(decl, b);
        }
        given(&mut decl.labels.at, &self.label_at);
        given(&mut decl.reveal, &self.reveal);
        given(&mut decl.labels.wrap, &self.wrap);
    }
}

/// `bow` puts both ends on one side, unless a port is named.
fn bow(decl: &mut EdgeDecl, b: &Located<Side>) {
    if decl.from_end.port.is_some() || decl.to_end.port.is_some() {
        return;
    }
    let side_str = match b.value {
        Side::N => "n",
        Side::E => "e",
        Side::S => "s",
        Side::W => "w",
    };
    if let Some(port) = parse_port(side_str) {
        decl.from_end.port = Some(Located::new(port, b.span, b.path.clone()));
        decl.to_end.port = Some(Located::new(port, b.span, b.path.clone()));
    }
}

/// The entries of the block, split at the commas outside quotes, each with where it starts.
fn entries(raw: &str, base: usize) -> Vec<(&str, usize)> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            parts.push((&raw[start..i], base.saturating_add(start)));
            start = i.saturating_add(1);
        }
    }
    if start < raw.len() {
        parts.push((&raw[start..], base.saturating_add(start)));
    }
    parts
}

pub(super) fn parse(
    sink: &mut Sink,
    text: &Text,
    path: &str,
    raw: &str,
    base: usize,
    attrs: &mut EdgeAttrs,
) {
    for (entry, entry_base) in entries(raw, base) {
        let lead = entry.len().saturating_sub(entry.trim_start().len());
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let span = text.span(
            entry_base.saturating_add(lead),
            entry_base
                .saturating_add(lead)
                .saturating_add(trimmed.len()),
        );
        let Some((k_raw, v_raw)) = trimmed.split_once('=') else {
            sink.error(Code::S013, None, Some(path), span, || {
                format!(
                    "Expected `key = value` in edge attributes, found {}.",
                    quote(trimmed)
                )
            });
            continue;
        };
        let key = k_raw.trim();
        let val_trimmed = v_raw.trim();
        let val_str = unquote(val_trimmed).unwrap_or_else(|| val_trimmed.to_owned());
        let p = format!("{path}.{key}");
        let entry = Entry {
            span,
            path: p,
            value: val_str,
        };
        attrs.set(sink, key, entry);
    }
}

/// One `key = value` of the block: its unquoted value and where findings of it go.
struct Entry {
    span: Span,
    path: String,
    value: String,
}

impl Entry {
    /// Puts what was read in `slot`, or reports that the value is none.
    fn put<T>(
        self,
        sink: &mut Sink,
        slot: &mut Option<Located<T>>,
        read: Option<T>,
        code: Code,
        refusal: impl FnOnce(&str) -> String,
    ) {
        match read {
            Some(value) => *slot = Some(Located::new(value, self.span, self.path)),
            None => sink.error(code, None, Some(&self.path), self.span, || {
                refusal(&quote(&self.value))
            }),
        }
    }

    fn name(self, sink: &mut Sink, slot: &mut Option<Located<Name>>, what: &str) {
        let read = Name::new(&self.value);
        self.put(sink, slot, read, Code::S005, |found| {
            format!("Invalid {what} {found}.")
        });
    }

    fn port(self, sink: &mut Sink, slot: &mut Option<Located<Port>>, key: &str) {
        let read = parse_port(&self.value);
        self.put(sink, slot, read, Code::S014, |found| {
            format!("Invalid {key} {found}.")
        });
    }

    fn head(self, sink: &mut Sink, slot: &mut Option<Located<Option<HeadKind>>>, key: &str) {
        let read = parse_head(&self.value);
        self.put(sink, slot, read, Code::S013, |found| {
            format!("Invalid {key} {found}.")
        });
    }

    /// `true` or `false`.
    fn flag(&self) -> Option<bool> {
        match self.value.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }
}

impl EdgeAttrs {
    fn set(&mut self, sink: &mut Sink, key: &str, entry: Entry) {
        match key {
            "id" => entry.name(sink, &mut self.id, "edge id"),
            "color" => entry.name(sink, &mut self.color, "colour name"),
            "style" => entry.name(sink, &mut self.style, "edge style"),
            "trunk" => entry.name(sink, &mut self.path.trunk, "trunk name"),
            "lane" => {
                let read = parse_lane(&entry.value);
                entry.put(sink, &mut self.path.lane, read, Code::S014, |found| {
                    format!("Invalid lane {found}.")
                });
            }
            "from_port" => entry.port(sink, &mut self.from.port, key),
            "to_port" => entry.port(sink, &mut self.to.port, key),
            "from_head" => entry.head(sink, &mut self.from.head, key),
            "to_head" => entry.head(sink, &mut self.to.head, key),
            "from_label" => {
                self.from.label = Some(Located::new(entry.value, entry.span, entry.path));
            }
            "to_label" => {
                self.to.label = Some(Located::new(entry.value, entry.span, entry.path));
            }
            "route" => {
                let read = match entry.value.as_str() {
                    "ortho" => Some(RouteStyle::Ortho),
                    "curve" => Some(RouteStyle::Curve),
                    "direct" => Some(RouteStyle::Direct),
                    _ => None,
                };
                entry.put(sink, &mut self.path.route, read, Code::S013, |found| {
                    format!("Invalid route {found}: write \"ortho\", \"curve\" or \"direct\".")
                });
            }
            "join" => {
                let read = match entry.value.as_str() {
                    "separate" => Some(JoinStyle::Separate),
                    "trunk" => Some(JoinStyle::Trunk),
                    "whisker" => Some(JoinStyle::Whisker),
                    _ => None,
                };
                entry.put(sink, &mut self.path.join, read, Code::S013, |found| {
                    format!("Invalid join {found}: write \"separate\", \"trunk\" or \"whisker\".")
                });
            }
            "quiet" => match entry.flag() {
                Some(quiet) => self.quiet = Some(quiet),
                None => sink.error(Code::S013, None, Some(&entry.path), entry.span, || {
                    format!(
                        "Invalid quiet {}: write true or false.",
                        quote(&entry.value)
                    )
                }),
            },
            "bow" => {
                let read = match entry.value.as_str() {
                    "n" => Some(Side::N),
                    "e" => Some(Side::E),
                    "s" => Some(Side::S),
                    "w" => Some(Side::W),
                    _ => None,
                };
                entry.put(sink, &mut self.path.bow, read, Code::S013, |found| {
                    format!("Invalid bow {found}: write \"n\", \"e\", \"s\" or \"w\".")
                });
            }
            "label_at" => {
                let read = entry.value.parse::<NonZeroUsize>().ok();
                entry.put(sink, &mut self.label_at, read, Code::S013, |found| {
                    format!("Invalid label_at {found}: write a positive integer.")
                });
            }
            "reveal" => {
                let read = entry.value.parse::<u8>().ok().filter(|&n| n >= 1);
                entry.put(sink, &mut self.reveal, read, Code::S013, |found| {
                    format!("Invalid reveal {found}: write a positive integer.")
                });
            }
            "wrap" => {
                let read = entry.flag();
                entry.put(sink, &mut self.wrap, read, Code::S004, |found| {
                    format!("Invalid wrap {found}: write true or false.")
                });
            }
            _ => sink.error(Code::S003, None, Some(&entry.path), entry.span, || {
                format!(
                    "Unknown edge attribute {}. Valid keys: {}.",
                    quote(key),
                    list(ATTRIBUTES)
                )
            }),
        }
    }
}

fn parse_head(text: &str) -> Option<Option<HeadKind>> {
    if text == "none" {
        return Some(None);
    }
    HeadKind::from_name(text).map(Some)
}
