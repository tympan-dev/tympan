//! The keys of a grid, of the figure or of a container: tracks, gaps, padding and points.

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::figure::{Grid, TrackSpec};
use tympan_model::geom::{Insets, Point};
use tympan_model::span::Located;

use crate::areas::Picture;
use crate::read::{Field, Least, Table};
use crate::sink::{Sink, plural, quote};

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
