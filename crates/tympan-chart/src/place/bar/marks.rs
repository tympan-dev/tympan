//! The names of marked bars: past the value, further off where something is there.

use tympan_model::id::{ChartPart, ItemRef};

use super::GAP;
use super::job::Job;
use super::names::Named;
use super::piles::Piles;
use super::texts::MarkText;
use super::values::{clear_of, outward};
use crate::place::geometry::{U, up};
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Sheet, Spot};

/// Places the name and note of each marked bar.
pub(super) fn marks(named: &Named<'_>, sheet: &mut Sheet<'_>, marked: Vec<MarkText>) {
    let &Job {
        kit,
        turn,
        ref name,
        ..
    } = named.job;
    let Piles {
        all,
        shapes,
        values_at,
        ..
    } = named.piles;
    let line = up(named.job.styles.note.line_height);
    let clearance = kit.spacing.clearance;
    let (value_ends, canvas, plot) = (&named.value_ends, named.canvas, named.plot);
    // Marked bars: a name past the value, further off with a leader where something is there.
    for (n, series_n, row, label, second) in marked {
        let found = all
            .iter()
            .position(|b| b.series == series_n && b.row == row);
        let Some((k, bar)) = found.and_then(|k| Some((k, all.get(k)?))) else {
            continue;
        };
        let lines = Obstacles::of(&sheet.ops, canvas.x1);
        let end = value_ends.get(k).copied().unwrap_or(bar.far);
        let under = if second.is_some() { line } else { 0 };
        let mut chosen = None;
        let mut first = None;
        for step in 0..12_i32 {
            let off = GAP.saturating_add(step.saturating_mul(6 * U));
            let (side, x, y) = if turn.across {
                let side = if outward(values_at, bar) > 0 {
                    At::Left
                } else {
                    At::Right
                };
                let x = end.saturating_add(off.saturating_mul(outward(values_at, bar)));
                (
                    side,
                    x,
                    bar.middle()
                        .saturating_sub(under >> 1)
                        .saturating_add(4 * U),
                )
            } else {
                let y = end
                    .saturating_sub(off)
                    .saturating_sub(under)
                    .saturating_sub(2 * U);
                (At::Centre, bar.middle(), y)
            };
            let mut spots = vec![Spot {
                set: &label,
                at: side,
                x,
                y,
            }];
            if let Some(set) = &second {
                spots.push(Spot {
                    set,
                    at: side,
                    x,
                    y: y.saturating_add(under),
                });
            }
            first.get_or_insert((side, x, y));
            let free = spots.iter().all(|s| clear_of(shapes, s.ink()))
                && sheet.free(&lines, &spots, plot, clearance);
            if free {
                chosen = Some((side, x, y));
                break;
            }
        }
        let Some((side, x, y)) = chosen.or(first) else {
            continue;
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::Mark(n));
        sheet.label(label, side, x, y, kit.palette.ink, Some(0), what);
        if let Some(set) = second {
            let what = ItemRef::Chart(name.clone(), ChartPart::MarkNote(n));
            sheet.label(
                set,
                side,
                x,
                y.saturating_add(under),
                kit.palette.muted,
                Some(0),
                what,
            );
        }
    }
}
