//! A stack of areas: its layers, the names in them and the gridlines above them ([charts RFC,
//! "Area"]).
//!
//! [charts RFC, "Area"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#area

use tympan_model::chart::{Chart, Kind, Number};
use tympan_model::geom::{Point, Rect};

use super::range::Run;
use crate::place::geometry::{U, down, stretches};
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};

/// The hairline of paper that parts two layers.
const SEAM: i32 = 2 * U;

/// The air a name in a layer has above and below it: past the most, more is no better, and with
/// less than the least it does not stand there.
const MOST_AIR: i32 = 18 * U;
const LEAST_AIR: i32 = 5 * U;

/// Whether a chart is a stack of areas.
pub(crate) fn is(chart: &Chart) -> bool {
    chart.kind == Kind::Area && chart.bars.stack
}

/// The exact sum of each row.
pub(super) fn totals(chart: &Chart) -> impl Iterator<Item = Number> + '_ {
    (0..chart.x.values.len()).filter_map(|row| {
        let of = |s: &tympan_model::chart::Series| s.values.get(row).copied().flatten();
        let parts = chart.series.iter().filter_map(of).map(Number::parts);
        Number::from_parts(parts.fold(0, i128::saturating_add))
    })
}

/// The layers, the lowest first. Every top stands where its exact sum puts it; the hairline
/// under a layer is taken from its own foot, and leaves a unit of a layer that has one.
pub(super) fn layers(
    points: &[i128],
    chart: &Chart,
    place_x: impl Fn(i128) -> i32,
    place_y: impl Fn(i128) -> i32,
) -> Vec<Run> {
    let mut sums = vec![0_i128; points.len()];
    let mut below: Vec<Point> = points
        .iter()
        .map(|&x| Point {
            x: place_x(x),
            y: place_y(0),
        })
        .collect();
    let mut all = Vec::with_capacity(chart.series.len());
    for (n, series) in chart.series.iter().enumerate() {
        for (sum, value) in sums.iter_mut().zip(&series.values) {
            *sum = sum.saturating_add(value.map_or(0, Number::parts));
        }
        let top = |(p, &sum): (&Point, &i128)| Point {
            x: p.x,
            y: place_y(sum),
        };
        let upper: Vec<Point> = below.iter().zip(&sums).map(top).collect();
        let seam = if n == 0 { 0 } else { SEAM };
        let foot = |(low, high): (&Point, &Point)| {
            let thick = low.y.saturating_sub(high.y).saturating_sub(U);
            Point {
                x: low.x,
                y: low.y.saturating_sub(thick.clamp(0, seam)),
            }
        };
        let lower = below.iter().zip(&upper).map(foot).collect();
        below.clone_from(&upper);
        all.push(Run { upper, lower });
    }
    all
}

/// The stretches of a gridline at `y` that no part of the stack is behind, `top` being its
/// upper edge.
pub(super) fn open(top: &[Point], y: i32, (x0, x1): (i32, i32)) -> Vec<(i32, i32)> {
    // Under the edge by less than a unit it is not behind the stack, or it would touch it.
    let y = i64::from(y).saturating_add(i64::from(U));
    let mut taken = Vec::new();
    for pair in top.windows(2) {
        let [a, b] = pair else { continue };
        let (ay, by) = (i64::from(a.y), i64::from(b.y));
        // Where the edge crosses the line, rounded so that the stack has more of it.
        let cross = |up: bool| {
            let wide = i64::from(b.x).saturating_sub(i64::from(a.x));
            let part = y.saturating_sub(ay).saturating_mul(wide);
            let rise = by.saturating_sub(ay);
            let at = part.checked_div(rise).unwrap_or(0);
            let at = if up { at.saturating_add(1) } else { at };
            i32::try_from(i64::from(a.x).saturating_add(at)).unwrap_or(b.x)
        };
        match (ay < y, by < y) {
            (true, true) => taken.push((a.x, b.x)),
            (true, false) => taken.push((a.x, cross(true))),
            (false, true) => taken.push((cross(false), b.x)),
            (false, false) => {}
        }
    }
    stretches(x0, x1, taken)
}

/// Where a layer's name stands: of the places with most air, the first from the left, in the
/// middle of the layer there. `None` when no place has enough.
pub(super) fn name_place(
    sheet: &Sheet<'_>,
    lines: &Obstacles,
    set: &Set,
    layer: &Run,
    area: Rect,
    clearance: i32,
) -> Option<(i32, i32)> {
    let ink = set.line.unfitted;
    let tall = ink.y1.saturating_sub(ink.y0);
    let past = area.x1.saturating_sub(12 * U).saturating_sub(set.width());
    let step = usize::try_from(4 * U).unwrap_or(1);
    let mut best: Option<(i32, i32, i32)> = None;
    for x in (area.x0.saturating_add(12 * U)..past).step_by(step) {
        let x = down(x);
        let (left, right) = (x.saturating_add(ink.x0), x.saturating_add(ink.x1));
        let Some((top, foot)) = layer.room(left, right) else {
            continue;
        };
        let spare = foot.saturating_sub(top).saturating_sub(tall);
        let most = (spare >> 1).min(MOST_AIR);
        // In the middle, or where a reference line runs there, near an edge.
        let middle = top.saturating_add(spare >> 1);
        let places = [
            (most, middle),
            (LEAST_AIR, top.saturating_add(LEAST_AIR)),
            (
                LEAST_AIR,
                foot.saturating_sub(LEAST_AIR).saturating_sub(tall),
            ),
        ];
        for (air, over) in places {
            // Half a unit goes to the rounding of the baseline to a whole one.
            if air < LEAST_AIR || spare < 2 * LEAST_AIR || best.is_some_and(|b| b.0 >= air) {
                continue;
            }
            let y = down(over.saturating_sub(ink.y0).saturating_add(U >> 1));
            let spot = Spot {
                set,
                at: At::Left,
                x,
                y,
            };
            if sheet.free_by(
                lines,
                &[spot],
                area,
                (clearance, LEAST_AIR.saturating_sub(U)),
            ) {
                best = Some((air, x, y));
            }
        }
        if best.is_some_and(|b| b.0 >= MOST_AIR) {
            break;
        }
    }
    best.map(|(_, x, y)| (x, y))
}

/// Whether a text at `block` stands wholly above the stack, whose upper edge is `top`.
pub(super) fn above(top: &[Point], block: Rect) -> bool {
    super::range::over(top, block.x0, block.x1)
        .min()
        .is_none_or(|edge| block.y1.saturating_add(4 * U) <= edge)
}
