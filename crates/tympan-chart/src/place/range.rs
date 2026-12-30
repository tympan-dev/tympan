//! A range between two columns: its fill, and the place of its name inside it ([charts RFC,
//! "Area"]).
//!
//! [charts RFC, "Area"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#area

use crate::place::area;
use crate::place::geometry::{U, down, grown, mix, stretches};
use crate::place::groups::GRID;
use crate::place::look::FINE_LINE;
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};
use tympan_model::chart::Ranged;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{ColorRole, Rgb8};

/// The fills of `steps` ranges inside one another, the widest first: even steps from the paper to
/// the deepest tint that quiet text can be read on, which a range by itself has.
#[must_use]
pub fn tints(paper: Rgb8, hue: ColorRole, steps: usize) -> Vec<Rgb8> {
    let of = u32::try_from(steps).unwrap_or(1).max(1);
    let step = |n: u32| area::TINT.saturating_mul(n).div_euclid(of);
    (1..=of).map(|n| mix(paper, hue.line, step(n))).collect()
}

/// The ranges that hold range `n`, the narrowest first.
pub(super) fn holders(ranges: &[Ranged], n: usize) -> impl Iterator<Item = usize> + '_ {
    let up = |n: usize| ranges.get(n).and_then(|r| r.inside);
    std::iter::successors(up(n), move |&n| up(n))
}

/// The step of range `n` among those inside one another, the widest having none before it, and
/// how many steps there are from the widest to the narrowest in it.
pub(super) fn step(ranges: &[Ranged], n: usize) -> (usize, usize) {
    let widest = |n: usize| holders(ranges, n).last().unwrap_or(n);
    let deep = |n: usize| holders(ranges, n).count();
    let of = (0..ranges.len()).filter(|&m| widest(m) == widest(n));
    let most = of.map(deep).max().unwrap_or(0);
    (deep(n), most.saturating_add(1))
}

/// An unbroken run of a range: its upper edge and its lower, a point of each at every row.
pub(super) struct Run {
    pub(super) upper: Vec<Point>,
    pub(super) lower: Vec<Point>,
}

/// The unbroken runs of a range: a row without both its ends breaks it.
pub(super) fn runs(
    points: &[i128],
    range: &Ranged,
    place_x: impl Fn(i128) -> i32,
    place_y: impl Fn(i128) -> i32,
) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut open: Option<Run> = None;
    for (at, row) in points.iter().zip(&range.rows) {
        let Some((low, high)) = row else {
            runs.extend(open.take());
            continue;
        };
        let x = place_x(*at);
        let run = open.get_or_insert_with(|| Run {
            upper: Vec::new(),
            lower: Vec::new(),
        });
        let point = |y: i128| Point { x, y: place_y(y) };
        run.upper.push(point(high.parts()));
        run.lower.push(point(low.parts()));
    }
    runs.extend(open);
    runs
}

impl Run {
    /// What is drawn: the fill, or for a row with none beside it, which has no width to fill, an
    /// upright line, the heavier the more ranges hold this one.
    pub(super) fn op(&self, fill: Rgb8, line: Rgb8, group: usize, held: usize) -> Op {
        let heavier = i32::try_from(held).unwrap_or(0).saturating_add(1);
        let kind = match (self.upper.as_slice(), self.lower.as_slice()) {
            ([high], [low]) => OpKind::Line {
                points: vec![*high, *low],
                width: FINE_LINE.saturating_mul(heavier),
                color: line,
                group,
            },
            _ => OpKind::Area {
                upper: self.upper.clone(),
                lower: self.lower.clone(),
                fill,
                group,
            },
        };
        Op {
            item: 0,
            parts: false,
            kind,
        }
    }

    /// The middle of its last row.
    pub(super) fn end(&self) -> Option<Point> {
        let (high, low) = (self.upper.last()?, self.lower.last()?);
        Some(Point {
            x: high.x,
            y: high.y.midpoint(low.y),
        })
    }

    /// The middle of a part of its last row that neither a range inside it nor one of `lines`,
    /// heights there, takes: the highest that is at least half as tall as the tallest, so that
    /// the names of ranges about one line stand in one order.
    pub(super) fn open_end(&self, inner: &[&Run], lines: &[i32]) -> Option<Point> {
        let (high, low) = (self.upper.last()?, self.lower.last()?);
        let ends = inner.iter().filter_map(|r| {
            let (top, foot) = (r.upper.last()?, r.lower.last()?);
            (top.x == high.x).then_some((top.y, foot.y))
        });
        let mut taken: Vec<(i32, i32)> = ends.chain(lines.iter().map(|&y| (y, y))).collect();
        taken.sort_unstable();
        let mut from = high.y;
        let mut open = Vec::new();
        for (top, foot) in taken.into_iter().chain([(low.y, low.y)]) {
            let to = top.min(low.y);
            open.push((to.saturating_sub(from), from.midpoint(to)));
            from = from.max(foot);
        }
        let tallest = open.iter().map(|o| o.0).max().filter(|&t| t > 0);
        let first = tallest.and_then(|t| open.iter().find(|o| o.0 >= t.div_euclid(2).max(1)));
        Some(Point {
            x: high.x,
            y: first.map_or(high.y.midpoint(low.y), |o| o.1),
        })
    }

    /// Whether any of the range lies in `block`.
    fn meets(&self, block: Rect) -> bool {
        let (Some(first), Some(last)) = (self.upper.first(), self.upper.last()) else {
            return false;
        };
        let (left, right) = (block.x0.max(first.x), block.x1.min(last.x));
        if left > right {
            return false;
        }
        let top = over(&self.upper, left, right).min().unwrap_or(first.y);
        let foot = over(&self.lower, left, right).max().unwrap_or(first.y);
        top < block.y1 && block.y0 < foot
    }

    /// The highest and the lowest y that are inside the range all the way from `left` to
    /// `right`; `None` where the run does not reach that far.
    pub(super) fn room(&self, left: i32, right: i32) -> Option<(i32, i32)> {
        let (first, last) = (self.upper.first()?.x, self.upper.last()?.x);
        if left < first || right > last {
            return None;
        }
        let top = over(&self.upper, left, right).max()?;
        let foot = over(&self.lower, left, right).min()?;
        Some((top, foot))
    }
}

/// The heights of an edge at its points between `left` and `right` and at both of those.
pub(super) fn over(edge: &[Point], left: i32, right: i32) -> impl Iterator<Item = i32> + '_ {
    let from = edge.partition_point(|p| p.x < left);
    let to = edge.partition_point(|p| p.x <= right);
    let inside = edge.get(from..to).unwrap_or_default();
    let ends = [(from, left), (to, right)].into_iter();
    let ends = ends.filter_map(|(next, x)| {
        let (a, b) = (edge.get(next.checked_sub(1)?)?, edge.get(next)?);
        let of = |v: i32, w: i32| i64::from(v).saturating_sub(i64::from(w));
        let rise = of(b.y, a.y).saturating_mul(of(x, a.x));
        let by = rise.checked_div(of(b.x, a.x))?;
        i32::try_from(i64::from(a.y).saturating_add(by)).ok()
    });
    inside.iter().map(|p| p.y).chain(ends)
}

/// The air a name is given on every side of it, in units: the most that some place has.
const AIR: [i32; 7] = [20, 17, 14, 12, 10, 8, 6];

/// Where a range's name stands inside it: the place with most air, and of those the first from
/// the left. `lines` are the lines it must keep clear of, the gridlines not among them, and
/// `inner` the ranges inside this one, on whose tint it would be taken for their name.
pub(super) fn name_place(
    sheet: &Sheet<'_>,
    lines: &Obstacles,
    set: &Set,
    (runs, inner): (&[Run], &[&Run]),
    area: Rect,
    clearance: i32,
) -> Option<(i32, i32)> {
    let ink = set.line.unfitted;
    let past = area.x1.saturating_sub(8 * U).saturating_sub(set.width());
    let step = usize::try_from(4 * U).unwrap_or(1);
    AIR.iter().find_map(|&air| {
        let air = air.saturating_mul(U);
        (area.x0.saturating_add(8 * U)..past)
            .step_by(step)
            .find_map(|x| {
                let x = down(x);
                let left = x.saturating_add(ink.x0).saturating_sub(air);
                let right = x.saturating_add(ink.x1).saturating_add(air);
                let (top, foot) = runs.iter().find_map(|r| r.room(left, right))?;
                let highest = top.saturating_add(air).saturating_sub(ink.y0);
                let lowest = down(foot.saturating_sub(air).saturating_sub(ink.y1));
                let rows = (0..)
                    .map(|n: i32| lowest.saturating_sub(n.saturating_mul(2 * U)))
                    .take_while(|&y| y >= highest);
                rows.map(|y| (x, y)).find(|&(x, y)| {
                    let spot = Spot {
                        set,
                        at: At::Left,
                        x,
                        y,
                    };
                    let block = grown(spot.ink(), air);
                    !inner.iter().any(|r| r.meets(block))
                        && sheet.free_by(lines, &[spot], area, (clearance, air))
                })
            })
    })
}

/// Where the name of a range that ends early stands when there is no room in it: beside its end,
/// or else over or under it, as near its end as may be, and never on one of the `others`. It
/// needs no leader there.
pub(super) fn beside(
    sheet: &Sheet<'_>,
    lines: &Obstacles,
    set: &Set,
    (runs, others): (&[Run], &[&Run]),
    area: Rect,
    clearance: i32,
) -> Option<(i32, i32)> {
    let last = runs.last()?;
    let (first, end) = (last.upper.first()?.x, last.end()?);
    let ink = set.line.unfitted;
    let tall = ink.y1.saturating_sub(ink.y0);
    let air = 6 * U;
    let level = end.y.saturating_sub(tall >> 1).saturating_sub(ink.y0);
    let after = [(end.x.saturating_add(10 * U), level)].into_iter();
    let from = end.x.saturating_sub(set.width() >> 1);
    let steps = from.saturating_sub(first).max(0).div_euclid(4 * U);
    let along = (0..=steps).flat_map(|n| {
        let x = down(from.saturating_sub(n.saturating_mul(4 * U)));
        let (left, right) = (x.saturating_add(ink.x0), x.saturating_add(ink.x1));
        let top = over(&last.upper, left, right).min().unwrap_or(end.y);
        let foot = over(&last.lower, left, right).max().unwrap_or(end.y);
        [
            (x, down(top.saturating_sub(air).saturating_sub(ink.y1))),
            (x, down(foot.saturating_add(air + U).saturating_sub(ink.y0))),
        ]
    });
    after.chain(along).find(|&(x, y)| {
        let spot = Spot {
            set,
            at: At::Left,
            x,
            y,
        };
        let air = air.saturating_sub(U);
        let block = grown(spot.ink(), air);
        !others.iter().any(|r| r.meets(block))
            && sheet.free_by(lines, &[spot], area, (clearance, air))
    })
}

/// Whether an entry is a light gridline, `base` being the height of the axis.
pub(super) fn is_grid(op: &Op, base: i32) -> bool {
    matches!(&op.kind, OpKind::Rule { from, to, group: GRID, .. }
        if from.y == to.y && from.y != base)
}

/// Breaks the gridlines nearer than `air` to the name just placed.
pub(super) fn give_way(sheet: &mut Sheet<'_>, base: i32, air: i32) {
    let Some(name) = sheet.items.last().map(|i| i.rect) else {
        return;
    };
    let name = grown(name, air);
    let taken = (name.x0, name.x1);
    let mut ops = Vec::with_capacity(sheet.ops.len().saturating_add(4));
    for op in sheet.ops.drain(..) {
        let near = is_grid(&op, base);
        if let OpKind::Rule {
            from,
            to,
            width,
            color,
            group,
            dash,
        } = op.kind
            && near
            && name.y0 < from.y
            && from.y < name.y1
        {
            for (start, end) in stretches(from.x, to.x, vec![taken]) {
                ops.push(Op {
                    item: op.item,
                    parts: false,
                    kind: OpKind::Rule {
                        from: Point { x: start, ..from },
                        to: Point { x: end, ..to },
                        width,
                        color,
                        group,
                        dash,
                    },
                });
            }
        } else {
            ops.push(op);
        }
    }
    sheet.ops = ops;
}
