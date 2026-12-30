//! The lanes: their colours, their names and where each lies under the one before.

use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, Kit};
use tympan_model::timeline::Timeline;

use super::model::{Failed, HUES, Lane};
use super::plan::Job;
use super::words::role_of;
use crate::place::frame::line_box;
use crate::place::geometry::{U, up};
use crate::place::sheet::Sheet;

/// The room between the rows of a lane and at its edges, `level` steps up from a kit's.
pub(super) fn spacing(gap: i32, inset: i32, level: u8) -> (i32, i32) {
    match level {
        0 => (gap, inset),
        1 => (gap.max(16 * U), inset.saturating_add(4 * U)),
        _ => (gap.max(24 * U), inset.saturating_add(10 * U)),
    }
}
/// Each lane's colour: its own, or the next a chart gives an unnamed series.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(super) fn lane_colors(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
) -> Result<Vec<ColorRole>, Diagnostic> {
    let stated: Vec<&str> = timeline
        .lanes
        .iter()
        .filter_map(|l| l.color.as_ref().map(|c| c.value.as_str()))
        .collect();
    let free: Vec<&str> = HUES
        .iter()
        .copied()
        // A kit that lacks a hue passes it by, so that two lanes still differ.
        .filter(|h| {
            !stated.contains(h) && Name::new(h).is_some_and(|h| kit.palette.colors.contains_key(&h))
        })
        .collect();
    let mut next = free.iter().copied().cycle();
    timeline
        .lanes
        .iter()
        .map(|lane| match &lane.color {
            Some(c) => role_of(figure, kit, &c.value, &c.path, c.span),
            None => {
                let hue = next.next().and_then(Name::new);
                Ok(hue
                    .and_then(|hue| kit.palette.colors.get(&hue).copied())
                    .unwrap_or(kit.palette.neutral))
            }
        })
        .collect()
}
/// A lane for each the timeline names, with its name set; and the widest name.
pub(super) fn named_lanes(job: &Job<'_>, sheet: &Sheet<'_>) -> Result<(Vec<Lane>, i32), Failed> {
    let &Job {
        timeline,
        kit,
        ref strong,
        ..
    } = job;
    let look = kit.timeline;
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let mut lanes = Vec::new();
    let mut names_wide = 0;
    for lane in &timeline.lanes {
        let sets = sheet
            .set_lines(&lane.name.value, strong, &lane.name.path, lane.name.span)
            .map_err(one)?;
        for set in &sets {
            names_wide = names_wide.max(set.width());
        }
        lanes.push(Lane {
            name: sets,
            rows: Vec::new(),
            taken: Vec::new(),
            top: 0,
            bottom: 0,
            gap: look.gap,
            inset: look.inset,
        });
    }
    Ok((lanes, names_wide))
}

/// Puts the lanes one under another from `top`, each as high as its rows or its name; the foot
/// of the last.
pub(super) fn stack_lanes(job: &Job<'_>, lanes: &mut [Lane], top: i32) -> i32 {
    let &Job {
        kit,
        ref strong,
        room,
        ..
    } = job;
    let look = kit.timeline;
    let mut y = top;
    for (lane, &level) in lanes.iter_mut().zip(room) {
        (lane.gap, lane.inset) = spacing(look.gap, look.inset, level);
        if lane.rows.is_empty() {
            lane.rows.push(look.bar_height);
        }
        let gaps = i32::try_from(lane.rows.len().saturating_sub(1)).unwrap_or(0);
        let rows: i32 = lane.rows.iter().sum();
        let content = rows.saturating_add(lane.gap.saturating_mul(gaps));
        let names = lane
            .name
            .iter()
            .fold(0_i32, |sum, set| sum.saturating_add(line_box(set, strong)));
        let inner = content.max(up(names));
        lane.top = y;
        y = y
            .saturating_add(inner)
            .saturating_add(lane.inset.saturating_mul(2));
        lane.bottom = y;
    }
    y.saturating_add(U >> 1)
}
