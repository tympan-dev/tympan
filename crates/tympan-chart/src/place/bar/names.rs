//! The names of a bar chart: of its series, on their bars, in a column or in a line of keys,
//! and of its lines and bands.

use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::Rgb8;

use super::job::{Job, Missed, Naming, Styles};
use super::layout::{Layout, right_names};
use super::piles::{Bar, Piles, Scale};
use super::texts::LevelText;
use super::values::{clear_of, outward};
use super::{GAP, KEY};
use crate::place::geometry::{U, up};
use crate::place::groups::series_group;
use crate::place::naming::spread::spread;
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};

/// `set` with its left end at `x` and its capitals centred on `y`: the same baseline for every
/// text of one style, whatever its letters.
pub(super) fn centred<'a>(set: &'a Set, at: At, x: i32, y: i32) -> Spot<'a> {
    Spot {
        set,
        at,
        x,
        y: y.saturating_add(set.cap >> 1),
    }
}

/// A name in the column at the right: the height it is wanted at, what it says in which colour,
/// what it names, and for a series the end of its part and its number, for a leader.
pub(super) type Beside = (i32, Set, Rgb8, ChartPart, Option<(Point, usize)>);

/// Where the names over the first group of standing bars go.
pub(super) struct Over {
    pub(super) line: i32,
    /// The least clear way between neighbouring names that stand on one level.
    pub(super) gap: i32,
    pub(super) zero: i32,
}

/// One name's places, a line each.
pub(super) type Lines = Vec<(At, i32, i32)>;
/// Whether a name may stand at a place.
pub(super) type Free<'a> = dyn Fn(&Set, (At, i32, i32)) -> bool + 'a;

impl Over {
    /// Side by side on one level, each over the middle of its bar, where that leaves `gap`
    /// between neighbours; else each at the height of its own bar, where that parts them. No
    /// places at all where neither does, so that the names go to a line of keys.
    pub(super) fn names(
        &self,
        names: &[Vec<Set>],
        firsts: &[Option<(Bar, i32)>],
        free: &Free<'_>,
    ) -> Vec<Option<Lines>> {
        let none = || names.iter().map(|_| None).collect();
        let Some(bars) = firsts.iter().copied().collect::<Option<Vec<_>>>() else {
            return none();
        };
        let tops: Vec<i32> = bars.iter().map(|(b, end)| (*end).min(b.near)).collect();
        let level = tops.iter().copied().min().unwrap_or(self.zero);
        let wide: Vec<i32> = names
            .iter()
            .map(|rows| rows.iter().map(Set::width).max().unwrap_or(0))
            .collect();
        let tall = names.iter().map(Vec::len).max().unwrap_or(1);
        let apart = self.line.saturating_mul(i32::try_from(tall).unwrap_or(1));
        for own in [false, true] {
            let places: Vec<Lines> = names
                .iter()
                .zip(&bars)
                .zip(&tops)
                .enumerate()
                .map(|(n, ((rows, (bar, _)), &top))| {
                    let top = if own { top } else { level };
                    let at = |side: At, x: i32| -> Lines {
                        (0..rows.len())
                            .rev()
                            .map(|above| {
                                let above = i32::try_from(above).unwrap_or(0);
                                let y = top
                                    .saturating_sub(GAP.saturating_add(8 * U))
                                    .saturating_sub(above.saturating_mul(self.line));
                                (side, x, y)
                            })
                            .collect()
                    };
                    let centred = at(At::Centre, bar.middle());
                    if !own || rows.iter().zip(&centred).all(|(set, &to)| free(set, to)) {
                        return centred;
                    }
                    // At their own heights a pair of names may reach outwards, over the room
                    // between the groups.
                    match (names.len(), n) {
                        (2, 0) => at(At::Right, bar.c1.saturating_sub(3 * U)),
                        (2, _) => at(At::Left, bar.c0.saturating_add(3 * U)),
                        _ => centred,
                    }
                })
                .collect();
            let parted = if own {
                tops.windows(2)
                    .all(|w| matches!(w, [a, b] if a.abs_diff(*b) >= apart.unsigned_abs()))
            } else {
                bars.windows(2).zip(wide.windows(2)).all(|(b, w)| {
                    matches!((b, w), ([(a, _), (b, _)], [wa, wb])
                        if b.middle().saturating_sub(a.middle())
                            >= (wa.saturating_add(*wb) >> 1).saturating_add(self.gap))
                })
            };
            let clear = names
                .iter()
                .zip(&places)
                .all(|(rows, places)| rows.iter().zip(places).all(|(set, &at)| free(set, at)));
            if parted && clear {
                return places.into_iter().map(Some).collect();
            }
        }
        none()
    }
}

/// What the names are placed among.
pub(super) struct Named<'a> {
    pub(super) job: &'a Job<'a>,
    pub(super) piles: &'a Piles,
    pub(super) layout: &'a Layout,
    /// Where each bar's value ends.
    pub(super) value_ends: Vec<i32>,
    pub(super) canvas: Rect,
    pub(super) plot: Rect,
}

/// Places the names of the series: in their keys, in a column at the right, or on their bars.
pub(super) fn series_names(
    named: &Named<'_>,
    sheet: &mut Sheet<'_>,
    names: Vec<Vec<Set>>,
    keys: &[(i32, i32)],
    levels: &mut Vec<LevelText>,
    missed: &mut Missed,
) {
    let job = named.job;
    if job.named() && job.plan.naming == Naming::Key {
        names_in_keys(job, sheet, names, keys);
    } else if right_names(job) {
        names_beside(named, sheet, names, levels, missed);
    } else if job.named() {
        names_on_bars(named, sheet, names, missed);
    }
}

/// Each name beside its square.
pub(super) fn names_in_keys(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    names: Vec<Vec<Set>>,
    keys: &[(i32, i32)],
) {
    let &Job {
        kit,
        styles: Styles { ref hues, .. },
        ref name,
        ..
    } = job;
    let line = up(job.styles.note.line_height);
    for ((n, written), &(x, y)) in names.into_iter().flatten().enumerate().zip(keys) {
        let color = hues.get(n).map_or(kit.palette.ink, |c| c.text);
        let x = x.saturating_add(KEY).saturating_add(6 * U);
        let spot = centred(&written, At::Left, x, y.saturating_add(line >> 1));
        let (at, x, y) = (spot.at, spot.x, spot.y);
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        sheet.label(written, at, x, y, color, Some(0), what);
    }
}

/// Each name beside its part of the last pile, in one column with the lines' names.
pub(super) fn names_beside(
    named: &Named<'_>,
    sheet: &mut Sheet<'_>,
    names: Vec<Vec<Set>>,
    levels: &mut Vec<LevelText>,
    missed: &mut Missed,
) {
    let &Job {
        chart,
        kit,
        styles: Styles { ref hues, .. },
        ref name,
        ..
    } = named.job;
    let Piles { all, values_at, .. } = named.piles;
    let &Layout {
        c_end,
        v_start,
        v_end,
        ..
    } = named.layout;
    // Beside the parts of the last pile, in one column with the lines' names.
    let last = chart.x.values.len().saturating_sub(1);
    let x = c_end.saturating_add(16 * U);
    let mut entries: Vec<Beside> = Vec::new();
    for (n, written) in names.into_iter().flatten().enumerate() {
        let part = all.iter().find(|b| b.series == n && b.row == last);
        let Some(part) = part.filter(|p| p.near != p.far) else {
            missed.name = true;
            continue;
        };
        let y = part.near.saturating_add(part.far) >> 1;
        let color = hues.get(n).map_or(kit.palette.ink, |c| c.text);
        let from = Point {
            x: part.c1.saturating_add(3 * U),
            y,
        };
        entries.push((y, written, color, ChartPart::SeriesName(n), Some((from, n))));
    }
    for (value, written, color, what) in levels.drain(..) {
        let y = values_at.at(value);
        entries.push((y, written, color.text, what, None));
    }
    let ends: Vec<i32> = entries.iter().map(|e| e.0).collect();
    let at = spread(&ends, v_start, v_end);
    for ((_, written, color, what, lead), y) in entries.into_iter().zip(at) {
        if let Some((from, n)) = lead {
            let to = Point {
                x: x.saturating_sub(4 * U),
                y,
            };
            let line_color = hues.get(n).map_or(kit.palette.ink, |c| c.line);
            // Only the last pile has nothing between it and the column.
            if to.x.saturating_sub(from.x) > 4 * U {
                sheet.draw(OpKind::Line {
                    points: vec![from, to],
                    width: U,
                    color: line_color,
                    group: series_group(n),
                });
            }
        }
        let spot = centred(&written, At::Left, x, y);
        let (side, x, y) = (spot.at, spot.x, spot.y);
        sheet.label(
            written,
            side,
            x,
            y,
            color,
            Some(0),
            ItemRef::Chart(name.clone(), what),
        );
    }
}

/// Each name by its bar of the first group.
pub(super) fn names_on_bars(
    named: &Named<'_>,
    sheet: &mut Sheet<'_>,
    names: Vec<Vec<Set>>,
    missed: &mut Missed,
) {
    let &Job {
        kit,
        turn,
        stack,
        styles: Styles {
            ref strong,
            ref hues,
            ..
        },
        ref name,
        ..
    } = named.job;
    let &Piles {
        ref all,
        ref shapes,
        zero,
        ..
    } = named.piles;
    let line = up(named.job.styles.note.line_height);
    let (value_ends, plot) = (&named.value_ends, named.plot);
    let lines = Obstacles::of(&sheet.ops, named.canvas.x1);
    // Each name's bar of the first group, with where its value ends.
    let firsts: Vec<Option<(Bar, i32)>> = (0..names.len())
        .map(|n| {
            let k = all.iter().position(|b| b.series == n && b.row == 0)?;
            let bar = *all.get(k)?;
            Some((bar, value_ends.get(k).copied().unwrap_or(bar.far)))
        })
        .collect();
    let free = |set: &Set, (at, x, y): (At, i32, i32)| {
        let spot = Spot { set, at, x, y };
        clear_of(shapes, spot.ink()) && sheet.free(&lines, std::slice::from_ref(&spot), plot, U)
    };
    let spots: Vec<Option<Lines>> = if stack {
        names_over_parts(&names, &firsts, line, &free)
    } else if turn.across {
        names_past_ends(&names, &firsts, &named.piles.values_at, &free)
    } else {
        let gap = strong.size.saturating_mul(3).div_euclid(2);
        let over = Over { line, gap, zero };
        over.names(&names, &firsts, &free)
    };
    for ((n, rows), spots) in names.into_iter().enumerate().zip(spots) {
        let Some(spots) = spots else {
            missed.name = true;
            continue;
        };
        let color = hues.get(n).map_or(kit.palette.ink, |c| c.text);
        for (written, (at, x, y)) in rows.into_iter().zip(spots) {
            let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
            sheet.label(written, at, x, y, color, Some(0), what);
        }
    }
}

/// Over its part of the first pile, lying.
pub(super) fn names_over_parts(
    names: &[Vec<Set>],
    firsts: &[Option<(Bar, i32)>],
    line: i32,
    free: &Free<'_>,
) -> Vec<Option<Lines>> {
    names
        .iter()
        .zip(firsts)
        .map(|(rows, first)| {
            let (bar, _) = (*first)?;
            let x = bar.near.saturating_add(bar.far) >> 1;
            let y = bar.c0.saturating_sub((line >> 1).saturating_add(6 * U));
            let wide = bar.far.saturating_sub(bar.near).saturating_abs();
            rows.iter()
                .map(|w| {
                    let spot = centred(w, At::Centre, x, y);
                    let at = (spot.at, spot.x, spot.y);
                    (w.width() <= wide && free(w, at)).then_some(at)
                })
                .collect()
        })
        .collect()
}

/// Past the end of its bar of the first group, where the bars lie.
pub(super) fn names_past_ends(
    names: &[Vec<Set>],
    firsts: &[Option<(Bar, i32)>],
    values_at: &Scale,
    free: &Free<'_>,
) -> Vec<Option<Lines>> {
    names
        .iter()
        .zip(firsts)
        .map(|(rows, first)| {
            let (bar, end) = (*first)?;
            let x = end.saturating_add(GAP.saturating_mul(outward(values_at, &bar)));
            let side = if outward(values_at, &bar) > 0 {
                At::Left
            } else {
                At::Right
            };
            rows.iter()
                .map(|w| {
                    let spot = centred(w, side, x, bar.middle());
                    let at = (spot.at, spot.x, spot.y);
                    free(w, at).then_some(at)
                })
                .collect()
        })
        .collect()
}

/// Names the lines and bands that no column took: at the right of standing bars, over lying
/// ones.
pub(super) fn level_names(named: &Named<'_>, sheet: &mut Sheet<'_>, mut levels: Vec<LevelText>) {
    let &Job {
        turn,
        stack,
        right,
        ref name,
        ..
    } = named.job;
    let values_at = &named.piles.values_at;
    let &Layout {
        c_start,
        c_end,
        v_start,
        v_end,
        ..
    } = named.layout;
    let line = up(named.job.styles.note.line_height);
    let plan = named.job.plan;
    let named = named.job.named();
    // Names of lines and bands left: at the right of standing bars, over lying ones.
    if !levels.is_empty() && !turn.across {
        let x = c_end.saturating_add(16 * U);
        let ends: Vec<i32> = levels.iter().map(|l| values_at.at(l.0)).collect();
        let at = spread(&ends, v_start, v_end);
        for ((_, written, color, part), y) in levels.drain(..).zip(at) {
            let spot = centred(&written, At::Left, x, y);
            let (side, x, y) = (spot.at, spot.x, spot.y);
            let what = ItemRef::Chart(name.clone(), part);
            sheet.label(written, side, x, y, color.text, Some(0), what);
        }
    }
    levels.sort_by_key(|l| l.0);
    let rows = i32::try_from(levels.len()).unwrap_or(0);
    for (row, (value, written, color, part)) in levels.into_iter().enumerate() {
        let row = i32::try_from(row).unwrap_or(0);
        let up_from = rows.saturating_sub(row);
        let pile = if stack && named && plan.naming != Naming::Key {
            line
        } else {
            0
        };
        let y = c_start
            .saturating_sub(pile)
            .saturating_sub(up_from.saturating_mul(line))
            .saturating_add(line >> 1);
        let x = values_at.at(value);
        let side = if x.saturating_add(written.width() >> 1) > right {
            At::Right
        } else {
            At::Centre
        };
        let spot = centred(&written, side, x, y);
        let (side, x, y) = (spot.at, spot.x, spot.y);
        let what = ItemRef::Chart(name.clone(), part);
        sheet.label(written, side, x, y, color.text, Some(0), what);
    }
}
