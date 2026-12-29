//! `[figure]`, `[box.<id>]` and the grid keys they share.

use std::collections::{BTreeMap, BTreeSet};
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::pack::{ImportSpec, PresetDecl, PresetValue, ShapeTemplate};

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::figure::{
    Align, AlignWith, Alignment, BoxContentKind, BoxDecl, BoxRole, CalloutDecl, Container,
    EdgeColor, FlowDir, Grid, Heading, HeadingMode, PrintTarget, RankHint, ScreenTarget, Side,
    Surface, Target, TrackSpec, ZoneDecl,
};
use tympan_model::geom::{Insets, Point};
use tympan_model::id::Name;
use tympan_model::span::Located;
use tympan_model::table::Table as Rows;

use crate::areas::{self, Picture};
use crate::read::{Field, Least, Table};
use crate::rows;
use crate::sink::{Sink, plural, quote};
use crate::slots;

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

/// Expands a track list, a single size for all gaps, or nothing.
fn tracks(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    count: Option<usize>,
    between: bool,
) -> Option<Vec<Located<TrackSpec>>> {
    let field = table.get(key)?;
    let expected = "an array with one entry per track, each \"fit\" or a size";
    let elements = table.array(sink, &field, expected)?;
    let list: Vec<_> = elements
        .iter()
        .map(|element| track(sink, table, element))
        .collect();
    let count = count?;
    if list.len() != count {
        table.error(sink, Code::S013, &field, || {
            let what = if between { "gap" } else { "track" };
            let dimension = if key.starts_with("column") {
                ("column", "columns")
            } else {
                ("row", "rows")
            };
            let grid = if between {
                count.saturating_add(1)
            } else {
                count
            };
            format!(
                "{} has {} but the grid has {}, so it needs {count}, one per {what}.",
                field.path,
                plural(list.len(), "entry", "entries"),
                plural(grid, dimension.0, dimension.1),
            )
        });
        return None;
    }
    list.into_iter().collect()
}

fn track(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
) -> Option<Located<TrackSpec>> {
    let spec = match field.node.value {
        DeValue::String(text) if text.as_ref() == "fit" => TrackSpec::Fit,
        DeValue::String(text) => {
            table.error(sink, Code::S013, field, || {
                format!(
                    "{} is {}; it must be \"fit\" or a size.",
                    field.path,
                    quote(text)
                )
            });
            return None;
        }
        DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_)
        | DeValue::Table(_) => TrackSpec::Fixed(table.length(sink, field, Least::Zero)?),
    };
    Some(Located::new(spec, field.node.span, field.path.clone()))
}

/// A number for all four sides, `[vertical, horizontal]` or `[top, right, bottom, left]`.
fn padding(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<Insets>> {
    let field = table.get("padding")?;
    let expected = "a size, [vertical, horizontal] or [top, right, bottom, left]";
    let sides: Vec<i32> = if field.node.value.as_array().is_some() {
        let elements = table.array(sink, &field, expected)?;
        let sides: Vec<_> = elements
            .iter()
            .map(|e| table.length(sink, e, Least::Zero))
            .collect();
        sides.into_iter().collect::<Option<_>>()?
    } else {
        vec![table.length(sink, &field, Least::Zero)?]
    };
    let insets = match *sides.as_slice() {
        [all] => [all; 4],
        [v, h] => [v, h, v, h],
        [top, right, bottom, left] => [top, right, bottom, left],
        _ => {
            table.error(sink, Code::S013, &field, || {
                format!(
                    "{} has {} entries; it must be {expected}.",
                    field.path,
                    sides.len()
                )
            });
            return None;
        }
    };
    let [top, right, bottom, left] = insets;
    let insets = Insets {
        top,
        right,
        bottom,
        left,
    };
    Some(Located::new(insets, field.node.span, field.path))
}

/// `column_gap` or `row_gap`: one size, one entry per gap, or else what `gap` says. `count` is
/// the number of tracks, one more than of gaps.
fn gaps(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    both: Option<&Located<TrackSpec>>,
    count: Option<usize>,
) -> Option<Vec<Located<TrackSpec>>> {
    let count = count.map(|n| n.saturating_sub(1));
    let one = match table.get(key) {
        Some(field) if field.node.value.as_array().is_some() => {
            return tracks(sink, table, key, count, true);
        }
        Some(field) => track(sink, table, &field),
        None => both.cloned(),
    };
    Some(vec![one?; count?])
}

/// The grid keys of a table whose `areas` has been read.
pub(crate) fn grid(sink: &mut Sink, table: &Table<'_, '_>, picture: &Picture) -> Grid {
    let mut grid = Grid::new(picture.areas.clone());
    let size = picture.size;
    grid.columns = tracks(sink, table, "columns", size.map(|s| s.0), false);
    grid.rows = tracks(sink, table, "rows", size.map(|s| s.1), false);
    // `gap` is one size for every gap of both kinds; `column_gap` and `row_gap` override it.
    let both = table.get("gap").and_then(|field| {
        if field.node.value.as_array().is_some() {
            table.error(sink, Code::S013, &field, || {
                format!(
                    "{} takes one size for every gap; for one entry per gap use `column_gap` \
                     or `row_gap`.",
                    field.path
                )
            });
            return None;
        }
        track(sink, table, &field)
    });
    grid.column_gaps = gaps(sink, table, "column_gap", both.as_ref(), size.map(|s| s.0));
    grid.row_gaps = gaps(sink, table, "row_gap", both.as_ref(), size.map(|s| s.1));
    if both.is_some()
        && table.get("column_gap").is_some()
        && table.get("row_gap").is_some()
        && let Some(field) = table.get("gap")
    {
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} has no effect because `column_gap` and `row_gap` are both set; remove it.",
                field.path
            )
        });
    }
    grid.padding = padding(sink, table);
    grid
}

/// `[x, y]`.
pub(crate) fn point(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
) -> Option<Point> {
    let expected = "a pair of numbers [x, y]";
    let elements = table.array(sink, field, expected)?;
    let [x, y] = elements.as_slice() else {
        table.error(sink, Code::S013, field, || {
            format!(
                "{} has {} entries; it must be {expected}.",
                field.path,
                elements.len()
            )
        });
        return None;
    };
    let x = table.length(sink, x, Least::Any);
    let y = table.length(sink, y, Least::Any);
    Some(Point { x: x?, y: y? })
}

pub(crate) fn located_point(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Point>> {
    let field = table.get(key)?;
    let value = point(sink, table, &field)?;
    Some(Located::new(value, field.node.span, field.path))
}

/// `shape` names a built-in shape OR a declarative parametric shape from an imported pack.
pub(crate) fn shape(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    decl: &mut BoxDecl,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) {
    let Some(name) = table.optional_name(sink, "shape") else {
        return;
    };
    let Some(field) = table.get("shape") else {
        return;
    };
    let value = name.value.as_str();
    if custom_shapes.contains_key(&name.value) {
        decl.custom_shape = Some(name);
        return;
    }
    if BoxShape::from_name(value).is_none() {
        let names: Vec<&str> = BoxShape::names().collect();
        table.error(sink, Code::S013, &field, || {
            let meant = BoxShape::meant_by(value).map_or_else(
                || near::ending(value, BoxShape::names()),
                |shape| near::its(value, shape.name()),
            );
            format!(
                "`{value}` is not a shape: write {}{meant}",
                names.join(", ")
            )
        });
    } else if decl.style.is_some()
        || (table.get("areas").is_some() && value == BoxShape::Text.name())
    {
        table.error(sink, Code::S013, &field, || {
            "`shape` is for a box that is no container and names no `style`.".to_owned()
        });
    } else if value != BoxShape::Rectangle.name() {
        decl.style = Some(name);
        decl.by_shape = true;
    }
}

pub(crate) fn surface_word(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Surface>> {
    let field = table.get(key)?;
    let words = [
        ("card", Surface::Card),
        ("tint", Surface::Tint),
        ("solid", Surface::Solid),
        ("wash", Surface::Wash),
        ("none", Surface::None),
    ];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

pub(crate) fn side_word(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Side>> {
    let field = table.get(key)?;
    let words = [
        ("n", Side::N),
        ("e", Side::E),
        ("s", Side::S),
        ("w", Side::W),
    ];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

pub(crate) fn heading_spec(
    sink: &mut Sink,
    table: &Table<'_, '_>,
) -> (Option<Located<Heading>>, Option<Located<HeadingMode>>) {
    let mode_words = [
        ("inset", HeadingMode::Inset),
        ("banner", HeadingMode::Banner),
        ("badge", HeadingMode::Badge),
    ];
    let explicit_mode = table.get("heading_mode").and_then(|f| {
        let v = table.word(sink, &f, &mode_words)?;
        Some(Located::new(v, f.node.span, f.path))
    });
    let Some(field) = table.get("heading") else {
        return (None, explicit_mode);
    };
    let words = [
        ("nw", Heading::Nw),
        ("n", Heading::N),
        ("ne", Heading::Ne),
        ("sw", Heading::Sw),
        ("s", Heading::S),
        ("se", Heading::Se),
    ];
    if let Some(raw) = field.node.value.as_table() {
        let inner = Table::new(raw, field.path.clone(), table.id.clone(), field.node.span);
        inner.known_keys(sink, &["at", "mode"], |_, _| None);
        let at = inner.get("at").and_then(|f| {
            let v = inner.word(sink, &f, &words)?;
            Some(Located::new(v, f.node.span, f.path))
        });
        let mode = inner
            .get("mode")
            .and_then(|f| {
                let v = inner.word(sink, &f, &mode_words)?;
                Some(Located::new(v, f.node.span, f.path))
            })
            .or(explicit_mode);
        return (at, mode);
    }
    if let Some(s) = field.node.value.as_str() {
        let shorthand = match s {
            "inset" => Some(HeadingMode::Inset),
            "banner" => Some(HeadingMode::Banner),
            "badge" => Some(HeadingMode::Badge),
            _ => None,
        };
        if let Some(mode) = shorthand {
            return (
                Some(Located::new(
                    Heading::Nw,
                    field.node.span,
                    field.path.clone(),
                )),
                Some(Located::new(mode, field.node.span, field.path)),
            );
        }
    }
    let at = table
        .word(sink, &field, &words)
        .map(|v| Located::new(v, field.node.span, field.path));
    (at, explicit_mode)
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

/// Parses `[zone.<id>]` non-hierarchical backdrop region.
pub(crate) fn zone_decl(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    name: Name,
    presets: &BTreeMap<Name, PresetDecl>,
) -> Option<ZoneDecl> {
    table.known_keys(
        sink,
        &[
            "over",
            "shape",
            "surface",
            "color",
            "border",
            "label",
            "note",
            "heading",
            "heading_mode",
            "footer",
            "reveal",
            "use",
        ],
        |_, _| None,
    );
    let over_field = table.require(sink, "over", "an array of box ids enclosed by the zone")?;
    let elements = table.array(sink, &over_field, "an array of box ids")?;
    let mut over = Vec::new();
    for el in elements {
        if let Some(s) = table.text(sink, &el) {
            if let Some(id) = Name::new(s) {
                over.push(Located::new(id, el.node.span, el.path.clone()));
            } else {
                table.error(sink, Code::S005, &el, || {
                    format!("{} is not a valid box id.", quote(s))
                });
            }
        }
    }
    let (heading, heading_mode) = heading_spec(sink, table);
    let mut decl = ZoneDecl {
        name: Located::new(name, table.span, table.path.clone()),
        over,
        shape: table.optional_name(sink, "shape"),
        surface: surface_word(sink, table, "surface"),
        color: table.color(sink),
        border: table.optional_name(sink, "border"),
        label: table.string(sink, "label"),
        note: table.string(sink, "note"),
        heading,
        heading_mode,
        footer: table.string(sink, "footer"),
        reveal: table.reveal(sink),
    };
    // Apply optional `use = "preset"` defaults without overriding explicit zone keys.
    if let Some(use_names) = read_use_presets(sink, table) {
        for pname in use_names {
            if let Some(preset) = presets.get(&pname.value) {
                if decl.surface.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("surface")
                {
                    decl.surface = parse_surface_str(s)
                        .map(|v| Located::new(v, pname.span, pname.path.clone()));
                }
                if decl.border.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("border")
                    && let Some(b) = Name::new(s)
                {
                    decl.border = Some(Located::new(b, pname.span, pname.path.clone()));
                }
                if decl.color.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("color")
                    && let Some(c) = Name::new(s)
                {
                    decl.color = Some(Located::new(c, pname.span, pname.path.clone()));
                }
                if decl.shape.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("shape")
                    && let Some(sh) = Name::new(s)
                {
                    decl.shape = Some(Located::new(sh, pname.span, pname.path.clone()));
                }
            }
        }
    }
    Some(decl)
}

/// Parses `[callout.<id>]` box-anchored exterior caption.
pub(crate) fn callout_decl(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    name: Name,
) -> Option<CalloutDecl> {
    table.known_keys(
        sink,
        &[
            "to", "side", "label", "note", "color", "gap", "leader", "reveal",
        ],
        |_, _| None,
    );
    let to_field = table.require(sink, "to", "the box id this callout anchors to")?;
    let to_str = table.text(sink, &to_field)?;
    let to_name = match Name::new(to_str) {
        Some(n) => Located::new(n, to_field.node.span, to_field.path),
        None => {
            table.error(sink, Code::S005, &to_field, || {
                format!("{} is not a valid box id.", quote(to_str))
            });
            return None;
        }
    };
    let side = side_word(sink, table, "side")
        .unwrap_or_else(|| Located::new(Side::S, table.span, table.path_of("side")));
    let label_field = table.require(sink, "label", "the caption text of the callout")?;
    let label_str = table.text(sink, &label_field)?;
    let label = Located::new(
        label_str.to_owned(),
        label_field.node.span,
        label_field.path,
    );
    let leader = table.boolean(sink, "leader").is_some_and(|b| b.value);
    Some(CalloutDecl {
        name: Located::new(name, table.span, table.path.clone()),
        to: to_name,
        side,
        label,
        note: table.string(sink, "note"),
        color: table.color(sink),
        gap: table.optional_length(sink, "gap", Least::Zero),
        leader,
        reveal: table.reveal(sink),
    })
}

fn read_use_presets(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Located<Name>>> {
    let field = table.get("use")?;
    if let Some(s) = field.node.value.as_str() {
        let Some(n) = Name::new(s) else {
            table.error(sink, Code::S005, &field, || {
                format!("{} is not a valid preset name.", quote(s))
            });
            return None;
        };
        return Some(vec![Located::new(n, field.node.span, field.path)]);
    }
    let elements = table.array(sink, &field, "a preset name or array of preset names")?;
    let mut out = Vec::new();
    for el in elements {
        if let Some(s) = table.text(sink, &el)
            && let Some(n) = Name::new(s)
        {
            out.push(Located::new(n, el.node.span, el.path));
        }
    }
    Some(out)
}

fn parse_surface_str(s: &str) -> Option<Surface> {
    match s {
        "card" => Some(Surface::Card),
        "tint" => Some(Surface::Tint),
        "solid" => Some(Surface::Solid),
        "wash" => Some(Surface::Wash),
        "none" => Some(Surface::None),
        _ => None,
    }
}

fn parse_side_str(s: &str) -> Option<Side> {
    match s {
        "n" => Some(Side::N),
        "e" => Some(Side::E),
        "s" => Some(Side::S),
        "w" => Some(Side::W),
        _ => None,
    }
}

fn alignment(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<Alignment>> {
    const WORDS: [(&str, Align); 4] = [
        ("center", Align::Center),
        ("start", Align::Start),
        ("end", Align::End),
        ("stretch", Align::Stretch),
    ];
    let field = table.get("align")?;
    let value = if field.node.value.as_array().is_some() {
        let elements = table.array(sink, &field, "a word or [x, y]")?;
        let [x, y] = elements.as_slice() else {
            table.error(sink, Code::S013, &field, || {
                format!(
                    "{} has {} entries; it must be one word for both axes or [x, y].",
                    field.path,
                    elements.len()
                )
            });
            return None;
        };
        let x = table.word(sink, x, &WORDS);
        let y = table.word(sink, y, &WORDS);
        Alignment { x: x?, y: y? }
    } else {
        let both = table.word(sink, &field, &WORDS)?;
        Alignment { x: both, y: both }
    };
    Some(Located::new(value, field.node.span, field.path))
}

fn box_role(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<BoxRole>> {
    let field = table.get("role")?;
    let words = [("primary", BoxRole::Primary), ("quiet", BoxRole::Quiet)];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

fn align_with(sink: &mut Sink, table: &Table<'_, '_>, decl: &BoxDecl) -> Option<AlignWith> {
    let field = table.get("align_with")?;
    let Some(raw) = field.node.value.as_table() else {
        table.wrong_type(sink, &field, "a table { x = \"id\", y = \"id\" }");
        return None;
    };
    let inner = Table::new(raw, field.path.clone(), table.id.clone(), field.node.span);
    inner.known_keys(sink, &["x", "y"], |_, _| None);
    let x = inner.optional_name(sink, "x");
    let y = inner.optional_name(sink, "y");
    if x.is_none() && y.is_none() && inner.get("x").is_none() && inner.get("y").is_none() {
        table.error(sink, Code::S013, &field, || {
            format!("{} must name at least one of `x` or `y`.", field.path)
        });
        return None;
    }
    let self_name = &decl.name.value;
    for (axis, target) in [("x", &x), ("y", &y)] {
        if let Some(target) = target
            && target.value == *self_name
        {
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&target.path),
                target.span,
                || {
                    format!(
                        "{} cannot align {} with itself on the {axis} axis.",
                        target.path,
                        quote(self_name.as_str())
                    )
                },
            );
        }
    }
    if let Some(offset) = &decl.offset {
        let line = sink.line_of(offset.span);
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} does not go with `offset` (line {line}): remove `offset` or `align_with`.",
                field.path
            )
        });
    }
    if let Some(align_loc) = &decl.align {
        let scalar = table
            .get("align")
            .is_some_and(|f| f.node.value.as_array().is_none());
        let both_center = align_loc.value.x == Align::Center && align_loc.value.y == Align::Center;
        let line = sink.line_of(align_loc.span);
        for (axis, target, align_axis) in
            [("x", &x, align_loc.value.x), ("y", &y, align_loc.value.y)]
        {
            if let Some(target) = target
                && (scalar || both_center || align_axis != Align::Center)
            {
                sink.error(
                    Code::S013,
                    table.id.as_deref(),
                    Some(&target.path),
                    target.span,
                    || {
                        format!(
                            "{} conflicts with `align` on the {axis} axis (line {line}): remove \
                             `align` on that axis or remove `{}`.",
                            target.path, target.path
                        )
                    },
                );
            }
        }
    }
    if x.is_none() && y.is_none() {
        return None;
    }
    Some(AlignWith {
        span: field.node.span,
        x,
        y,
    })
}

/// The keys a table does not take, each with why.
const NOT_OF_A_TABLE: [(&str, &str); 6] = [
    ("areas", "a box is a table or holds other boxes, not both"),
    ("note", "a table has a head and rows, and no second text"),
    ("symbol", "a table has a head and rows, and no symbol"),
    ("shape", "a table is a rectangle"),
    ("style", "the look of a table is [table] of the kit"),
    ("text", "the look of a table is [table] of the kit"),
];

/// The rows of a box with `table`, and what such a box does not take.
fn tabled(
    sink: &mut Sink,
    source: &str,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
    decl: &BoxDecl,
) -> Option<Rows> {
    for (key, why) in NOT_OF_A_TABLE {
        if let Some(field) = table.get(key) {
            table.error(sink, Code::S003, &field, || {
                format!("`{key}` does not go with `table` in {}: {why}.", table.path)
            });
        }
    }
    if decl.label.value.contains('\n')
        && let Some(field) = table.get("label")
    {
        table.error(sink, Code::S013, &field, || {
            format!("{} is the head of a table, which is one line.", field.path)
        });
    }
    if field.node.value.as_str().is_none() {
        table.wrong_type(sink, field, "a string, one row to a line");
        return None;
    }
    // What might answer the findings is asked for apart (`crate::repairs`).
    let mut repairs = Vec::new();
    let id = decl.name.value.as_str();
    let span = field.node.span;
    Some(rows::read(sink, &mut repairs, source, span, id))
}

/// A `[box.<id>]` table, and its picture when it is a container.
pub(crate) fn declared(
    sink: &mut Sink,
    grids: &mut Grids<'_>,
    table: &Table<'_, '_>,
    name: Name,
    presets: &BTreeMap<Name, PresetDecl>,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) -> (BoxDecl, Option<Picture>) {
    let valid: Vec<&str> = BOX_KEYS.iter().chain(&GRID_KEYS).copied().collect();
    table.known_keys(sink, &valid, |key, value| {
        crate::foreign::Place::Box.hint(key, value).or_else(|| {
            matches!(value, DeValue::Table(_)).then(|| {
                format!(
                    ". Boxes are not nested: write [box.<id>] for each and name the children in \
                     {}.areas; {} is not a key.",
                    table.path,
                    quote(key)
                )
            })
        })
    });
    let rows = table.get("table");
    let kind = match table.get("kind") {
        Some(field) => match table.word(
            sink,
            &field,
            &[
                ("normal", BoxContentKind::Normal),
                ("ellipsis", BoxContentKind::Ellipsis),
            ],
        ) {
            Some(k) => k,
            None => BoxContentKind::Normal,
        },
        None => BoxContentKind::Normal,
    };
    let label = table.string(sink, "label").unwrap_or_else(|| {
        let text = if kind == BoxContentKind::Ellipsis {
            "…".to_owned()
        } else if rows.is_some() {
            name.to_string()
        } else {
            let mut words = name.as_str().replace(['_', '-'], " ");
            // A name starts with an ASCII letter.
            if let Some(first) = words.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            words
        };
        Located::new(text, table.span, table.path_of("label"))
    });
    let mut decl = BoxDecl::new(Located::new(name, table.span, table.path.clone()), label);
    decl.kind = kind;
    if let Some(field) = rows {
        decl.table = tabled(sink, grids.source, table, &field, &decl);
    }
    if let Some(field) = table.get("slots") {
        if field.node.value.as_str().is_some() {
            let id = decl.name.value.as_str();
            decl.slots = slots::parse_slots(sink, grids.source, field.node.span, id, &field.path);
        } else {
            table.wrong_type(sink, &field, "a string, one slot row per line");
        }
    }
    decl.note = table.string(sink, "note");
    decl.symbol = table.optional_name(sink, "symbol");
    decl.color = table.color(sink);
    decl.style = table.optional_name(sink, "style");
    shape(sink, table, &mut decl, custom_shapes);
    decl.border = table.optional_name(sink, "border");
    decl.role = box_role(sink, table);
    decl.surface = surface_word(sink, table, "surface");
    decl.accent = side_word(sink, table, "accent");
    decl.footer = table.string(sink, "footer");
    if let Some(field) = table.get("copies") {
        match field.node.value {
            DeValue::Integer(n) => match n.as_str().parse::<u8>() {
                Ok(c) if (2..=4).contains(&c) => {
                    decl.copies = Some(Located::new(c, field.node.span, field.path));
                }
                _ => table.error(sink, Code::S013, &field, || {
                    format!("{} must be an integer from 2 to 4.", field.path)
                }),
            },
            _ => table.wrong_type(sink, &field, "an integer from 2 to 4"),
        }
    }

    // Apply `use = "preset"` shallow merge (local box keys always win so `tympan fix` stays local).
    if let Some(use_names) = read_use_presets(sink, table) {
        for pname in use_names {
            let Some(preset) = presets.get(&pname.value) else {
                sink.error(
                    Code::S012,
                    Some(decl.name.value.as_str()),
                    Some(&pname.path),
                    pname.span,
                    || format!("Unknown preset {}.", quote(pname.value.as_str())),
                );
                continue;
            };
            if decl.color.is_none()
                && let Some(PresetValue::String(s)) = preset.entries.get("color")
                && let Some(c) = Name::new(s)
            {
                decl.color = Some(Located::new(c, pname.span, pname.path.clone()));
            }
            if decl.surface.is_none()
                && let Some(PresetValue::String(s)) = preset.entries.get("surface")
                && let Some(sf) = parse_surface_str(s)
            {
                decl.surface = Some(Located::new(sf, pname.span, pname.path.clone()));
            }
            if decl.accent.is_none()
                && let Some(PresetValue::String(s)) = preset.entries.get("accent")
                && let Some(sd) = parse_side_str(s)
            {
                decl.accent = Some(Located::new(sd, pname.span, pname.path.clone()));
            }
            if decl.border.is_none()
                && let Some(PresetValue::String(s)) = preset.entries.get("border")
                && let Some(b) = Name::new(s)
            {
                decl.border = Some(Located::new(b, pname.span, pname.path.clone()));
            }
            if decl.role.is_none()
                && let Some(PresetValue::String(s)) = preset.entries.get("role")
            {
                let r = match s.as_str() {
                    "primary" => Some(BoxRole::Primary),
                    "quiet" => Some(BoxRole::Quiet),
                    _ => None,
                };
                if let Some(r) = r {
                    decl.role = Some(Located::new(r, pname.span, pname.path.clone()));
                }
            }
            if decl.style.is_none()
                && decl.custom_shape.is_none()
                && let Some(PresetValue::String(s)) = preset.entries.get("shape")
                && let Some(sh) = Name::new(s)
            {
                if custom_shapes.contains_key(&sh) {
                    decl.custom_shape = Some(Located::new(sh, pname.span, pname.path.clone()));
                } else if BoxShape::from_name(s).is_some() && s != BoxShape::Rectangle.name() {
                    decl.style = Some(Located::new(sh, pname.span, pname.path.clone()));
                    decl.by_shape = true;
                }
            }
        }
    }

    if decl.asks_words()
        && decl.label.value.trim().is_empty()
        && decl.note.as_ref().is_none_or(|n| n.value.trim().is_empty())
        && decl.symbol.is_none()
        && let Some(field) = table.get("label")
    {
        table.error(sink, Code::S013, &field, || {
            "`shape = \"text\"` is only words, and this has none.".to_owned()
        });
    }
    if decl.asks_words()
        && let Some(field) = table.get("border")
    {
        table.error(sink, Code::S013, &field, || {
            "`border` does not go with `shape = \"text\"`, which is only words.".to_owned()
        });
    }
    decl.text = table.optional_name(sink, "text");
    decl.width = table.optional_length(sink, "width", Least::Above0);
    decl.height = table.optional_length(sink, "height", Least::Above0);
    decl.min_width = table.optional_length(sink, "min_width", Least::Zero);
    decl.min_height = table.optional_length(sink, "min_height", Least::Zero);
    for (size, least, key) in [
        (&decl.width, &decl.min_width, "width"),
        (&decl.height, &decl.min_height, "height"),
    ] {
        if let (Some(size), Some(least)) = (size, least)
            && size.value < least.value
            && let Some(field) = table.get(key)
        {
            table.error(sink, Code::S013, &field, || {
                format!("{} is smaller than {}.", size.path, least.path)
            });
        }
    }
    decl.align = alignment(sink, table);
    decl.offset = located_point(sink, table, "offset");
    decl.align_with = align_with(sink, table, &decl);
    decl.reveal = table.reveal(sink);
    decl.wrap = table.boolean(sink, "wrap");
    if let Some(field) = table.get("rank") {
        let words = [("first", RankHint::First), ("last", RankHint::Last)];
        if let Some(val) = table.word(sink, &field, &words) {
            decl.rank = Some(Located::new(val, field.node.span, field.path));
        }
    }
    if let Some(field) = table.get("holds") {
        decl.holds_span = Some(field.node.span);
        if let Some(elements) = table.array(sink, &field, "an array of child box ids") {
            let mut seen_here = BTreeSet::new();
            for el in elements {
                if let Some(s) = table.text(sink, &el) {
                    if let Some(child) = Name::new(s) {
                        if seen_here.insert(child.clone()) {
                            decl.holds.push(Located::new(child, el.node.span, el.path));
                        }
                    } else {
                        table.error(sink, Code::S005, &el, || {
                            format!("{} is not a valid box id.", quote(s))
                        });
                    }
                }
            }
        }
    }

    let picture = table.get("areas").and_then(|field| {
        areas::read(
            sink,
            grids.source,
            table,
            &field,
            &mut grids.budget,
            &grids.bad,
        )
    });
    match &picture {
        Some(picture) => {
            let (hdg, mode) = heading_spec(sink, table);
            decl.heading_mode = mode;
            decl.container = Some(Container {
                grid: grid(sink, table, picture),
                heading: hdg,
            });
        }
        None => {
            if decl.slots.is_some() {
                let (_, mode) = heading_spec(sink, table);
                decl.heading_mode = mode;
            }
            for key in GRID_KEYS.iter().chain(&["heading"]) {
                if *key == "heading" && decl.slots.is_some() {
                    continue;
                }
                if let Some(field) = table.get(key) {
                    table.error(sink, Code::S003, &field, || {
                        if *key == "rows" && field.node.value.as_str().is_some() {
                            return format!(
                                "`rows` is the row sizes of a container; the rows of a table are \
                                 written in {}.table.",
                                table.path
                            );
                        }
                        format!(
                            "`{key}` applies only to a container, and {} has no `areas`; add \
                             `areas` or remove the key.",
                            table.path
                        )
                    });
                }
            }
        }
    }
    (decl, picture)
}

/// `[figure].target` string preset: `"column"` (830), `"wide"` (1120), or `"slide"` (1280).
pub(crate) fn target_preset(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
) -> Option<Target> {
    let words = [
        ("column", 830 * 1024),
        ("wide", 1120 * 1024),
        ("slide", 1280 * 1024),
    ];
    let width = table.word(sink, field, &words)?;
    Some(Target {
        print: None,
        screen: Some(ScreenTarget {
            width_px: Located::new(width, field.node.span, field.path.clone()),
            min_px: None,
        }),
    })
}

/// `[figure.target]`: a printed page, a screen page or both. A screen's `min_px` may be left to
/// the kit; every other key comes with its pair.
pub(crate) fn target(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Target> {
    table.known_keys(
        sink,
        &["width_mm", "min_pt", "width_px", "min_px"],
        |_, _| None,
    );
    let mut size = |key: &str, what: &str, required: bool| {
        let field = if required {
            table.require(sink, key, what)?
        } else {
            table.get(key)?
        };
        let value = table.length(sink, &field, Least::Above0)?;
        Some(Located::new(value, field.node.span, field.path))
    };
    let written = |key: &str| table.get(key).is_some();
    let screen = written("width_px") || written("min_px");
    // With neither pair begun, the print pair is asked for, as it always was.
    let print = written("width_mm") || written("min_pt") || !screen;
    let print = print.then(|| {
        let width_mm = size("width_mm", "the placed width in millimetres", true);
        let min_pt = size("min_pt", "the smallest type allowed there, in points", true);
        Some(PrintTarget {
            width_mm: width_mm?,
            min_pt: min_pt?,
        })
    });
    let screen = screen.then(|| {
        let width_px = size("width_px", "the page's width in pixels", true);
        let min_px = written("min_px").then(|| size("min_px", "", false));
        Some(ScreenTarget {
            width_px: width_px?,
            min_px: match min_px {
                Some(read) => Some(read?),
                None => None,
            },
        })
    });
    Some(Target {
        print: match print {
            Some(read) => Some(read?),
            None => None,
        },
        screen: match screen {
            Some(read) => Some(read?),
            None => None,
        },
    })
}
