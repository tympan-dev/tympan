//! The names inside the plot, of layers, lines, bands and ranges, and the minor gridlines of a
//! log scale.

use tympan_model::diag::Diagnostic;
use tympan_model::drawing::Op;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::ColorRole;

use super::job::Job;
use super::plane::Plane;
use super::under::Under;
use super::{SHORT, Short};
use crate::place::geometry::{EASE, U, down, mark_air, mix};
use crate::place::naming::{Level, Plot, level_place, level_rows};
use crate::place::range;
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet};
use crate::place::stack;
use crate::scale;

/// The plot the names are placed in.
pub(super) struct Inside<'a> {
    pub(super) job: &'a Job<'a>,
    pub(super) plane: &'a Plane<'a>,
    pub(super) under: &'a Under,
    pub(super) plot: Plot<'a>,
}

/// The names of a stack's layers, in the paper's colour, which the solid tones are made for.
pub(super) fn layers_named(
    inside: &Inside<'_>,
    sheet: &mut Sheet<'_>,
    hues: &[ColorRole],
    in_layers: Vec<(usize, Set)>,
    short: &mut Short,
) {
    let &Job { kit, ref name, .. } = inside.job;
    let &Plane {
        x0, x1, y0, bottom, ..
    } = inside.plane;
    let layers = &inside.under.layers;
    let layer_hues = hues;
    let clearance = kit.spacing.clearance;
    let lines = Obstacles::of(&sheet.ops, inside.plot.canvas);
    for (n, set) in in_layers {
        let Some(layer) = layers.get(n) else { continue };
        let whole = Rect {
            x0,
            x1,
            y0,
            y1: bottom,
        };
        let found = stack::name_place(sheet, &lines, &set, layer, whole, clearance);
        let Some((x, y)) = found else {
            short.layers.push(n);
            continue;
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        let fill = layer_hues
            .get(n)
            .map_or(kit.palette.neutral.solid, |color| color.solid);
        let text_color =
            tympan_model::contrast::solid_ink(kit.palette.paper, kit.palette.ink, fill);
        sheet.label(set, At::Left, x, y, text_color, Some(0), what);
    }
}

/// A level's name is along its line, a band's at an edge of its tint: first at the usual
/// places, then anywhere along, and where neither is clear, outside at the right.
pub(super) fn levels_named(
    inside: &Inside<'_>,
    sheet: &mut Sheet<'_>,
    levels: &[(i32, ColorRole)],
    names: Vec<Level<'_>>,
    short: &mut Short,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        kit,
        ref strong,
        ref name,
        ..
    } = inside.job;
    let &Plane { x0, y0, .. } = inside.plane;
    let bands = &inside.under.bands;
    let plot = &inside.plot;
    let clearance = kit.spacing.clearance;
    let lines = Obstacles::of(&sheet.ops, plot.canvas);
    let one = |d: Diagnostic| vec![d];
    for level in names {
        let (band, n) = level.key;
        let rows = if band {
            let Some(&(top, foot, _)) = bands.get(n) else {
                continue;
            };
            level_rows(Some((top, foot)), y0)
        } else {
            let Some(&(y, _)) = levels.get(n) else {
                continue;
            };
            level_rows(None, y)
        };
        let set = sheet
            .set(&level.text, strong, &level.label.path, level.label.span)
            .map_err(one)?;
        let first = rows.first().copied().unwrap_or(y0);
        let found = level_place(
            sheet,
            &lines,
            &set,
            &rows,
            plot,
            (clearance, mark_air(plot.canvas)),
        )
        .or_else(|| level_place(sheet, &lines, &set, &rows, plot, (clearance, EASE)));
        if found.is_none() {
            short.outside.push(level.key);
        }
        let (side, x, y) = found.unwrap_or((At::Left, x0.saturating_add(8 * U), first));
        let what = ItemRef::Chart(name.clone(), level.part);
        sheet.label(set, side, x, y, level.color.text, Some(0), what);
    }
    Ok(())
}

/// A range's name is inside it, where the gridlines give way to it, or else at the right.
pub(super) fn ranges_named(
    inside: &Inside<'_>,
    sheet: &mut Sheet<'_>,
    names: Vec<Level<'_>>,
    short: &mut Short,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        ref strong,
        ref name,
        ..
    } = inside.job;
    let &Plane { x0, x1, bottom, .. } = inside.plane;
    let ranges = &inside.under.ranges;
    let (plot, canvas) = (&inside.plot, inside.plot.canvas);
    let clearance = kit.spacing.clearance;
    let first_range = chart.overlays.bands.len();
    let one = |d: Diagnostic| vec![d];
    for level in names {
        let n = level.key.1.saturating_sub(first_range);
        let Some((runs, _)) = ranges.get(n) else {
            continue;
        };
        let set = sheet
            .set(&level.text, strong, &level.label.path, level.label.span)
            .map_err(one)?;
        let kept: Vec<Op> = sheet
            .ops
            .iter()
            .filter(|op| !range::is_grid(op, bottom))
            .cloned()
            .collect();
        let lines = Obstacles::of(&kept, canvas);
        let area = Rect {
            x0,
            x1,
            ..plot.inner
        };
        let early = |r: &range::Run| r.end().is_some_and(|e| x1.saturating_sub(e.x) > SHORT);
        let within = (runs.as_slice(), &*inside.under.held_by(chart, n));
        let found = range::name_place(sheet, &lines, &set, within, area, clearance).or_else(|| {
            runs.last().filter(|r| early(r))?;
            let others = ranges.iter().enumerate().filter(|(m, _)| *m != n);
            let others: Vec<&range::Run> = others.flat_map(|(_, (runs, _))| runs).collect();
            range::beside(sheet, &lines, &set, (runs, &others), area, clearance)
        });
        let Some((x, y)) = found else {
            short.outside.push(level.key);
            continue;
        };
        let what = ItemRef::Chart(name.clone(), level.part);
        sheet.label(set, At::Left, x, y, level.color.text, Some(0), what);
        range::give_way(sheet, bottom, mark_air(canvas));
    }
    Ok(())
}

/// The minor gridlines of a log scale.
pub(super) fn minor_gridlines(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    plane: &Plane<'_>,
    canvas: i32,
) {
    let &Job { kit, panel, .. } = job;
    let &Plane { x0, x1, y, .. } = plane;
    let place_y = |v: i128| plane.y(v);
    if y.log {
        let heights: Vec<i32> = scale::log_minor(y.low, y.high, &y.ticks)
            .into_iter()
            .map(|v| down(place_y(v)).saturating_add(U >> 1))
            .collect();
        let light = mix(kit.palette.paper, panel, 30);
        sheet.between((x0, x1), &heights, light, mark_air(canvas));
    }
}
