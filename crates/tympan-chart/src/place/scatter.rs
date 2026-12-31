//! Scatter charts: a point for each value, which no line joins. The x axis is computed here, and
//! so are the keys that name the groups, since a cloud of points has no end to name it at.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::chart::{Chart, Kind, Number, XColumn};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{ColorRole, Kit, Rgb8, TextStyle};

use crate::place::frame::too_wide;
use crate::place::geometry::{U, down, mix, up};
use crate::place::sheet::{At, Set, Sheet};
use crate::place::words::series_name;
use crate::scale::{self, Tick};

/// The radius of a point among few and among many, and how many those are. Between the two it
/// shrinks evenly with each doubling, so that a few rows more never make another chart.
const LARGE: i32 = 4608;
const SMALL: i32 = 2560;
const FEW: i128 = 100;
const MANY: i128 = 1600;
/// The paper round a point, so that one that lies over another is seen to.
const RING: i32 = U;
/// The share of the points that others hide, in percent, from which the paper round each gives
/// way to deeper tones, and at which it has: in a crowd it hides more than it parts.
const LOOSE: usize = 10;
const DENSE: usize = 60;
/// From the ends of an axis of times, which are the first and last row, to the plot's edges.
const INSET: i32 = 10 * U;

/// Whether the chart is one of points.
pub(crate) fn is(chart: &Chart) -> bool {
    chart.kind == Kind::Scatter
}

/// The last group whose points a leader may cross. A point in a crowd can be named in no other
/// way than by a leader over its neighbours; in any other chart a leader crosses none.
pub(crate) fn crossed(chart: &Chart) -> usize {
    if is(chart) { chart.series.len() } else { 0 }
}

/// The x axis of a plot.
pub(super) struct Axis {
    /// The points at its two ends, and where each stands from the plot's edge.
    pub(super) low: i128,
    pub(super) high: i128,
    pub(super) inset: i32,
    pub(super) ticks: Vec<Tick>,
    /// The places between the ticks of a logarithmic axis.
    pub(super) minor: Vec<i128>,
    pub(super) log: bool,
}

impl Axis {
    /// The axis over the points of `chart`, which hold at least one: round numbers beyond the
    /// least and the greatest, or for times those two themselves.
    pub(super) fn of(chart: &Chart, points: &[i128], most: usize) -> Axis {
        let least = points.iter().min().copied().unwrap_or(0);
        let greatest = points.iter().max().copied().unwrap_or(0);
        let plain = Axis {
            low: least,
            high: greatest,
            inset: 0,
            ticks: Vec::new(),
            minor: Vec::new(),
            log: false,
        };
        if !is(chart) {
            return Axis {
                ticks: scale::x_ticks(&chart.x.values, most),
                ..plain
            };
        }
        if !matches!(chart.x.values, XColumn::Numbers(_)) {
            return Axis {
                inset: INSET,
                ticks: scale::x_ticks(&chart.x.values, most),
                ..plain
            };
        }
        if chart.x.log {
            let (low, high) = scale::log_ends(least, greatest);
            let at = scale::log_ticks(low, high);
            return Axis {
                low,
                high,
                minor: scale::log_minor(low, high, &at),
                ticks: scale::written(&at),
                log: true,
                ..plain
            };
        }
        let one = Number::ONE.parts();
        let (least, greatest) = if least == greatest {
            (least.saturating_sub(one), greatest.saturating_add(one))
        } else {
            (least, greatest)
        };
        let steps = i128::try_from(most.max(2)).unwrap_or(2).saturating_sub(1);
        let grain = scale::grain(points.iter().copied());
        let step = scale::step((least, greatest), true, true, steps, grain).max(1);
        let low = least.div_euclid(step).saturating_mul(step);
        let high = scale::up(greatest, step).saturating_mul(step);
        Axis {
            low,
            high,
            ticks: scale::numbers(low, high, step),
            ..plain
        }
    }

    /// Where the point `v` falls between the plot's edges.
    pub(super) fn place(&self, v: i128, (x0, x1): (i32, i32)) -> i32 {
        let of = |v: i128| if self.log { scale::log(v) } else { v };
        let from = x0.saturating_add(self.inset);
        let wide = x1.saturating_sub(self.inset).saturating_sub(from);
        scale::along(of(v), of(self.low), of(self.high), wide)
            .map_or(from, |d| from.saturating_add(d))
    }
}

/// How the points of a chart are drawn.
#[derive(Clone, Copy)]
pub(super) struct Look {
    radius: i32,
    /// How far the paper round a point reaches past it.
    ring: i32,
    /// How deep the tones of a crowd go, in percent.
    depth: u32,
    /// The height of the x axis, whose line no paper cuts.
    axis: i32,
}

impl Look {
    fn of(points: &[Point], axis: i32) -> Look {
        let log = |n: i128| scale::log(n);
        let count = i128::try_from(points.len()).unwrap_or(MANY);
        let past = log(count.clamp(FEW, MANY)).saturating_sub(log(FEW));
        let whole = log(MANY).saturating_sub(log(FEW));
        let less = scale::along(past, 0, whole, LARGE.saturating_sub(SMALL)).unwrap_or(0);
        let radius = LARGE.saturating_sub(less);
        let ringed: Vec<Drawn> = points
            .iter()
            .map(|&at| Drawn {
                at,
                radius,
                reach: radius.saturating_add(RING),
            })
            .collect();
        let hundred = hidden(&ringed).saturating_mul(100);
        let share = hundred.checked_div(points.len()).unwrap_or(0);
        let past = share.clamp(LOOSE, DENSE).saturating_sub(LOOSE);
        let depth = past
            .saturating_mul(100)
            .div_euclid(DENSE.saturating_sub(LOOSE));
        let depth = i32::try_from(depth).unwrap_or(100);
        let left = 100_i32.saturating_sub(depth);
        Look {
            radius,
            ring: RING.saturating_mul(left).div_euclid(100),
            depth: depth.unsigned_abs(),
            axis,
        }
    }

    /// Of a marked point: a little larger, and always parted from what is under it.
    pub(super) fn marked(self) -> Look {
        Look {
            radius: self.radius.saturating_add(U),
            ring: RING,
            ..self
        }
    }

    /// Draws a point.
    pub(super) fn point(
        self,
        sheet: &mut Sheet<'_>,
        centre: Point,
        group: usize,
        (color, paper): (Rgb8, Rgb8),
    ) {
        let reach = self.radius.saturating_add(self.ring);
        let line = reach.saturating_add(U);
        let clear = self.axis.saturating_sub(centre.y).saturating_abs() > line;
        if self.ring > 0 && clear {
            sheet.part(OpKind::Dot {
                centre,
                radius: reach,
                color: paper,
                group,
            });
        }
        sheet.draw(OpKind::Dot {
            centre,
            radius: self.radius,
            color,
            group,
        });
    }
}

/// A point as drawn: its middle, its radius, and how far round its middle it hides what is
/// under it, which is more where it has paper round it.
#[derive(Clone, Copy)]
pub(crate) struct Drawn {
    at: Point,
    radius: i32,
    reach: i32,
}

/// The points of a scatter chart, the lowest first; those of its keys are none.
pub(crate) fn drawn(chart: &Chart, ops: &[Op]) -> Vec<Drawn> {
    let mut all: Vec<(Drawn, usize)> = Vec::new();
    for op in ops {
        let OpKind::Dot {
            centre,
            radius,
            group,
            ..
        } = &op.kind
        else {
            continue;
        };
        if *group == crate::place::groups::GRID {
            continue;
        }
        let dot = Drawn {
            at: *centre,
            radius: *radius,
            reach: *radius,
        };
        match all.last_mut() {
            // The paper round a point is drawn right before it, larger.
            Some((ring, of)) if *of == *group && ring.at == dot.at && ring.radius > dot.radius => {
                ring.radius = dot.radius;
            }
            _ => all.push((dot, *group)),
        }
    }
    // A point that two marks name is drawn for each, and is one.
    let mut seen = BTreeSet::new();
    all.retain(|(_, group)| {
        let mark = chart
            .overlays
            .marks
            .iter()
            .enumerate()
            .find(|(n, _)| crate::place::groups::mark_group(chart, *n) == *group);
        mark.is_none_or(|(_, m)| seen.insert((m.row, m.series)))
    });
    all.into_iter().map(|(dot, _)| dot).collect()
}

/// The colour a series' points have, as the first of them is drawn.
pub(crate) fn color_of(ops: &[Op], group: usize) -> Option<Rgb8> {
    let dots = ops.iter().filter_map(|op| match &op.kind {
        OpKind::Dot {
            centre,
            color,
            group: of,
            ..
        } if *of == group => Some((*centre, *color)),
        OpKind::Dot { .. }
        | OpKind::Line { .. }
        | OpKind::Rule { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    });
    let first = dots.clone().next()?;
    // The paper round it is drawn right before it.
    dots.take(2).filter(|d| d.0 == first.0).map(|d| d.1).last()
}

/// How many points are hidden: less than a quarter of each shows from under those drawn after
/// it, by the places of a grid of seven by seven that lie on it.
pub(crate) fn hidden(points: &[Drawn]) -> usize {
    let most = points.iter().map(|p| p.reach).max().unwrap_or(1).max(1);
    let side = most.saturating_mul(2);
    let cell = |p: Point| {
        let of = |v: i32| v.checked_div_euclid(side).unwrap_or(0);
        (of(p.x), of(p.y))
    };
    let mut cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (n, p) in points.iter().enumerate() {
        cells.entry(cell(p.at)).or_default().push(n);
    }
    let within = |(x, y): (i32, i32), radius: i32| {
        let (x, y, r) = (i64::from(x), i64::from(y), i64::from(radius));
        x.saturating_mul(x).saturating_add(y.saturating_mul(y)) <= r.saturating_mul(r)
    };
    let covered = |n: usize, p: &Drawn| {
        let seventh = |k: i32| k.saturating_mul(p.radius).saturating_mul(2).div_euclid(7);
        let mut open: Vec<(i32, i32)> = (-3..=3)
            .flat_map(|x| (-3..=3).map(move |y| (seventh(x), seventh(y))))
            .filter(|&at| within(at, p.radius))
            .collect();
        let all = open.len();
        let (cx, cy) = cell(p.at);
        let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y)));
        for (x, y) in around {
            let near = cells.get(&(cx.saturating_add(x), cy.saturating_add(y)));
            for &m in near.into_iter().flatten().rev().take_while(|&&m| m > n) {
                let Some(over) = points.get(m) else { continue };
                let (dx, dy) = (
                    p.at.x.saturating_sub(over.at.x),
                    p.at.y.saturating_sub(over.at.y),
                );
                open.retain(|&(x, y)| {
                    !within((x.saturating_add(dx), y.saturating_add(dy)), over.reach)
                });
                if open.len().saturating_mul(4) < all {
                    return true;
                }
            }
        }
        false
    };
    let all = points.iter().enumerate();
    all.filter(|(n, p)| covered(*n, p)).count()
}

/// Draws every point that no mark names; the marked ones are drawn after them all, in the look
/// that is returned. The series take turns in the order of their rows, each as often as it has
/// points, so that none lies over another as a whole however the rows are sorted.
pub(super) fn cloud(
    sheet: &mut Sheet<'_>,
    chart: &Chart,
    points: &[i128],
    (place_x, place_y, axis): (&impl Fn(i128) -> i32, &impl Fn(i128) -> i32, i32),
    colors: (&[ColorRole], Rgb8, Rgb8),
) -> Look {
    let marked: BTreeSet<(usize, usize)> = chart
        .overlays
        .marks
        .iter()
        .map(|m| (m.row, m.series))
        .collect();
    let mut all = Vec::new();
    for (n, series) in chart.series.iter().enumerate() {
        let rows = series.values.iter().zip(points).enumerate();
        let held = rows.filter_map(|(row, (value, x))| Some((row, (*value)?, *x)));
        let count = i128::try_from(held.clone().count()).unwrap_or(1).max(1);
        for (turn, (row, value, x)) in held.enumerate() {
            let turn = i128::try_from(turn).unwrap_or(0);
            let half = turn.saturating_mul(2).saturating_add(1);
            let turn = half.saturating_mul(1 << 32).checked_div(count);
            let at = Point {
                x: place_x(x),
                y: place_y(value.parts()),
            };
            all.push((turn, n, row, at));
        }
    }
    all.sort_by_key(|&(turn, n, ..)| (turn, n));
    let places: Vec<Point> = all.iter().map(|&(.., at)| at).collect();
    let look = Look::of(&places, axis);
    // Of several series the colour says which one a point is of, and tones would bring them
    // together: only a lone series has them.
    let alone = chart.series.len() == 1 && look.depth > 0;
    let steps = if alone {
        crowding(&places, look.radius)
    } else {
        vec![0; places.len()]
    };
    let (hues, ink, paper) = colors;
    for (step, (_, n, row, at)) in steps.into_iter().zip(all) {
        let Some(hue) = hues.get(n) else { continue };
        if marked.contains(&(row, n)) {
            continue;
        }
        let deep = tones(*hue, ink).get(step).copied();
        let color = mix(hue.line, deep.unwrap_or(hue.line), look.depth);
        look.point(
            sheet,
            at,
            crate::place::groups::series_group(n),
            (color, paper),
        );
    }
    look
}

/// How many together have the last tone at least.
const DEEPEST: usize = 8;

/// The tones of the points of a hue, from a lone one's to the deepest of a crowd: from the hue
/// away from the paper, towards the ink.
#[must_use]
pub fn tones(hue: ColorRole, ink: Rgb8) -> [Rgb8; 3] {
    let deepest = mix(hue.text, ink, 70);
    [hue.line, mix(hue.line, deepest, 60), deepest]
}

/// The step of each point among the [`tones`], by the logarithm of how many are about it. A lone
/// point has the first.
fn crowding(points: &[Point], radius: i32) -> Vec<usize> {
    let cell = |p: Point| {
        let of = |v: i32| v.checked_div_euclid(radius).unwrap_or(0);
        (of(p.x), of(p.y))
    };
    let mut cells: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for &at in points {
        let count = cells.entry(cell(at)).or_default();
        *count = count.saturating_add(1);
    }
    let around = |at: Point| -> usize {
        let (x, y) = cell(at);
        let near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)));
        near.filter_map(|(dx, dy)| cells.get(&(x.saturating_add(dx), y.saturating_add(dy))))
            .sum()
    };
    let counts: Vec<usize> = points.iter().map(|&at| around(at)).collect();
    let log = |n: usize| scale::log(i128::try_from(n).unwrap_or(1));
    let most = log(counts.iter().copied().max().unwrap_or(1).max(DEEPEST)).max(1);
    let step = |count: usize| {
        let twice = log(count).saturating_mul(2).saturating_add(most >> 1);
        usize::try_from(twice.div_euclid(most)).unwrap_or(0)
    };
    counts.into_iter().map(step).collect()
}

/// The line of keys over the points of several series: a point and the name of each.
pub(super) struct Keys {
    /// Each series with its name and the place of its key.
    all: Vec<(usize, Set, Point)>,
    /// The top of the line, and where the rest of the chart starts below it.
    room: Option<(i32, i32)>,
    line: i32,
}

/// Sets the keys below `top`, where the title and subtitle end, between the sides of the box.
pub(super) fn keys(
    sheet: &Sheet<'_>,
    (figure, chart, kit): (&Figure, &Chart, &Kit),
    (strong, note): (&TextStyle, &TextStyle),
    top: i32,
    (left, right): (i32, i32),
) -> Result<Keys, Vec<Diagnostic>> {
    let line = up(note.line_height);
    let mut keys = Keys {
        all: Vec::new(),
        room: None,
        line,
    };
    if !is(chart) || chart.series.len() < 2 {
        return Ok(keys);
    }
    let gap = up(kit.spacing.title_gap);
    // Without a subtitle there is only the title to sit under, whose capitals are large: half
    // the gap stays.
    let under = match &chart.subtitle {
        Some(_) => gap,
        None if top > kit.spacing.margin.top => gap >> 1,
        None => 0,
    };
    let start = top.saturating_sub(under).saturating_add(12 * U);
    let (mut x, mut y) = (left, start);
    let named = chart.series.iter().enumerate().filter(|(_, s)| s.end_label);
    for (n, series) in named {
        let shown = series_name(figure, series);
        let set = sheet
            .set(&shown.value, strong, &shown.path, shown.span)
            .map_err(|d| vec![d])?;
        let wide = set.width().saturating_add(KEY);
        if wide > right.saturating_sub(left) {
            let at = (shown.path.as_str(), shown.span);
            let across = right.saturating_sub(left);
            return Err(vec![too_wide(figure, at, wide, across, false)]);
        }
        if x > left && x.saturating_add(wide) > right {
            x = left;
            y = y.saturating_add(line);
        }
        keys.all.push((n, set, Point { x, y }));
        x = x.saturating_add(wide).saturating_add(18 * U);
    }
    if !keys.all.is_empty() {
        let below = y.saturating_add(line).saturating_add(gap);
        keys.room = Some((down(start), below.saturating_sub(4 * U)));
    }
    Ok(keys)
}

/// From the left of a key's point to its name.
const KEY: i32 = 15 * U;

impl Keys {
    /// Where the chart's box starts, and where what stands in it below the keys does.
    pub(super) fn span(&self, top: i32) -> (i32, i32) {
        self.room.unwrap_or((top, top))
    }

    pub(super) fn draw(self, sheet: &mut Sheet<'_>, chart: &Chart, hues: &[ColorRole]) {
        let name = &chart.name.value;
        for (n, set, at) in self.all {
            let Some(hue) = hues.get(n) else { continue };
            let middle = at.y.saturating_add(self.line >> 1);
            // Of the gridlines' group: it is no point of the data.
            sheet.draw(OpKind::Dot {
                centre: Point {
                    x: at.x.saturating_add(LARGE),
                    y: middle,
                },
                radius: LARGE,
                color: hue.line,
                group: crate::place::groups::GRID,
            });
            let baseline = middle.saturating_add(set.line.unfitted.y0.saturating_abs() >> 1);
            let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
            let x = at.x.saturating_add(KEY);
            sheet.label(set, At::Left, x, baseline, hue.text, Some(0), what);
        }
    }
}
