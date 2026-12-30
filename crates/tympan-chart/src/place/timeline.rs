//! A timeline to a placed figure: lanes, rows, bars, diamonds, their words and the time axis
//! ([timelines RFC]).
//!
//! Each item, in the order written, takes the first row of its lane where it and its words are
//! clear of what is there. A span's words stand inside its bar when they fit as written or broken
//! into two balanced lines; else right of it, else left, tied within the kit's label gap and clear
//! of the next item on the row by at least twice that gap. Where an arrow finds no way, the lanes
//! it passes are given more room and the plan is placed again.
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md#what-tympan-places

use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::text::Measure;
use tympan_model::timeline::Timeline;

use self::model::Looks;
use self::plan::placed;

mod arrows;
mod axis;
mod marks;
mod rows;
mod search;

pub use marks::{timeline_findings, timeline_stroke_finding};
mod draw;
mod faults;
mod lanes;
mod measure;
mod model;
mod plan;
mod rowing;
mod words;

/// How many times a lane may be given more room for its arrows.
const MOST_ROOM: u8 = 2;

/// How many items' words are tried on their other side.
const MOST_TURNED: usize = 8;

/// Places a timeline.
///
/// # Errors
///
/// A colour the kit lacks (K003), words that find no place (G004) or text that cannot be set.
pub fn place(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut steps = search::STEPS;
    let none = vec![0_u8; timeline.lanes.len()];
    let (mut best, mut looks) = roomy(
        figure,
        timeline,
        kit,
        measure,
        (&none, &[], false),
        &mut steps,
    )?;
    let better =
        |again: &Looks, had: &Looks| (again.over4, again.corners) < (had.over4, had.corners);
    // A plan with an arrow of many corners is placed again with the words standing off where the
    // arrows leave and arrive, which opens the way out between a bar and its words, and stays so
    // only if its arrows then have fewer long paths or fewer corners in all. Trying again costs
    // as much as the first time did: it stops with half the searching left.
    if looks.long && !looks.apart && steps > search::STEPS >> 1 {
        let from = (looks.room.clone(), true);
        match roomy(
            figure,
            timeline,
            kit,
            measure,
            (&from.0, &[], from.1),
            &mut steps,
        ) {
            Ok((placed, again)) if better(&again, &looks) => {
                (best, looks) = (placed, again);
            }
            _ => {}
        }
    }
    // Where an arrow still turns too often, give the lanes it crosses more room between rows and
    // at their edges, keeping the change only when it reduces long arrows or total corners.
    while looks.long && steps > search::STEPS >> 1 {
        let mut next_room = looks.room.clone();
        let mut grown = false;
        for &(from, to) in &looks.long_lanes {
            for level in next_room.iter_mut().take(to.saturating_add(1)).skip(from) {
                if *level < MOST_ROOM {
                    *level = level.saturating_add(1);
                    grown = true;
                }
            }
        }
        if !grown {
            break;
        }
        match placed(
            figure,
            timeline,
            kit,
            measure,
            (&next_room, &[], looks.apart, false),
            &mut steps,
        ) {
            Ok((placed, again)) if better(&again, &looks) => {
                (best, looks) = (placed, again);
            }
            _ => break,
        }
    }
    // Words an arrow goes round try their other side, one item after another, and stay there
    // only if the plan's arrows then turn fewer corners in all.
    let mut turned: Vec<usize> = Vec::new();
    let mut tried: Vec<usize> = Vec::new();
    while tried.len() < MOST_TURNED && steps > search::STEPS >> 1 {
        let Some(&item) = looks.in_the_way.iter().find(|n| !tried.contains(n)) else {
            break;
        };
        tried.push(item);
        turned.push(item);
        let room = looks.room.clone();
        let from = (&room[..], &turned[..], looks.apart);
        match roomy(figure, timeline, kit, measure, from, &mut steps) {
            Ok((placed, again)) if better(&again, &looks) => {
                (best, looks) = (placed, again);
            }
            _ => {
                turned.pop();
            }
        }
    }
    Ok(best)
}

/// The plan placed with as much room in each lane as its arrows need, and no less than `from`
/// gives; the words of the items in `turned` on the left where they fit there.
fn roomy(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    measure: &dyn Measure,
    (from, turned, apart): (&[u8], &[usize], bool),
    steps: &mut usize,
) -> Result<(Placed, Looks), Vec<Diagnostic>> {
    let mut room = from.to_vec();
    // Words stand as near their items as they can until an arrow finds no way.
    let mut apart = apart;
    let mut compact = false;
    loop {
        let failed = match placed(
            figure,
            timeline,
            kit,
            measure,
            (&room, turned, apart, compact),
            steps,
        ) {
            Ok(placed) => return Ok(placed),
            Err(failed) => failed,
        };
        if !compact && failed.too_tall {
            compact = true;
            continue;
        }
        if !apart && !failed.lanes.is_empty() {
            apart = true;
            continue;
        }
        let mut grown = false;
        for &(from, to) in &failed.lanes {
            for level in room.iter_mut().take(to.saturating_add(1)).skip(from) {
                if *level < MOST_ROOM {
                    *level = level.saturating_add(1);
                    grown = true;
                }
            }
        }
        if !grown {
            return Err(failed.why);
        }
    }
}
