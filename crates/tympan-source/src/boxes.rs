//! `[figure]`, `[box.<id>]` and the grid keys they share.

use std::collections::BTreeSet;
use tympan_model::near;
use tympan_model::outline::BoxShape;

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::figure::{
    Align, AlignWith, Alignment, BoxDecl, BoxRole, Container, EdgeColor, Grid, Heading,
    PrintTarget, ScreenTarget, Target, TrackSpec,
};
use tympan_model::geom::{Insets, Point};
use tympan_model::id::Name;
use tympan_model::span::Located;
use tympan_model::table::Table as Rows;

use crate::areas::{self, Picture};
use crate::read::{Field, Least, Table};
use crate::rows;
use crate::sink::{Sink, plural, quote};

const GRID_KEYS: [&str; 7] = [
    "areas",
    "columns",
    "rows",
    "gap",
    "column_gap",
    "row_gap",
    "padding",
];
const FIGURE_KEYS: [&str; 8] = [
    "title",
    "alt",
    "kit",
    "theme",
    "target",
    "math",
    "edge_color",
    "wrap",
];
const BOX_KEYS: [&str; 20] = [
    "label",
    "table",
    "note",
    "symbol",
    "color",
    "style",
    "shape",
    "border",
    "role",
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
    "heading",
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

/// `shape` names the kit's box style of that outline, so it stands instead of `style`.
pub(crate) fn shape(sink: &mut Sink, table: &Table<'_, '_>, decl: &mut BoxDecl) {
    let Some(name) = table.optional_name(sink, "shape") else {
        return;
    };
    let Some(field) = table.get("shape") else {
        return;
    };
    let value = name.value.as_str();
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
    } else if decl.style.is_some() || table.get("areas").is_some() {
        table.error(sink, Code::S013, &field, || {
            "`shape` is for a box that is no container and names no `style`.".to_owned()
        });
    } else if value != BoxShape::Rectangle.name() {
        decl.style = Some(name);
        decl.by_shape = true;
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

fn heading(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<Heading>> {
    let field = table.get("heading")?;
    let words = [
        ("nw", Heading::Nw),
        ("n", Heading::N),
        ("ne", Heading::Ne),
        ("sw", Heading::Sw),
        ("s", Heading::S),
        ("se", Heading::Se),
    ];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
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
    let label = table.string(sink, "label").unwrap_or_else(|| {
        let text = if rows.is_some() {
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
    if let Some(field) = rows {
        decl.table = tabled(sink, grids.source, table, &field, &decl);
    }
    decl.note = table.string(sink, "note");
    decl.symbol = table.optional_name(sink, "symbol");
    decl.color = table.color(sink);
    decl.style = table.optional_name(sink, "style");
    shape(sink, table, &mut decl);
    decl.border = table.optional_name(sink, "border");
    decl.role = box_role(sink, table);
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
            decl.container = Some(Container {
                grid: grid(sink, table, picture),
                heading: heading(sink, table),
            });
        }
        None => {
            for key in GRID_KEYS.iter().chain(&["heading"]) {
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
