//! `[[key]]` checking (`A002`) and tried removal fixes ([neutral lines and a key RFC]).
//!
//! Every `[[key]]` entry is checked against the figure's drawn boxes and edges:
//! - an entry with `style` matches drawn edges (matching its style, and its `color` if stated);
//! - any other entry (`border`, `shape`, or `color` without `style`) matches drawn boxes
//!   (excluding `shape = "text"`, which draws no box).
//!
//! An entry that matches nothing is refused with `A002` (`unused-key`, exit 1), and removing that
//! `[[key]]` table is offered as a tried fix.
//!
//! [neutral lines and a key RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-neutral-lines-and-a-key.md

use std::collections::BTreeMap;

use tympan_model::diag::{Code, Diagnostic, Edit, EditOp, Fix, Severity};
use tympan_model::figure::{BoxDecl, EdgeColor, EdgeDecl, Figure, KeyDecl};
use tympan_model::id::{ItemRef, KeyPart};
use tympan_model::kit::{ColorRole, Kit};
use tympan_model::outline::BoxShape;
use tympan_model::span::{LineIndex, Span};

use crate::fixes::{self, Pipeline};

/// The shape of a box as drawn.
pub(crate) fn box_shape(kit: &Kit, decl: &BoxDecl) -> BoxShape {
    if decl.inside.container.is_some() || decl.inside.table.is_some() {
        return BoxShape::Rectangle;
    }
    decl.look
        .style
        .as_ref()
        .and_then(|name| kit.box_style(name.value.as_str()))
        .map_or(BoxShape::Rectangle, |style| style.shape)
}

/// The colour of a box as drawn, and whether it has its own colour (rather than a container's
/// quiet default panel tint).
pub(crate) fn box_color(kit: &Kit, decl: &BoxDecl) -> (ColorRole, bool) {
    if let Some(name) = &decl.look.color
        && let Some(&role) = kit.palette.colors.get(&name.value)
    {
        return (role, true);
    }
    let style = decl
        .look
        .style
        .as_ref()
        .and_then(|name| kit.box_style(name.value.as_str()))
        .unwrap_or_else(|| {
            if decl.inside.container.is_some() {
                &kit.boxes.container
            } else if decl.inside.table.is_some() {
                kit.table_box()
            } else {
                &kit.boxes.plain
            }
        });
    match style.color {
        Some(role) => (role, decl.inside.container.is_none()),
        None => (kit.palette.neutral, false),
    }
}

/// The colour of an edge as drawn.
pub(crate) fn edge_color(figure: &Figure, kit: &Kit, decl: &EdgeDecl) -> ColorRole {
    if let Some(name) = &decl.look.color
        && let Some(&role) = kit.palette.colors.get(&name.value)
    {
        return role;
    }
    let mode = figure
        .style
        .edge_color
        .as_ref()
        .map_or(EdgeColor::Neutral, |c| c.value);
    let end = match mode {
        EdgeColor::Neutral => return kit.palette.neutral,
        EdgeColor::Target => &decl.to.value,
        EdgeColor::Source => &decl.from.value,
    };
    figure.box_named(end).map_or(kit.palette.neutral, |b| {
        let (role, own) = box_color(kit, b);
        if own { role } else { kit.palette.neutral }
    })
}

fn edge_style_matches(decl: &EdgeDecl, wanted: &str) -> bool {
    match &decl.look.style {
        None => matches!(wanted, "solid" | "default"),
        Some(name) if wanted == "solid" => matches!(name.value.as_str(), "default" | "solid"),
        Some(name) => name.value.as_str() == wanted,
    }
}

fn matches_edge(figure: &Figure, kit: &Kit, key: &KeyDecl, edge: &EdgeDecl) -> bool {
    let Some(style) = &key.style else {
        return false;
    };
    if !edge_style_matches(edge, style.value.as_str()) {
        return false;
    }
    if let Some(color) = &key.color {
        let Some(&wanted) = kit.palette.colors.get(&color.value) else {
            return false;
        };
        if edge_color(figure, kit, edge) != wanted {
            return false;
        }
    }
    true
}

fn matches_box(kit: &Kit, key: &KeyDecl, decl: &BoxDecl) -> bool {
    if decl.is_chart
        || decl.is_key
        || decl.inside.kind == tympan_model::figure::BoxContentKind::Ellipsis
    {
        return false;
    }
    let shape = box_shape(kit, decl);
    if shape == BoxShape::Text {
        return false;
    }
    if let Some(wanted) = &key.shape
        && shape != wanted.value
    {
        return false;
    }
    if let Some(wanted) = &key.border
        && decl.look.border.as_ref().map(|b| b.value.as_str()) != Some(wanted.value.as_str())
    {
        return false;
    }
    if let Some(wanted) = &key.role
        && decl.look.role.as_ref().map(|r| r.value) != Some(wanted.value)
    {
        return false;
    }
    if let Some(wanted) = &key.surface
        && decl.look.surface.as_ref().map(|s| s.value) != Some(wanted.value)
    {
        return false;
    }
    if let Some(color) = &key.color {
        let Some(&wanted) = kit.palette.colors.get(&color.value) else {
            return false;
        };
        if box_color(kit, decl).0 != wanted {
            return false;
        }
    }
    true
}

fn matches_zone(kit: &Kit, key: &KeyDecl, zone: &tympan_model::figure::ZoneDecl) -> bool {
    if key.shape.is_some() || key.role.is_some() {
        return false;
    }
    if let Some(wanted) = &key.border
        && zone.border.as_ref().map(|b| b.value.as_str()) != Some(wanted.value.as_str())
    {
        return false;
    }
    if let Some(wanted) = &key.surface
        && zone
            .surface
            .as_ref()
            .map_or(tympan_model::figure::Surface::Wash, |s| s.value)
            != wanted.value
    {
        return false;
    }
    if let Some(color) = &key.color {
        let Some(&wanted) = kit.palette.colors.get(&color.value) else {
            return false;
        };
        let zc = zone
            .color
            .as_ref()
            .and_then(|c| kit.palette.colors.get(&c.value).copied())
            .unwrap_or(kit.palette.neutral);
        if zc != wanted {
            return false;
        }
    }
    true
}

fn describe(key: &KeyDecl) -> String {
    let mut parts = Vec::new();
    if let Some(color) = &key.color {
        parts.push(format!("color = \"{}\"", color.value));
    }
    if let Some(style) = &key.style {
        parts.push(format!("style = \"{}\"", style.value));
    }
    if let Some(border) = &key.border {
        parts.push(format!("border = \"{}\"", border.value));
    }
    if let Some(shape) = &key.shape {
        parts.push(format!("shape = \"{}\"", shape.value.name()));
    }
    parts.join(", ")
}

/// `A002` for every `[[key]]` entry that matches no drawn box or edge.
pub(crate) fn findings(figure: &Figure, kit: &Kit) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for (n, decl) in figure.decor.key.iter().enumerate() {
        let used = if decl.style.is_some() {
            figure
                .edges
                .iter()
                .any(|edge| matches_edge(figure, kit, decl, edge))
        } else {
            figure.boxes.iter().any(|b| matches_box(kit, decl, b))
                || figure
                    .decor
                    .zones
                    .iter()
                    .any(|z| matches_zone(kit, decl, z))
        };
        if used {
            continue;
        }
        let kind = if decl.style.is_some() { "edge" } else { "box" };
        let criteria = describe(decl);
        let label = &decl.label.value;
        let message = format!(
            "The key entry key[{n}] (\"{label}\") matches no drawn {kind} ({criteria}). Remove \
             it, or match a {kind} the figure draws."
        );
        let mut diagnostic = Diagnostic::new(Code::A002, message);
        let item = ItemRef::Key(n, KeyPart::Swatch);
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &format!("key[{n}]"), decl.span));
        found.push(diagnostic);
    }
    found
}

/// Computes the byte span to remove for a `[[key]]` table (or inline entry in `key = [...]`).
fn removal_span(source: &str, span: Span) -> Span {
    let raw = source.get(span.start()..span.end()).unwrap_or_default();
    if raw.trim_start().starts_with('{') {
        // Inline table inside `key = [ { ... }, { ... } ]`.
        let after = source.get(span.end()..).unwrap_or_default();
        let after_ws = after.len().saturating_sub(after.trim_start().len());
        if after.get(after_ws..).is_some_and(|s| s.starts_with(',')) {
            let past_comma = span.end().saturating_add(after_ws).saturating_add(1);
            let rest = source.get(past_comma..).unwrap_or_default();
            let space = rest
                .len()
                .saturating_sub(rest.trim_start_matches(' ').len());
            return Span::new(span.start(), past_comma.saturating_add(space));
        }
        let before = source.get(..span.start()).unwrap_or_default();
        let trimmed = before.trim_end();
        if let Some(head) = trimmed.strip_suffix(',') {
            return Span::new(head.len(), span.end());
        }
        // Sole element in `key = [{ ... }]`: take the whole `key = [...]` line if clean.
        if let Some(open) = trimmed.strip_suffix('[')
            && let Some(eq) = open.trim_end().strip_suffix('=')
            && eq.trim_end().ends_with("key")
            && let Some(close_rel) = after.find(']')
        {
            let line_start = eq.rfind('\n').map_or(0, |i| i.saturating_add(1));
            let after_close = span.end().saturating_add(close_rel).saturating_add(1);
            let tail = source.get(after_close..).unwrap_or_default();
            let line_end = tail.find('\n').map_or(tail.len(), |i| i.saturating_add(1));
            if tail.get(..line_end).is_some_and(|t| t.trim().is_empty()) {
                return Span::new(line_start, after_close.saturating_add(line_end));
            }
        }
        return span;
    }
    // Standard `[[key]]` table block: also consume a trailing newline if present.
    let mut start = span.start();
    let mut end = span.end();
    if let Some(rest) = source.get(end..) {
        if rest.starts_with("\r\n") {
            end = end.saturating_add(2);
        } else if rest.starts_with('\n') {
            end = end.saturating_add(1);
        }
    }
    // Consume one preceding blank line if the block was separated from what came before.
    if let Some(before) = source.get(..start) {
        if before.ends_with("\r\n\r\n") {
            start = start.saturating_sub(2);
        } else if before.ends_with("\n\n") {
            start = start.saturating_sub(1);
        }
    }
    Span::new(start, end)
}

/// Offers removing each unused `[[key]]` entry (`A002`) as a tried fix.
pub(crate) fn offer_removals(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    found: &mut [Diagnostic],
) {
    if !found.iter().any(|d| d.code() == Code::A002) {
        return;
    }
    let lines = LineIndex::new(source);
    let mut before: BTreeMap<fixes::Key, usize> = BTreeMap::new();
    for d in found.iter().filter(|d| d.severity() == Severity::Error) {
        let count = before.entry(fixes::key(d)).or_default();
        *count = count.saturating_add(1);
    }
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::A002) {
        if !diagnostic.fixes.is_empty() {
            continue;
        }
        let Some(path) = diagnostic
            .subjects
            .first()
            .and_then(|s| s.path.as_deref())
            .map(str::to_owned)
        else {
            continue;
        };
        let Some(index) = path
            .strip_prefix("key[")
            .and_then(|s| s.strip_suffix(']'))
            .and_then(|s| s.parse::<usize>().ok())
        else {
            continue;
        };
        let Some(decl) = figure.decor.key.get(index) else {
            continue;
        };
        let span = removal_span(source, decl.span);
        let edit = Edit {
            path: path.clone(),
            op: EditOp::Remove,
            old: source
                .get(decl.span.start()..decl.span.end())
                .map(str::to_owned),
            value: None,
            line: lines.position(decl.span.start()).line,
            span,
            text: String::new(),
            file: None,
        };
        let edits = vec![edit];
        let Some(edited) = fixes::apply(source, &edits) else {
            continue;
        };
        let ran = pipeline(edited.as_bytes());
        let mut after: BTreeMap<fixes::Key, usize> = BTreeMap::new();
        for d in ran.found.iter().filter(|d| d.severity() == Severity::Error) {
            let count = after.entry(fixes::key(d)).or_default();
            *count = count.saturating_add(1);
        }
        // Removing key[index] shifts later key[k] indices down by 1, so check total A002 count
        // dropped by at least 1 and no non-A002 error increased.
        let a002_before: usize = before
            .iter()
            .filter(|((code, _), _)| *code == Code::A002)
            .map(|(_, &n)| n)
            .sum();
        let a002_after: usize = after
            .iter()
            .filter(|((code, _), _)| *code == Code::A002)
            .map(|(_, &n)| n)
            .sum();
        let no_new_other = after
            .iter()
            .filter(|((code, _), _)| *code != Code::A002)
            .all(|(k, n)| before.get(k).is_some_and(|had| n <= had));
        if a002_after < a002_before && no_new_other {
            let total_errors: usize = after.values().sum();
            let title = format!("Remove unused {path}");
            diagnostic
                .fixes
                .push(Fix::tried(title, edits, total_errors, ran.canvas));
        }
    }
}
