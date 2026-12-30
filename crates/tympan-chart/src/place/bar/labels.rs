//! The labels of the two axes, and the gridlines.

use tympan_model::id::{ChartPart, ItemRef};

use super::job::{Extent, Job, Styles};
use super::layout::Layout;
use super::paint::Across;
use super::piles::{Piles, Scale};
use super::texts::Texts;
use crate::place::frame::baseline;
use crate::place::geometry::{U, down, up};
use crate::place::sheet::{At, Set, Sheet};

/// Places the category names and the value ticks.
pub(super) fn axis_labels(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    texts: Texts,
    ticks: Vec<(i128, Set)>,
    piles: &Piles,
    layout: &Layout,
) {
    categories_named(job, sheet, texts, piles, layout);
    ticks_named(job, sheet, ticks, &piles.values_at, layout);
}

/// The names of the categories, beside their bars or under them.
pub(super) fn categories_named(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    texts: Texts,
    piles: &Piles,
    layout: &Layout,
) {
    let &Job {
        kit,
        turn,
        extent: Extent {
            positive, hangs, ..
        },
        left,
        styles: Styles { ref note, .. },
        ref name,
        ..
    } = job;
    let &Layout { c_start, v_end, .. } = layout;
    let &Piles { pitch, zero, .. } = piles;
    let line = up(note.line_height);
    // Categories.
    let names_above = !turn.across && !positive;
    for (row, sets) in texts.categories.into_iter().enumerate() {
        let at = i32::try_from(row).unwrap_or(0);
        let middle = c_start
            .saturating_add(at.saturating_mul(pitch))
            .saturating_add(pitch >> 1);
        let tall = i32::try_from(sets.len()).unwrap_or(1);
        for (k, written) in sets.into_iter().enumerate() {
            let k = i32::try_from(k).unwrap_or(0);
            let lift = baseline(&written, note);
            let (side, x, y) = if turn.across {
                let first = middle.saturating_sub(tall.saturating_mul(line) >> 1);
                let y = first.saturating_add(k.saturating_mul(line));
                let x = left.saturating_add(texts.widest);
                (At::Right, x, y.saturating_add(lift))
            } else if names_above {
                let first = zero.saturating_sub(tall.saturating_mul(line).saturating_add(4 * U));
                let y = first.saturating_add(k.saturating_mul(line));
                (At::Centre, middle, y.saturating_add(lift))
            } else {
                // Below the lowest bar and its value.
                let under = if hangs {
                    v_end.saturating_add(24 * U)
                } else {
                    v_end
                };
                let y = under
                    .saturating_add(4 * U)
                    .saturating_add(k.saturating_mul(line));
                (At::Centre, middle, y.saturating_add(lift))
            };
            let what = ItemRef::Chart(name.clone(), ChartPart::XTick(row));
            sheet.label(written, side, x, y, kit.palette.muted, Some(0), what);
        }
    }
}

/// The labels of the value ticks.
pub(super) fn ticks_named(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    ticks: Vec<(i128, Set)>,
    values_at: &Scale,
    layout: &Layout,
) {
    let &Job {
        kit,
        turn,
        styles: Styles { ref note, .. },
        ref name,
        ..
    } = job;
    let &Layout { c_start, c_end, .. } = layout;
    // Value ticks, and a gridline at each.
    for (n, (tick, written)) in ticks.into_iter().enumerate() {
        let at = values_at.at(tick);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTick(n));
        let (side, x, y) = if turn.across {
            let y = c_end
                .saturating_add(4 * U)
                .saturating_add(baseline(&written, note));
            (At::Centre, at, y)
        } else {
            (
                At::Right,
                c_start.saturating_sub(10 * U),
                at.saturating_add(written.cap >> 1),
            )
        };
        sheet.label(written, side, x, y, kit.palette.muted, Some(0), what);
    }
}

/// Gridlines, under everything and broken where a label stands.
pub(super) fn gridlines(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    gridded: &[i128],
    values_at: &Scale,
    across: &Across,
) {
    let &Job {
        chart,
        turn,
        styles: Styles { grid, .. },
        ..
    } = job;
    let (ends, foot_line) = (across.ends, across.foot);
    let half = U >> 1;
    let lines: Vec<i32> = if turn.across {
        Vec::new()
    } else {
        gridded
            .iter()
            .map(|&v| values_at.at(v))
            .map(|v| down(v).saturating_add(half))
            .filter(|&v| v != foot_line)
            .collect()
    };
    let mut under = sheet.broken(ends, &lines, grid, 3 * U);
    if turn.across {
        let marks: Vec<i32> = gridded.iter().map(|&v| values_at.at(v)).collect();
        for x in marks {
            let x = down(x).saturating_add(half);
            if x == foot_line {
                continue;
            }
            under.extend(sheet.upright(ends, x, grid));
        }
    }
    sheet.over_tints(
        chart
            .overlays
            .bands
            .len()
            .saturating_add(chart.overlays.spans.len()),
        under,
    );
}
