//! One `[box.<id>]` table: its words, its looks, its place and, for a container, its grid.

mod presets;

use std::collections::{BTreeMap, BTreeSet};

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::figure::{Align, AlignWith, BoxContentKind, BoxDecl, Container, RankHint};
use tympan_model::id::Name;
use tympan_model::pack::{PresetDecl, ShapeTemplate};
use tympan_model::span::Located;
use tympan_model::table::Table as Rows;

pub(super) use self::presets::{parse_surface_str, read_use_presets};

use super::grid::{grid, located_point};
use super::words::{alignment, box_role, heading_spec, shape, side_word, surface_word};
use super::{BOX_KEYS, GRID_KEYS, Grids};
use crate::areas::{self, Picture};
use crate::read::{Field, Least, Table};
use crate::rows;
use crate::sink::{Sink, quote};
use crate::slots;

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
/// A `[box.<id>]` table, and its picture when it is a container.
pub(crate) fn declared(
    sink: &mut Sink,
    grids: &mut Grids<'_>,
    table: &Table<'_, '_>,
    name: Name,
    presets: &BTreeMap<Name, PresetDecl>,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) -> (BoxDecl, Option<Picture>) {
    known_keys(sink, table);
    let mut decl = titled(sink, table, name);
    if let Some(field) = table.get("table") {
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
    looks(sink, table, &mut decl, custom_shapes);

    // Apply `use = "preset"` shallow merge (local box keys always win so `tympan fix` stays local).
    presets::merge(sink, table, &mut decl, presets, custom_shapes);
    only_words(sink, table, &decl);
    sizes(sink, table, &mut decl);
    placing(sink, table, &mut decl);
    let picture = container(sink, grids, table, &mut decl);
    (decl, picture)
}

fn known_keys(sink: &mut Sink, table: &Table<'_, '_>) {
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
}

/// A box with its kind and its label, which is made from its name when none is written.
fn titled(sink: &mut Sink, table: &Table<'_, '_>, name: Name) -> BoxDecl {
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
    decl
}

/// The keys that say how the box looks and what it holds besides its label.
fn looks(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    decl: &mut BoxDecl,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) {
    decl.note = table.string(sink, "note");
    decl.symbol = table.optional_name(sink, "symbol");
    decl.color = table.color(sink);
    decl.style = table.optional_name(sink, "style");
    shape(sink, table, decl, custom_shapes);
    decl.border = table.optional_name(sink, "border");
    decl.role = box_role(sink, table);
    decl.surface = surface_word(sink, table, "surface");
    decl.accent = side_word(sink, table, "accent");
    decl.footer = table.string(sink, "footer");
    if let Some(field) = table.get("copies") {
        copies(sink, table, field, decl);
    }
}

fn copies(sink: &mut Sink, table: &Table<'_, '_>, field: Field<'_, '_>, decl: &mut BoxDecl) {
    let DeValue::Integer(n) = field.node.value else {
        table.wrong_type(sink, &field, "an integer from 2 to 4");
        return;
    };
    match n.as_str().parse::<u8>() {
        Ok(c) if (2..=4).contains(&c) => {
            decl.copies = Some(Located::new(c, field.node.span, field.path));
        }
        _ => table.error(sink, Code::S013, &field, || {
            format!("{} must be an integer from 2 to 4.", field.path)
        }),
    }
}

/// What `shape = "text"` asks: some words, and no border.
fn only_words(sink: &mut Sink, table: &Table<'_, '_>, decl: &BoxDecl) {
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
}

fn sizes(sink: &mut Sink, table: &Table<'_, '_>, decl: &mut BoxDecl) {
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
}

/// Where the box stands and when it appears.
fn placing(sink: &mut Sink, table: &Table<'_, '_>, decl: &mut BoxDecl) {
    decl.align = alignment(sink, table);
    decl.offset = located_point(sink, table, "offset");
    decl.align_with = align_with(sink, table, decl);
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
        holds(sink, table, &field, decl);
    }
}

/// The children `holds` names, each once.
fn holds(sink: &mut Sink, table: &Table<'_, '_>, field: &Field<'_, '_>, decl: &mut BoxDecl) {
    let Some(elements) = table.array(sink, field, "an array of child box ids") else {
        return;
    };
    let mut seen_here = BTreeSet::new();
    for el in elements {
        let Some(s) = table.text(sink, &el) else {
            continue;
        };
        let Some(child) = Name::new(s) else {
            table.error(sink, Code::S005, &el, || {
                format!("{} is not a valid box id.", quote(s))
            });
            continue;
        };
        if seen_here.insert(child.clone()) {
            decl.holds.push(Located::new(child, el.node.span, el.path));
        }
    }
}

/// The grid of a box with `areas`, or what a box without one may not say.
fn container(
    sink: &mut Sink,
    grids: &mut Grids<'_>,
    table: &Table<'_, '_>,
    decl: &mut BoxDecl,
) -> Option<Picture> {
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
        None => without_grid(sink, table, decl),
    }
    picture
}

fn without_grid(sink: &mut Sink, table: &Table<'_, '_>, decl: &mut BoxDecl) {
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
