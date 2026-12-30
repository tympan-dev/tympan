//! The values of a bar chart: each past its bar's end or within it, and the totals of piles.

use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};

use super::GAP;
use super::job::{Counts, Job, Missed, Styles};
use super::names::centred;
use super::piles::{Bar, Piles, Scale};
use crate::place::geometry::{U, grown, overlap};
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};
use crate::stroke;

/// Whether `block` stands wholly outside every fill.
pub(super) fn clear_of(fills: &[Rect], block: Rect) -> bool {
    let room = grown(block, stroke::INK_GAP);
    fills.iter().all(|&f| !overlap(room, f))
}

/// Whether `block` stands wholly inside `fill`: with half its height clear on either side of
/// it, and a little above and below.
pub(super) fn within(fill: Rect, block: Rect) -> bool {
    let side = (block.y1.saturating_sub(block.y0) >> 1).max(2 * U);
    let mut room = grown(block, 2 * U);
    room.x0 = block.x0.saturating_sub(side);
    room.x1 = block.x1.saturating_add(side);
    room.x0 >= fill.x0 && room.x1 <= fill.x1 && room.y0 >= fill.y0 && room.y1 <= fill.y1
}

/// The coordinate towards which a bar's end points, along the values.
pub(super) fn outward(values_at: &Scale, bar: &Bar) -> i32 {
    let grows = bar.value.parts() >= 0;
    if grows == values_at.upward { -1 } else { 1 }
}

/// Where values are tried against: the bars, the lines drawn and the chart's frame.
pub(super) struct Ground<'a> {
    pub(super) job: &'a Job<'a>,
    pub(super) piles: &'a Piles,
    pub(super) lines: Obstacles,
    pub(super) plot: Rect,
}

/// The values as placed.
pub(super) struct Written {
    /// Where each bar's value ends, or the bar where it has none past it.
    pub(super) ends: Vec<i32>,
    /// Whether a value is written inside a bar.
    pub(super) inside: bool,
}

/// Places the value of each bar and the total of each pile.
pub(super) fn values(
    ground: &Ground<'_>,
    sheet: &mut Sheet<'_>,
    words: (Vec<Set>, Vec<Option<(Set, bool)>>),
    missed: &mut Missed,
) -> Written {
    let (values, totals) = words;
    let all = &ground.piles.all;
    let mut written = Written {
        ends: all.iter().map(|b| b.far).collect(),
        inside: false,
    };
    for (k, (bar, set)) in all.iter().zip(values).enumerate() {
        value(ground, sheet, (k, bar, set), &mut written, missed);
    }
    // Totals, past the end of each pile.
    for (row, total) in totals.into_iter().enumerate() {
        let Some((set, under)) = total else {
            continue;
        };
        pile_total(ground, sheet, (row, set, under), missed);
    }
    written
}

/// Where a value stands `off` past the end of its bar.
pub(super) fn past<'s>(ground: &Ground<'_>, bar: &Bar, set: &'s Set, off: i32) -> Spot<'s> {
    let way = outward(&ground.piles.values_at, bar);
    let edge = bar.far.saturating_add(off.saturating_mul(way));
    if ground.job.turn.across {
        let side = if way > 0 { At::Left } else { At::Right };
        centred(set, side, edge, bar.middle())
    } else {
        let y = if way < 0 {
            edge
        } else {
            edge.saturating_add(set.cap)
        };
        Spot {
            set,
            at: At::Centre,
            x: bar.middle(),
            y,
        }
    }
}

/// Where a value stands within its bar: in the middle of a part of a pile, else just short of
/// the end.
pub(super) fn within_bar<'s>(ground: &Ground<'_>, bar: &Bar, set: &'s Set) -> Spot<'s> {
    let across = ground.job.turn.across;
    if ground.job.stack {
        let v = bar.near.saturating_add(bar.far) >> 1;
        return if across {
            centred(set, At::Centre, v, bar.middle())
        } else {
            centred(set, At::Centre, bar.middle(), v)
        };
    }
    let ink = past(ground, bar, set, 0).ink();
    let long = if across {
        ink.x1.saturating_sub(ink.x0)
    } else {
        ink.y1.saturating_sub(ink.y0)
    };
    let back = long.saturating_add(GAP);
    past(ground, bar, set, back.saturating_neg())
}

/// Places the value of bar `k`, past its end where there is room, else within it.
pub(super) fn value(
    ground: &Ground<'_>,
    sheet: &mut Sheet<'_>,
    (k, bar, written): (usize, &Bar, Set),
    done: &mut Written,
    missed: &mut Missed,
) {
    let &Job {
        kit,
        turn,
        stack,
        counts: Counts { beside, inner, .. },
        styles: Styles { ref hues, .. },
        ref name,
        ..
    } = ground.job;
    let &Piles {
        ref shapes,
        ref values_at,
        pitch,
        thick,
        ..
    } = ground.piles;
    let (lines, plot) = (&ground.lines, ground.plot);
    let Some(&shape) = shapes.get(k) else {
        return;
    };
    let way = outward(values_at, bar);
    // A standing value keeps to its own bar's share of the group.
    let slot = if beside > 1 {
        thick.saturating_add(inner).saturating_sub(U)
    } else {
        pitch.saturating_sub(4 * U)
    };
    let fits_slot = if turn.across {
        true
    } else {
        written.width() <= slot
    };
    let outside_at = [GAP, GAP.saturating_add(6 * U), GAP.saturating_add(14 * U)]
        .into_iter()
        .map(|off| past(ground, bar, &written, off))
        .filter(|_| !stack)
        .find(|spot| {
            fits_slot
                && clear_of(shapes, spot.ink())
                && sheet.free(lines, std::slice::from_ref(spot), plot, 2 * U)
        });
    let (spot, color) = match outside_at {
        Some(spot) => (Some(spot), kit.palette.ink),
        None => {
            let inside = within_bar(ground, bar, &written);
            let fits = within(shape, inside.ink())
                && sheet.free(lines, std::slice::from_ref(&inside), plot, U);
            let solid = hues
                .get(bar.series)
                .map_or(kit.palette.neutral.solid, |color| color.solid);
            let ink = tympan_model::contrast::solid_ink(kit.palette.paper, kit.palette.ink, solid);
            done.inside |= fits;
            (fits.then_some(inside), ink)
        }
    };
    let Some(spot) = spot else {
        missed.value = true;
        return;
    };
    let (at, x, y) = (spot.at, spot.x, spot.y);
    let ink = spot.ink();
    if !within(shape, ink) {
        let end = if turn.across {
            if way > 0 { ink.x1 } else { ink.x0 }
        } else if way < 0 {
            ink.y0
        } else {
            ink.y1
        };
        if let Some(slot) = done.ends.get_mut(k) {
            *slot = end;
        }
    }
    let what = ItemRef::Chart(name.clone(), ChartPart::Value(bar.series, bar.row));
    sheet.label(written, at, x, y, color, Some(0), what);
}

/// Places the total of `row` past the end of its pile, which runs downwards where `under`.
pub(super) fn pile_total(
    ground: &Ground<'_>,
    sheet: &mut Sheet<'_>,
    (row, written, under): (usize, Set, bool),
    missed: &mut Missed,
) {
    let &Job {
        kit,
        turn,
        ref name,
        ..
    } = ground.job;
    let &Piles {
        ref all,
        ref shapes,
        ref values_at,
        pitch,
        ..
    } = ground.piles;
    let (lines, plot) = (&ground.lines, ground.plot);
    let ends = all.iter().filter(|b| b.row == row).map(|b| b.far);
    let upward = under != values_at.upward;
    let end = if upward { ends.min() } else { ends.max() };
    let Some((end, bar)) = end.zip(all.iter().find(|b| b.row == row)) else {
        return;
    };
    let way = if upward { -1 } else { 1 };
    let edge = end.saturating_add(GAP.saturating_mul(way));
    let spot = if turn.across {
        let side = if way > 0 { At::Left } else { At::Right };
        centred(&written, side, edge, bar.middle())
    } else {
        let y = if way < 0 {
            edge
        } else {
            edge.saturating_add(written.cap)
        };
        Spot {
            set: &written,
            at: At::Centre,
            x: bar.middle(),
            y,
        }
    };
    let fits = (turn.across || written.width() <= pitch.saturating_sub(4 * U))
        && clear_of(shapes, spot.ink())
        && sheet.free(lines, std::slice::from_ref(&spot), plot, 2 * U);
    if !fits {
        missed.value = true;
        return;
    }
    let (at, x, y) = (spot.at, spot.x, spot.y);
    let what = ItemRef::Chart(name.clone(), ChartPart::Total(row));
    sheet.label(written, at, x, y, kit.palette.ink, Some(0), what);
}
