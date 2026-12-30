//! `[figure]`, `[box.<id>]` and the grid keys they share.

mod declared;
mod grid;
mod overlay;
mod target;
mod words;

use std::collections::BTreeSet;

use tympan_model::figure::{EdgeColor, FlowDir};
use tympan_model::pack::ImportSpec;
use tympan_model::span::Located;

pub(crate) use self::declared::declared;
pub(crate) use self::grid::{grid, located_point, point};
pub(crate) use self::overlay::{callout_decl, zone_decl};
pub(crate) use self::target::{target, target_preset};
pub(crate) use self::words::{shape, surface_word};

use crate::read::Table;
use crate::sink::Sink;

const GRID_KEYS: [&str; 7] = [
    "areas",
    "columns",
    "rows",
    "gap",
    "column_gap",
    "row_gap",
    "padding",
];
const FIGURE_KEYS: [&str; 12] = [
    "title",
    "subtitle",
    "alt",
    "kit",
    "theme",
    "target",
    "math",
    "edge_color",
    "wrap",
    "flow",
    "imports",
    "edges",
];
const BOX_KEYS: [&str; 32] = [
    "label",
    "table",
    "slots",
    "note",
    "symbol",
    "color",
    "style",
    "shape",
    "border",
    "role",
    "surface",
    "accent",
    "footer",
    "copies",
    "kind",
    "use",
    "component",
    "params",
    "text",
    "width",
    "height",
    "min_width",
    "min_height",
    "align",
    "align_with",
    "offset",
    "reveal",
    "wrap",
    "rank",
    "holds",
    "heading",
    "heading_mode",
];

/// What reading the grids needs besides the table.
pub(crate) struct Grids<'s> {
    pub(crate) source: &'s str,
    /// Cells left of the figure's budget.
    pub(crate) budget: usize,
    /// Box ids that are not names, already reported.
    pub(crate) bad: BTreeSet<String>,
}

pub(crate) fn figure_keys() -> Vec<&'static str> {
    FIGURE_KEYS.iter().chain(&GRID_KEYS).copied().collect()
}

/// `[figure].flow`: `"right"` (default) or `"down"` (`#42`).
pub(crate) fn flow_dir(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<FlowDir>> {
    let field = table.get("flow")?;
    let words = [("right", FlowDir::Right), ("down", FlowDir::Down)];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

/// `[figure].edge_color`: `"neutral"` (default), `"target"`, or `"source"`.
pub(crate) fn edge_color(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<EdgeColor>> {
    let field = table.get("edge_color")?;
    let words = [
        ("neutral", EdgeColor::Neutral),
        ("target", EdgeColor::Target),
        ("source", EdgeColor::Source),
    ];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

/// Parses `[figure].imports`: array of strings or `{ path = "...", sha256 = "..." }` tables.
pub(crate) fn imports(sink: &mut Sink, table: &Table<'_, '_>) -> Vec<ImportSpec> {
    let Some(field) = table.get("imports") else {
        return Vec::new();
    };
    let Some(elements) = table.array(
        sink,
        &field,
        "an array of pack paths or { path, sha256 } tables",
    ) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for el in elements {
        if let Some(s) = el.node.value.as_str() {
            out.push(ImportSpec {
                path: Located::new(s.to_owned(), el.node.span, el.path.clone()),
                sha256: None,
            });
        } else if let Some(tbl) = el.node.value.as_table() {
            let inner = Table::new(tbl, el.path.clone(), None, el.node.span);
            inner.known_keys(sink, &["path", "sha256"], |_, _| None);
            if let Some(p) = inner.require(sink, "path", "the relative pack path")
                && let Some(s) = inner.text(sink, &p)
            {
                let sha = inner.string(sink, "sha256");
                out.push(ImportSpec {
                    path: Located::new(s.to_owned(), p.node.span, p.path),
                    sha256: sha,
                });
            }
        } else {
            table.wrong_type(sink, &el, "a pack path string or { path, sha256 } table");
        }
    }
    out
}
