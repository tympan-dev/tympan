//! The names of the series at the ends of their lines, and the column of names at the right.

use tympan_model::chart::Series;
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{ColorRole, Rgb8};

use super::SHORT;
use super::job::{Head, Job};
use super::plane::Plane;
use super::under::Under;
use crate::place::geometry::U;
use crate::place::groups::{band_group, level_group, series_group};
use crate::place::naming::Level;
use crate::place::naming::spread::spread;
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};

/// A name in the column at the right of the plot: of a series with its last value, of a line or
/// of a band.
pub(super) struct Entry {
    /// Where the plot's part of it ends.
    pub(super) end: Point,
    pub(super) line: Rgb8,
    pub(super) group: usize,
    pub(super) name: (Set, Rgb8, ItemRef),
    pub(super) value: Option<(Set, Rgb8, ItemRef)>,
}

pub(super) struct Trace {
    /// The unbroken runs of points.
    pub(super) runs: Vec<Vec<Point>>,
    pub(super) color: ColorRole,
    /// The name and the last value, unless the series asks for none.
    pub(super) end: Option<(Set, Set)>,
}

impl Trace {
    pub(super) fn last(&self) -> Point {
        self.runs
            .last()
            .and_then(|r| r.last())
            .copied()
            .unwrap_or_default()
    }
}

/// The unbroken runs of a series' points.
pub(super) fn runs(
    points: &[i128],
    series: &Series,
    place_x: impl Fn(i128) -> i32,
    place_y: impl Fn(i128) -> i32,
) -> Vec<Vec<Point>> {
    let mut runs: Vec<Vec<Point>> = vec![Vec::new()];
    for (at, v) in points.iter().zip(&series.values) {
        match v {
            Some(v) => {
                let point = Point {
                    x: place_x(*at),
                    y: place_y(v.parts()),
                };
                if let Some(run) = runs.last_mut() {
                    run.push(point);
                }
            }
            None => runs.push(Vec::new()),
        }
    }
    runs.retain(|r| !r.is_empty());
    runs
}
/// The plot and everything the names at its right point back to.
pub(super) struct Right<'a> {
    pub(super) job: &'a Job<'a>,
    pub(super) head: &'a Head,
    pub(super) plane: &'a Plane<'a>,
    pub(super) under: &'a Under,
    pub(super) levels: &'a [(i32, ColorRole)],
    /// Where the lines of data end.
    pub(super) line_ends: Vec<Point>,
}

impl Right<'_> {
    /// What a name beside the end of its line may stand in.
    pub(super) fn area(&self) -> Rect {
        Rect {
            x0: self.plane.x0,
            y0: self.head.frame.y0,
            x1: self.head.frame.x1,
            y1: self.plane.bottom.saturating_sub(2 * U),
        }
    }
}

/// Names the series beside their ends where there is room, and sets the rest with the layers,
/// lines and bands in a column at the right.
pub(super) fn names_at_right(
    right: &Right<'_>,
    sheet: &mut Sheet<'_>,
    traces: Vec<Trace>,
    beside_layers: Vec<(usize, Set)>,
    outside: Vec<(Level<'_>, Set)>,
) {
    let mut entries = Vec::new();
    let lines = Obstacles::of(&sheet.ops, right.head.canvas.x1);
    for (n, trace) in traces.into_iter().enumerate() {
        let end = trace.last();
        let Some((shown, value)) = trace.end else {
            continue;
        };
        let series = (n, end, trace.color);
        entries.extend(name_beside_end(
            right,
            sheet,
            &lines,
            series,
            (shown, value),
        ));
    }
    entries.extend(layer_entries(right, beside_layers));
    for (level, set) in outside {
        entries.push(level_entry(right, level, set));
    }
    column(right, sheet, entries);
}

/// Names series `n` beside its last point, or returns its entry for the column.
pub(super) fn name_beside_end(
    right: &Right<'_>,
    sheet: &mut Sheet<'_>,
    lines: &Obstacles,
    (n, end, color): (usize, Point, ColorRole),
    (shown, value): (Set, Set),
) -> Option<Entry> {
    let &Job { kit, ref name, .. } = right.job;
    let x1 = right.plane.x1;
    let area = right.area();
    let clearance = kit.spacing.clearance;
    let what = |part| ItemRef::Chart(name.clone(), part);
    if x1.saturating_sub(end.x) > SHORT {
        let wide = shown
            .width()
            .saturating_add(6 * U)
            .saturating_add(value.width());
        let level = end
            .y
            .saturating_add(value.line.unfitted.y0.saturating_abs() >> 1);
        let middle = end.x.saturating_sub(wide >> 1);
        let choices = [
            (end.x.saturating_add(10 * U), level),
            (middle, end.y.saturating_sub(10 * U)),
            (middle, end.y.saturating_add(20 * U)),
            (end.x.saturating_sub(wide.saturating_add(10 * U)), level),
        ];
        let after = |x: i32| x.saturating_add(shown.width()).saturating_add(6 * U);
        let found = choices.iter().copied().find(|&(x, y)| {
            let spot = |set, x| Spot {
                set,
                at: At::Left,
                x,
                y,
            };
            let pair = [spot(&shown, x), spot(&value, after(x))];
            sheet.free(lines, &pair, area, clearance)
        });
        if let Some((x, y)) = found {
            let second = after(x);
            let part = what(ChartPart::SeriesName(n));
            sheet.label(shown, At::Left, x, y, color.text, Some(0), part);
            let part = what(ChartPart::SeriesValue(n));
            sheet.label(value, At::Left, second, y, kit.palette.muted, Some(0), part);
            return None;
        }
    }
    Some(Entry {
        end,
        line: color.line,
        group: series_group(n),
        name: (shown, color.text, what(ChartPart::SeriesName(n))),
        value: Some((value, kit.palette.muted, what(ChartPart::SeriesValue(n)))),
    })
}

/// The entries of the layers of a stack that are named at the right.
pub(super) fn layer_entries(right: &Right<'_>, beside_layers: Vec<(usize, Set)>) -> Vec<Entry> {
    let name = &right.job.name;
    let (layers, layer_hues) = (&right.under.layers, &right.head.hues);
    let mut entries = Vec::new();
    for (n, set) in beside_layers {
        let (Some(layer), Some(hue)) = (layers.get(n), layer_hues.get(n)) else {
            continue;
        };
        let part = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        entries.push(Entry {
            end: layer.end().unwrap_or_default(),
            line: hue.solid,
            group: series_group(n),
            name: (set, hue.text, part),
            value: None,
        });
    }
    entries
}

/// The entry of a line or band named at the right, pointing at what it names.
pub(super) fn level_entry(right: &Right<'_>, level: Level<'_>, set: Set) -> Entry {
    let &Job {
        chart, ref name, ..
    } = right.job;
    let &Plane { x1, y0, .. } = right.plane;
    let Under { bands, ranges, .. } = right.under;
    let (levels, line_ends) = (right.levels, &right.line_ends);
    let first_range = chart.overlays.bands.len();
    let (band, n) = level.key;
    let past = n.checked_sub(first_range).filter(|_| band);
    let ended = past.and_then(|n| {
        let (runs, group) = ranges.get(n)?;
        // A range by itself is pointed at in its middle.
        let one = right.under.held_by(chart, n).is_empty()
            && chart.overlays.ranges.get(n)?.inside.is_none();
        let end = runs.last()?.end()?;
        let at_end = line_ends
            .iter()
            .filter(|p| !one && p.x == end.x)
            .map(|p| p.y);
        let crossed: Vec<i32> = at_end.collect();
        Some((
            runs.last()?
                .open_end(&right.under.held_by(chart, n), &crossed)?,
            *group,
        ))
    });
    let (y, group) = if let Some((end, group)) = ended {
        (end.y, group)
    } else if band {
        let middle = bands
            .get(n)
            .map_or(y0, |&(top, foot, _)| top.saturating_add(foot) >> 1);
        (middle, band_group(chart, n))
    } else {
        let at = levels.get(n).map_or(y0, |&(y, _)| y);
        (at, level_group(chart, n))
    };
    let part = ItemRef::Chart(name.clone(), level.part);
    Entry {
        end: Point {
            x: ended.map_or(x1, |(end, _)| end.x),
            y,
        },
        line: level.color.line,
        group,
        name: (set, level.color.text, part),
        value: None,
    }
}

/// Spreads the entries of the column, leads each to what it names and sets it.
pub(super) fn column(right: &Right<'_>, sheet: &mut Sheet<'_>, entries: Vec<Entry>) {
    let &Plane {
        x1,
        y0,
        bottom,
        gap,
        ..
    } = right.plane;
    let rows: Vec<i32> = entries.iter().map(|e| e.end.y).collect();
    let at = spread(&rows, y0, bottom);
    let x = x1.saturating_add(gap).saturating_sub(U);
    for (entry, &y) in entries.iter().zip(&at) {
        // A leader, where the name has left the end of its line.
        let end = entry.end;
        if y.saturating_sub(end.y).saturating_abs() > 3 * U || x1.saturating_sub(end.x) > U {
            let from = Point {
                x: end.x.saturating_add(5 * U),
                y: end.y,
            };
            let bend = Point {
                x: x1.saturating_add(7 * U),
                y: end.y,
            };
            let to = Point {
                x: x.saturating_sub(3 * U),
                y,
            };
            sheet.draw(OpKind::Line {
                points: vec![from, bend, to],
                width: U,
                color: entry.line,
                group: entry.group,
            });
        }
    }
    for (entry, y) in entries.into_iter().zip(at) {
        let (shown, color, what) = entry.name;
        let size = entry.value.as_ref().map_or(&shown, |v| &v.0);
        let baseline = y.saturating_add(size.line.unfitted.y0.saturating_abs() >> 1);
        let after = x.saturating_add(shown.width()).saturating_add(6 * U);
        sheet.label(shown, At::Left, x, baseline, color, Some(0), what);
        if let Some((value, color, what)) = entry.value {
            sheet.label(value, At::Left, after, baseline, color, Some(0), what);
        }
    }
}
