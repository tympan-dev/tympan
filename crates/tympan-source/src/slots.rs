//! Span-tracked `slots = '''...'''` compartment card grammar ([Surface v2 RFC], #88).
//!
//! Each non-empty line in `slots` is one of:
//! - `---` (horizontal divider rule)
//! - `...` or `... N more` (omission row)
//! - `[id:] "label" [meta = "...", color = "...", surface = "tint"|"solid"|"wash"|"card"]`
//!
//! Named slots (`id:`) expose `box.id` row-level ports on the left and right edges of the card.

use std::collections::BTreeSet;

use tympan_model::diag::Code;
use tympan_model::figure::{SlotRow, SlotsCard, Surface};
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

use crate::inside::Text;
use crate::sink::{Sink, list, quote};

/// Parses a box's `slots = '''...'''` string into a [`SlotsCard`].
pub(crate) fn parse_slots(
    sink: &mut Sink,
    source: &str,
    whole: Span,
    box_id: &str,
    path: &str,
) -> Option<SlotsCard> {
    let text = Text::of(source, whole);
    let mut rows = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut offset = 0usize;

    for raw_line in text.meant.split('\n') {
        let line_len = raw_line.len();
        let line_start = offset;
        offset = offset.saturating_add(line_len).saturating_add(1);
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lead = raw_line.len().saturating_sub(raw_line.trim_start().len());
        let start = line_start.saturating_add(lead);
        let span = text.span(start, start.saturating_add(trimmed.len()));

        if trimmed == "---" {
            rows.push(Located::new(SlotRow::Divider, span, path.to_owned()));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("...") {
            let note = rest.trim();
            let label = if note.is_empty() {
                "…".to_owned()
            } else {
                format!("… {note}")
            };
            rows.push(Located::new(
                SlotRow::Ellipsis(Located::new(label, span, path.to_owned())),
                span,
                path.to_owned(),
            ));
            continue;
        }

        // Split optional trailing `[meta = ..., color = ..., surface = ...]`.
        let (body, attrs_str) = split_slot_attrs(trimmed);
        let mut meta = None;
        let mut color = None;
        let mut surface = None;
        if let Some((attrs_offset, raw_attrs)) = attrs_str {
            parse_slot_attrs(
                sink,
                &text,
                start.saturating_add(attrs_offset),
                box_id,
                path,
                span,
                raw_attrs,
                &mut meta,
                &mut color,
                &mut surface,
            );
        }

        // Optional `id:` prefix before label (only when colon precedes quotes and prefix is a valid Name).
        let (id, label_offset, label_raw) = split_slot_id(body);
        if let Some(slot_id) = &id {
            if Name::new(slot_id).is_none() {
                sink.error(Code::S005, Some(box_id), Some(path), span, || {
                    format!("Slot id {} is not a valid identifier.", quote(slot_id))
                });
                continue;
            }
            if !seen_ids.insert(slot_id.clone()) {
                sink.error(Code::S011, Some(box_id), Some(path), span, || {
                    format!("Box '{box_id}' declares slot '{slot_id}' more than once.")
                });
                continue;
            }
        }
        let label_lead = label_raw.len().saturating_sub(label_raw.trim_start().len());
        let label_trimmed = label_raw.trim();
        let label_from = start
            .saturating_add(label_offset)
            .saturating_add(label_lead);
        let label_span = text.span(label_from, label_from.saturating_add(label_trimmed.len()));
        let label_val = unquote_slot(label_trimmed).unwrap_or_else(|| label_trimmed.to_owned());
        rows.push(Located::new(
            SlotRow::Item {
                id,
                label: Located::new(label_val, label_span, path.to_owned()),
                meta,
                color,
                surface,
            },
            span,
            path.to_owned(),
        ));
    }

    if rows.is_empty() {
        sink.error(Code::S013, Some(box_id), Some(path), whole, || {
            format!("{path} must declare at least one slot row.")
        });
        return None;
    }

    Some(SlotsCard { span: whole, rows })
}

fn split_slot_attrs(line: &str) -> (&str, Option<(usize, &str)>) {
    let trimmed = line.trim_end();
    if !trimmed.ends_with(']') {
        return (trimmed, None);
    }
    let mut in_quotes = false;
    let mut escaped = false;
    let mut open = None;
    for (i, ch) in trimmed.char_indices() {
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
        } else if ch == '[' && !in_quotes {
            open = Some(i);
        }
    }
    match open {
        Some(pos) => {
            let start = pos.saturating_add(1);
            let end = trimmed.len().saturating_sub(1);
            (
                trimmed.get(..pos).unwrap_or_default().trim_end(),
                trimmed.get(start..end).map(|inner| (start, inner)),
            )
        }
        None => (trimmed, None),
    }
}

fn split_slot_id(body: &str) -> (Option<String>, usize, &str) {
    if body.starts_with('"') {
        return (None, 0, body);
    }
    if let Some((prefix, rest)) = body.split_once(':') {
        let p = prefix.trim();
        if !p.is_empty() && !p.contains(char::is_whitespace) {
            return (Some(p.to_owned()), prefix.len().saturating_add(1), rest);
        }
    }
    (None, 0, body)
}

fn unquote_slot(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return None,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

#[expect(clippy::too_many_arguments, reason = "slot attribute parser")]
fn parse_slot_attrs(
    sink: &mut Sink,
    text: &Text,
    raw_offset: usize,
    box_id: &str,
    path: &str,
    span: Span,
    raw: &str,
    meta: &mut Option<Located<String>>,
    color: &mut Option<Name>,
    surface: &mut Option<Surface>,
) {
    let mut start = 0usize;
    let mut in_quotes = false;
    let mut escaped = false;
    let mut pieces = Vec::new();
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
            if let Some(piece) = raw.get(start..i) {
                pieces.push((start, piece));
            }
            start = i.saturating_add(1);
        }
    }
    if start < raw.len()
        && let Some(piece) = raw.get(start..)
    {
        pieces.push((start, piece));
    }
    for (piece_offset, piece) in pieces {
        let lead = piece.len().saturating_sub(piece.trim_start().len());
        let trimmed = piece.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            sink.error(Code::S013, Some(box_id), Some(path), span, || {
                format!(
                    "Expected `key = value` in slot attributes, found {}.",
                    quote(trimmed)
                )
            });
            continue;
        };
        let key = k.trim();
        let val_lead = v.len().saturating_sub(v.trim_start().len());
        let val_raw = v.trim();
        let val_from = raw_offset
            .saturating_add(piece_offset)
            .saturating_add(lead)
            .saturating_add(k.len())
            .saturating_add(1)
            .saturating_add(val_lead);
        let val_span = text.span(val_from, val_from.saturating_add(val_raw.len()));
        let val = unquote_slot(val_raw).unwrap_or_else(|| val_raw.to_owned());
        match key {
            "meta" | "badge" => *meta = Some(Located::new(val, val_span, path.to_owned())),
            "color" => match Name::new(&val) {
                Some(n) => *color = Some(n),
                None => sink.error(Code::S005, Some(box_id), Some(path), span, || {
                    format!("Invalid slot colour {}.", quote(&val))
                }),
            },
            "surface" => match val.as_str() {
                "card" => *surface = Some(Surface::Card),
                "tint" => *surface = Some(Surface::Tint),
                "solid" => *surface = Some(Surface::Solid),
                "wash" => *surface = Some(Surface::Wash),
                "none" => *surface = Some(Surface::None),
                _ => sink.error(Code::S013, Some(box_id), Some(path), span, || {
                    format!(
                        "Invalid slot surface {}: write \"card\", \"tint\", \"solid\", \"wash\" or \"none\".",
                        quote(&val)
                    )
                }),
            },
            _ => sink.error(Code::S003, Some(box_id), Some(path), span, || {
                format!(
                    "Unknown slot attribute {}. Valid keys: {}.",
                    quote(key),
                    list(["meta", "badge", "color", "surface"])
                )
            }),
        }
    }
}
