//! What differs between two placed versions of a figure ([diagnostics RFC, "What changed since
//! an earlier version"]). It states facts of the two drawings and of the two sources; it does
//! not guess which edit moved what.
//!
//! [diagnostics RFC, "What changed since an earlier version"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#what-changed-since-an-earlier-version

mod comparer;
mod matching;
mod moves;
mod rerouted;
mod spoken;

use comparer::{Comparer, Found, Matches};
pub(crate) use matching::crossed;
use matching::{Thing, cells, matched, matched_steps, rects};
use moves::{Both, Groups, displaced, route_change, translated};
use spoken::Spoken;

mod chart;
mod timeline;

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Rect, admit, crossings};
use tympan_model::diag::{
    Bounds, ChangedRoute, Changes, ChartChanges, Moved, Resize, Resized, RouteChange, Size,
    SourceChange, TimelineChanges, Units,
};
use tympan_model::figure::{Figure, Grid};
use tympan_model::id::{ChartPart, FigurePart, ItemRef, Name};
use tympan_model::placed::Placed;

/// One version of the figure, placed.
#[derive(Clone, Copy)]
pub(crate) struct Laid<'a> {
    pub(crate) figure: &'a Figure,
    pub(crate) placed: &'a Placed,
    /// The source, which parses.
    pub(crate) source: &'a str,
}

/// A route's corners, ends included.
type Points = Vec<[Units; 2]>;

fn canvas(placed: &Placed) -> Size {
    let canvas = placed.scene().canvas;
    Size {
        width: Units(canvas.x1),
        height: Units(canvas.y1),
    }
}

/// What differs from `old` to `new`. `before` names the earlier version.
pub(crate) fn compare(
    before: &str,
    old: Laid<'_>,
    new: Laid<'_>,
    routes_of: impl Fn(&Placed) -> Vec<(usize, Points)>,
) -> Changes {
    let timeline_pair = old
        .figure
        .timeline()
        .zip(new.figure.timeline())
        .map(|(was, is)| {
            let matched = timeline::Matched::new(was, is);
            let data = timeline::compare(was, old.placed, is, new.placed, &matched);
            (matched, data)
        });
    let (pairs, back) = if let Some((matched, _)) = &timeline_pair {
        (matched.arrow_pairs.clone(), matched.arrow_back.clone())
    } else {
        let pairs = matched(old.figure, new.figure);
        let back: BTreeMap<usize, usize> = pairs
            .iter()
            .enumerate()
            .filter_map(|(j, i)| Some(((*i)?, j)))
            .collect();
        (pairs, back)
    };
    let edges: Vec<(Option<usize>, Option<usize>)> = if timeline_pair.is_some() {
        Vec::new()
    } else {
        let gone = (0..old.figure.edges.len())
            .filter(|i| !back.contains_key(i))
            .map(|i| (Some(i), None));
        pairs
            .iter()
            .enumerate()
            .map(|(j, &i)| (i, Some(j)))
            .chain(gone)
            .collect()
    };
    let source = tympan_source::differences(old.source, new.source, &edges);
    let spoken = Spoken::new(old.figure, new.figure, &pairs, &source);
    let chart = old
        .figure
        .charts()
        .standalone()
        .zip(new.figure.charts().standalone())
        .map(|(was, is)| {
            let matched = chart::Matched::new(was, is);
            let data = chart::compare(was, old.placed, is, new.placed, &matched);
            (matched, data)
        });
    let mut charts: BTreeMap<Name, (chart::Matched, ChartChanges)> = BTreeMap::new();
    for is in new.figure.charts().embedded() {
        if let Some(was) = old.figure.charts().named(&is.name.value) {
            let matched = chart::Matched::new(was, is);
            let data = chart::compare_axes(
                was,
                old.placed.axis_of(&was.name.value),
                is,
                new.placed.axis_of(&is.name.value),
                &matched,
            );
            charts.insert(is.name.value.clone(), (matched, data));
        }
    }
    let matches = Matches {
        chart,
        charts,
        timeline: timeline_pair,
        pairs,
        back,
        steps: matched_steps(old.figure, new.figure),
    };
    let mut comparer = Comparer {
        source: &source,
        old,
        new,
        matches,
        spoken,
        found: Found::default(),
    };

    let was = rects(old.placed, |item| comparer.renamed(item));
    let is = rects(new.placed, |item| Thing::Item(item.clone()));
    let earlier: BTreeMap<&Thing, Rect> = was.iter().map(|(t, r)| (t, *r)).collect();
    let boxes: Both = if let Some(timeline) = new.figure.timeline() {
        is.iter()
            .filter_map(|(thing, after)| {
                let Thing::Item(ItemRef::Chart(_, ChartPart::Item(n))) = thing else {
                    return None;
                };
                let item = timeline.items.get(*n)?;
                Some((item.id.clone(), *earlier.get(thing)?, *after))
            })
            .collect()
    } else {
        is.iter()
            .filter_map(|(thing, after)| {
                let Thing::Item(ItemRef::Box(name)) = thing else {
                    return None;
                };
                Some((name.to_string(), *earlier.get(thing)?, *after))
            })
            .collect()
    };
    let translations = comparer.routes(&routes_of(old.placed), &routes_of(new.placed), &boxes);
    comparer.rectangles(&was, &is, &translations);

    let sizes = (canvas(old.placed), canvas(new.placed));
    let canvas = (sizes.0 != sizes.1).then_some(Resize {
        before: sizes.0,
        after: sizes.1,
    });
    let moved = comparer.found.groups.listed();
    let chart = comparer.matches.chart.map(|(_, data)| data);
    let charts: BTreeMap<String, ChartChanges> = comparer
        .matches
        .charts
        .into_iter()
        .filter(|(_, (_, data))| !data.is_empty())
        .map(|(name, (_, data))| (name.to_string(), data))
        .collect();
    let timeline = comparer.matches.timeline.map(|(_, data)| data);
    let same = chart.as_ref().is_none_or(ChartChanges::is_empty)
        && charts.is_empty()
        && timeline.as_ref().is_none_or(TimelineChanges::is_empty)
        && source.is_empty()
        && canvas.is_none()
        && moved.is_empty()
        && comparer.found.added.is_empty()
        && comparer.found.removed.is_empty()
        && comparer.found.resized.is_empty()
        && comparer.found.routes.is_empty();
    Changes {
        before: before.to_owned(),
        same,
        chart,
        charts,
        timeline,
        source: source.clone(),
        canvas,
        added: comparer.found.added,
        removed: comparer.found.removed,
        moved,
        resized: comparer.found.resized,
        routes: comparer.found.routes,
        unmoved: comparer.found.unmoved,
    }
}
