//! The two versions side by side, and what is found between them.

use super::*;

pub(super) struct Comparer<'a> {
    pub(super) old: Laid<'a>,
    pub(super) new: Laid<'a>,
    pub(super) matches: Matches,
    pub(super) spoken: Spoken,
    pub(super) source: &'a [SourceChange],
    pub(super) found: Found,
}

/// What of the earlier version is what of the later one.
pub(super) struct Matches {
    /// The earlier edge of each later one.
    pub(super) pairs: Vec<Option<usize>>,
    /// The later edge of each earlier one.
    pub(super) back: BTreeMap<usize, usize>,
    /// The later step of each earlier one.
    pub(super) steps: BTreeMap<usize, usize>,
    /// For two versions of a standalone chart.
    pub(super) chart: Option<(chart::Matched, ChartChanges)>,
    /// For embedded charts matched by id between two diagram versions.
    pub(super) charts: BTreeMap<Name, (chart::Matched, ChartChanges)>,
    /// For two versions of a timeline.
    pub(super) timeline: Option<(timeline::Matched, TimelineChanges)>,
}

/// What was found to differ in the drawings.
#[derive(Default)]
pub(super) struct Found {
    pub(super) groups: Groups,
    pub(super) added: Vec<String>,
    pub(super) removed: Vec<String>,
    pub(super) resized: Vec<Resized>,
    pub(super) routes: Vec<ChangedRoute>,
    pub(super) unmoved: usize,
}

impl Comparer<'_> {
    pub(super) fn id(&self, thing: &Thing) -> String {
        match thing {
            Thing::Item(item) => self.new.figure.report_id(item),
            Thing::Gone(item) => self.old.figure.report_id(item),
        }
    }

    /// An item of the earlier version in the terms of the later one.
    pub(super) fn renamed(&self, item: &ItemRef) -> Thing {
        let edge = |n: &usize, of: fn(usize) -> ItemRef| {
            self.matches
                .back
                .get(n)
                .map_or_else(|| Thing::Gone(item.clone()), |&j| Thing::Item(of(j)))
        };
        match item {
            ItemRef::Edge(n) => edge(n, ItemRef::Edge),
            ItemRef::EdgeLabel(n) => edge(n, ItemRef::EdgeLabel),
            ItemRef::EdgeMark(n) => edge(n, ItemRef::EdgeMark),
            ItemRef::EndLabel(n, false) => edge(n, |j| ItemRef::EndLabel(j, false)),
            ItemRef::EndLabel(n, true) => edge(n, |j| ItemRef::EndLabel(j, true)),
            ItemRef::Box(name) => {
                if let (Some(was), Some(is)) =
                    (self.old.figure.timeline(), self.new.figure.timeline())
                    && *name == was.name.value
                {
                    return Thing::Item(ItemRef::Box(is.name.value.clone()));
                }
                Thing::Item(item.clone())
            }
            ItemRef::Figure(_)
            | ItemRef::BoxLabel(_)
            | ItemRef::BoxNote(_)
            | ItemRef::Row(..)
            | ItemRef::Sequence
            | ItemRef::Key(..) => Thing::Item(item.clone()),
            ItemRef::Step(n) => self.matches.steps.get(n).map_or_else(
                || Thing::Gone(item.clone()),
                |&j| Thing::Item(ItemRef::Step(j)),
            ),
            ItemRef::Chart(name, part) => {
                if let (Some((matched, _)), Some(now)) =
                    (&self.matches.timeline, self.new.figure.timeline())
                {
                    return match matched.part(*part) {
                        Some(part) => Thing::Item(ItemRef::Chart(now.name.value.clone(), part)),
                        None => Thing::Gone(ItemRef::Chart(name.clone(), *part)),
                    };
                }
                if let Some((m, _)) = self.matches.charts.get(name) {
                    return match m.part(*part) {
                        Some(part) => Thing::Item(ItemRef::Chart(name.clone(), part)),
                        None => Thing::Gone(ItemRef::Chart(name.clone(), *part)),
                    };
                }
                let as_now = self.matches.chart.as_ref().and_then(|(m, _)| m.part(*part));
                let now = self
                    .new
                    .figure
                    .charts()
                    .standalone()
                    .map(|c| c.name.value.clone());
                match (now, as_now) {
                    (Some(now), Some(part)) => Thing::Item(ItemRef::Chart(now, part)),
                    _ => Thing::Gone(ItemRef::Chart(name.clone(), *part)),
                }
            }
        }
    }

    /// Whether the source changes speak of `item`.
    pub(super) fn speaks(&self, item: &ItemRef) -> bool {
        if let (Some((_, data)), Some(now)) = (&self.matches.timeline, self.new.figure.timeline()) {
            return match item {
                ItemRef::Chart(_, part) => timeline::named(self.source, data, now, *part),
                ItemRef::Edge(n) | ItemRef::EdgeMark(n) => {
                    timeline::arrow_named(self.source, data, now, *n)
                }
                ItemRef::Figure(_)
                | ItemRef::Box(_)
                | ItemRef::BoxLabel(_)
                | ItemRef::BoxNote(_)
                | ItemRef::Row(..)
                | ItemRef::EdgeLabel(_)
                | ItemRef::EndLabel(..)
                | ItemRef::Step(_)
                | ItemRef::Key(..)
                | ItemRef::Sequence => self.spoken.of(item),
            };
        }
        if let ItemRef::Chart(name, part) = item
            && let (Some((_, data)), Some(now)) = (
                self.matches.charts.get(name),
                self.new.figure.charts().named(name),
            )
        {
            return chart::named(self.source, data, now, *part) || self.spoken.of(item);
        }
        match (
            item,
            &self.matches.chart,
            self.new.figure.charts().standalone(),
        ) {
            (ItemRef::Chart(_, part), Some((_, data)), Some(now)) => {
                chart::named(self.source, data, now, *part)
            }
            _ => self.spoken.of(item),
        }
    }

    pub(super) fn resized(&mut self, item: &ItemRef, before: Rect, after: Rect) {
        self.found.resized.push(Resized {
            id: self.new.figure.report_id(item),
            named: self.speaks(item),
            before: Bounds::from(before),
            after: Bounds::from(after),
        });
    }

    /// What `item` rides along with when that moves, the nearest first.
    fn carriers(&self, item: &ItemRef) -> [Option<Thing>; 2] {
        // A box's own text goes with its box.
        if let ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) | ItemRef::Row(name, ..) = item {
            return [Some(Thing::Item(ItemRef::Box(name.clone()))), None];
        }
        let ItemRef::Chart(name, part) = item else {
            return [None, None];
        };
        // A timeline item's own label goes with its bar/diamond when it moves the same way.
        let mark = match part {
            ChartPart::ItemLabel(n) => Some(Thing::Item(ItemRef::Chart(
                name.clone(),
                ChartPart::Item(*n),
            ))),
            _ => None,
        };
        // An embedded chart's labels ride along with its chart box when displaced alike.
        let embedded = (!self.new.figure.charts().embedded().is_empty())
            .then(|| Thing::Item(ItemRef::Box(name.clone())));
        [mark, embedded]
    }

    /// The boxes, the title and the texts.
    pub(super) fn rectangles(
        &mut self,
        was: &[(Thing, Rect)],
        is: &[(Thing, Rect)],
        routes: &BTreeMap<usize, (i32, i32)>,
    ) {
        let before: BTreeMap<&Thing, Rect> = was.iter().map(|(t, r)| (t, *r)).collect();
        let after: BTreeMap<&Thing, Rect> = is.iter().map(|(t, r)| (t, *r)).collect();
        for (thing, rect) in is {
            let Thing::Item(item) = thing else { continue };
            let Some(&old) = before.get(thing) else {
                self.found.added.push(self.id(thing));
                continue;
            };
            let named = self.speaks(item);
            let carried = self.carriers(item).into_iter().flatten().find_map(|of| {
                let (&a, &b) = (before.get(&of)?, after.get(&of)?);
                displaced(a, b)
            });
            if let Some(went) = carried {
                match displaced(old, *rect) {
                    Some(by) if by == went => {}
                    Some(by) => self.found.groups.add(named, by, self.id(thing)),
                    None => self.resized(item, old, *rect),
                }
                continue;
            }
            // A box's own text goes with its box, and is listed only for moving inside it.
            if matches!(
                item,
                ItemRef::BoxLabel(_) | ItemRef::BoxNote(_) | ItemRef::Row(..)
            ) {
                continue;
            }
            match displaced(old, *rect) {
                Some((0, 0)) => self.found.unmoved = self.found.unmoved.saturating_add(1),
                // A label that went as its route did says nothing more.
                Some(by)
                    if matches!(item, ItemRef::EdgeLabel(n) | ItemRef::EndLabel(n, _)
                        if routes.get(n) == Some(&by)) => {}
                Some(by) => self.found.groups.add(named, by, self.id(thing)),
                None => self.resized(item, old, *rect),
            }
        }
        for (thing, _) in was {
            if !after.contains_key(thing) {
                self.found.removed.push(self.id(thing));
            }
        }
    }
}
