//! Every arrow's way, found in turn and again where some have none.

use super::forms::paths;
use super::obstacle::obstacle;
use super::shape::{End, Lost, MANY, ROUNDS, Shape, Way};
use crate::place::sheet::Sheet;
use crate::place::timeline::model::Looks;
use crate::place::timeline::search;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::timeline::Timeline;

/// An arrow to be drawn.
#[derive(Clone, Copy)]
pub(super) struct Wanted {
    /// Which of the plan's arrows it is.
    pub(super) n: usize,
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) a: End,
    pub(super) b: End,
}

/// Finds ways for `all`: those of `first` before the others, each by its own forms or a search;
/// then, of the others, every one a form leaves clear and last those that are searched for.
/// Returns the ways and, of each arrow without one, the item in its most direct way.
pub(super) fn lay(
    sheet: &Sheet<'_>,
    all: &[Wanted],
    first: &[usize],
    shape: Shape<'_>,
    steps: &mut usize,
) -> (Vec<Way>, Vec<(usize, Option<usize>)>) {
    let mut ways: Vec<Way> = Vec::new();
    let mut lost = Vec::new();
    let formed = |ways: &[Way], w: &Wanted| {
        let mut blocked = None;
        let found = paths(w.a, w.b).into_iter().find(|path| {
            match obstacle(sheet, ways, (w.from, w.to), (w.a, w.b), path, (shape, true)) {
                None => true,
                Some((by, _)) => {
                    blocked.get_or_insert(by);
                    false
                }
            }
        });
        (found, blocked)
    };
    let searched = |ways: &[Way], w: &Wanted, steps: &mut usize| {
        let judge = |path: &[Point]| {
            obstacle(
                sheet,
                ways,
                (w.from, w.to),
                (w.a, w.b),
                path,
                (shape, false),
            )
            .map(|(_, spot)| spot)
        };
        search::way(
            sheet,
            ways,
            (w.from, w.to),
            (w.a, w.b),
            shape,
            steps,
            &judge,
        )
    };
    let way = |w: &Wanted, points| Way {
        n: w.n,
        from: w.from,
        to: w.to,
        points,
    };
    for w in first.iter().filter_map(|&n| all.iter().find(|w| w.n == n)) {
        let (found, blocked) = formed(&ways, w);
        match found.or_else(|| searched(&ways, w, steps)) {
            Some(points) => ways.push(way(w, points)),
            None => lost.push((w.n, blocked)),
        }
    }
    let mut rest = Vec::new();
    for w in all.iter().filter(|w| !first.contains(&w.n)) {
        match formed(&ways, w) {
            (Some(points), _) => ways.push(way(w, points)),
            (None, blocked) => rest.push((w, blocked)),
        }
    }
    for (w, blocked) in rest {
        match searched(&ways, w, steps) {
            Some(points) => ways.push(way(w, points)),
            None => lost.push((w.n, blocked)),
        }
    }
    (ways, lost)
}
/// The arrows of the plan whose two items are placed.
pub(super) fn wanted(timeline: &Timeline, ends: &[Option<End>]) -> Vec<Wanted> {
    timeline
        .arrows()
        .into_iter()
        .enumerate()
        .filter_map(|(n, (from, to))| {
            let (a, b) = ((*ends.get(from)?)?, (*ends.get(to)?)?);
            Some(Wanted { n, from, to, a, b })
        })
        .collect()
}

/// The ways of all the arrows, in the order written, or those that have none.
pub(super) fn find(
    sheet: &Sheet<'_>,
    all: &[Wanted],
    (figure, timeline): (&Figure, &Timeline),
    shape: Shape<'_>,
    steps: &mut usize,
) -> Result<Vec<Way>, Vec<Lost>> {
    // In the order written; then, while some have no way, again with those placed before all
    // the others, so that they choose first. A plan whose arrows all find a way at once is
    // never placed any other way.
    let mut first: Vec<usize> = Vec::new();
    let mut turns: u32 = 0;
    let mut ways = loop {
        let (ways, lost) = lay(sheet, all, &first, shape, steps);
        if lost.is_empty() {
            break ways;
        }
        turns = turns.saturating_add(1);
        let again = lost.iter().any(|(n, _)| !first.contains(n));
        if turns >= ROUNDS || !again {
            let lost = lost.into_iter().filter_map(|(n, blocked)| {
                let wanted = all.iter().find(|w| w.n == n)?;
                let by = blocked.and_then(|at| sheet.items.get(at).map(|_| at));
                let by = by.and_then(|at| sheet.table.get(at));
                Some(Lost {
                    from: wanted.from,
                    to: wanted.to,
                    why: no_way(figure, timeline, (wanted.from, wanted.to), by),
                })
            });
            return Err(lost.collect());
        }
        // The latest lost go to the front.
        let mut next: Vec<usize> = lost.iter().map(|&(n, _)| n).collect();
        next.extend(first.iter().filter(|n| !lost.iter().any(|l| l.0 == **n)));
        first = next;
    };
    ways.sort_by_key(|way| way.n);
    Ok(ways)
}

/// What the plan's ways leave to be looked at again.
pub(super) fn looks(
    sheet: &Sheet<'_>,
    all: &[Wanted],
    ways: &[Way],
    timeline: &Timeline,
    shape: Shape<'_>,
) -> Looks {
    let corners = |way: &Way| way.points.len().saturating_sub(2);
    let in_the_way = ways
        .iter()
        .filter(|way| corners(way) > MANY)
        .filter_map(|way| {
            let wanted = all.iter().find(|w| w.n == way.n)?;
            let direct = paths(wanted.a, wanted.b).into_iter().next()?;
            let none: &[Way] = &[];
            let (at, _) = obstacle(
                sheet,
                none,
                (way.from, way.to),
                (wanted.a, wanted.b),
                &direct,
                (shape, true),
            )?;
            sheet.items.get(at)?;
            let ItemRef::Chart(_, ChartPart::ItemLabel(n)) = sheet.table.get(at)? else {
                return None;
            };
            Some(*n)
        })
        .collect();
    let long_lanes: Vec<(usize, usize)> = ways
        .iter()
        .filter(|way| corners(way) > MANY)
        .filter_map(|way| {
            let a = timeline.items.get(way.from)?.lane;
            let b = timeline.items.get(way.to)?.lane;
            Some((a.min(b), a.max(b)))
        })
        .collect();
    Looks {
        over4: long_lanes.len(),
        corners: ways.iter().map(corners).sum(),
        in_the_way,
        long_lanes,
        long: ways.iter().any(|way| corners(way) > MANY),
        room: Vec::new(),
        apart: false,
    }
}

/// G018: an arrow that none of the places leaves clear.
pub(super) fn no_way(
    figure: &Figure,
    timeline: &Timeline,
    (from, to): (usize, usize),
    by: Option<&ItemRef>,
) -> Diagnostic {
    let id = |n: usize| timeline.items.get(n).map_or("", |i| i.id.as_str());
    let what = match by {
        Some(ItemRef::Chart(_, ChartPart::Item(n))) => format!("'{}'", id(*n)),
        Some(ItemRef::Chart(_, ChartPart::ItemLabel(n))) => format!("the words of '{}'", id(*n)),
        Some(ItemRef::Chart(_, ChartPart::Lane(_))) => "the name of a lane".to_owned(),
        _ => "too little room between them".to_owned(),
    };
    let message = format!(
        "No way is found for the arrow from '{}' to '{}': the most direct one runs into {what}, \
         and each other place it may leave by is taken too. Put the lanes or the items in \
         another order, give the axis more room with `x`, or take '{}' out of `after`.",
        id(from),
        id(to),
        id(from)
    );
    let mut diagnostic = Diagnostic::new(Code::G018, message);
    if let Some(item) = timeline.items.get(to) {
        diagnostic
            .subjects
            .push(figure.subject(None, &item.label.path, item.label.span));
    }
    diagnostic
}
