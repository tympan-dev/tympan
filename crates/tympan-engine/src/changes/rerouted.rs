//! The routes of the two versions compared.

use super::comparer::Comparer;
use super::*;

impl Comparer<'_> {
    /// The routes, and the displacement of each that only moved.
    pub(super) fn routes(
        &mut self,
        was: &[(usize, Points)],
        is: &[(usize, Points)],
        boxes: &Both,
    ) -> BTreeMap<usize, (i32, i32)> {
        let before: BTreeMap<usize, &Points> = was
            .iter()
            .filter_map(|(n, p)| Some((*self.matches.back.get(n)?, p)))
            .collect();
        let of: BTreeMap<&str, (Rect, Rect)> = boxes
            .iter()
            .map(|(n, a, b)| (n.as_str(), (*a, *b)))
            .collect();
        let crossed_before: BTreeSet<(usize, usize)> = crossed(self.old.placed)
            .into_iter()
            .filter_map(|(a, b)| {
                let (a, b) = (*self.matches.back.get(&a)?, *self.matches.back.get(&b)?);
                Some((a.min(b), a.max(b)))
            })
            .collect();
        let crossed_after: BTreeSet<(usize, usize)> = crossed(self.new.placed)
            .into_iter()
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect();
        let timeline_arrows = self
            .new
            .figure
            .timeline()
            .map(tympan_model::timeline::Timeline::arrows);
        let route_ends = |j: usize| -> Option<(String, String)> {
            if let Some(edge) = self.new.figure.edges.get(j) {
                return Some((edge.from.value.to_string(), edge.to.value.to_string()));
            }
            let timeline = self.new.figure.timeline()?;
            let &(from, to) = timeline_arrows.as_ref()?.get(j)?;
            let (from, to) = (timeline.items.get(from)?, timeline.items.get(to)?);
            Some((from.id.clone(), to.id.clone()))
        };

        let mut translations = BTreeMap::new();
        let mut changed: BTreeMap<usize, (RouteChange, Vec<String>)> = BTreeMap::new();
        for (j, after) in is {
            let Some(before) = before.get(j) else {
                self.found
                    .added
                    .push(self.new.figure.report_id(&ItemRef::Edge(*j)));
                continue;
            };
            if let Some(by) = translated(before, after) {
                translations.insert(*j, by);
                if by == (0, 0) {
                    self.found.unmoved = self.found.unmoved.saturating_add(1);
                } else {
                    let item = ItemRef::Edge(*j);
                    let id = self.new.figure.report_id(&item);
                    self.found.groups.add(self.speaks(&item), by, id);
                }
                continue;
            }
            // An edge keeps its ends, or it is another edge.
            let Some((from, to)) = route_ends(*j) else {
                continue;
            };
            if let (Some(&(a, b)), Some(&(c, d))) = (of.get(from.as_str()), of.get(to.as_str())) {
                let ends = [(from.as_str(), a, b), (to.as_str(), c, d)];
                changed.insert(*j, route_change(before, after, ends, boxes));
            }
        }
        for &(j, _) in was {
            if !self.matches.back.contains_key(&j) {
                self.found
                    .removed
                    .push(self.old.figure.report_id(&ItemRef::Edge(j)));
            }
        }
        self.crossing_notes(&crossed_before, &crossed_after, &mut changed);

        let points: BTreeMap<usize, &Points> = is.iter().map(|(n, p)| (*n, p)).collect();
        for (j, (change, notes)) in changed {
            let (Some((from, to)), Some(&after), Some(&before)) =
                (route_ends(j), points.get(&j), before.get(&j))
            else {
                continue;
            };
            let item = ItemRef::Edge(j);
            self.found.routes.push(ChangedRoute {
                id: self.new.figure.report_id(&item),
                from,
                to,
                named: self.speaks(&item),
                change,
                notes,
                before: before.clone(),
                after: after.clone(),
            });
        }
        translations
    }

    /// Says of one route of each pair what it newly crosses, or no longer does.
    pub(super) fn crossing_notes(
        &self,
        before: &BTreeSet<(usize, usize)>,
        after: &BTreeSet<(usize, usize)>,
        changed: &mut BTreeMap<usize, (RouteChange, Vec<String>)>,
    ) {
        let kept = |pair: &&(usize, usize)| {
            self.matches.pairs.get(pair.0).is_some_and(Option::is_some)
                && self.matches.pairs.get(pair.1).is_some_and(Option::is_some)
        };
        let gained = after.difference(before).map(|&p| (p, "now crosses"));
        let lost = before
            .difference(after)
            .filter(kept)
            .map(|&p| (p, "no longer crosses"));
        for ((a, b), verb) in gained.chain(lost) {
            // Of the two, one that was there before, and preferably one that changed.
            let was_there = |n: usize| self.matches.pairs.get(n).is_some_and(Option::is_some);
            let (mine, other) = if was_there(a) && (changed.contains_key(&a) || !was_there(b)) {
                (a, b)
            } else if was_there(b) && changed.contains_key(&b) {
                (b, a)
            } else if was_there(a) {
                (a, b)
            } else if was_there(b) {
                (b, a)
            } else {
                continue;
            };
            let other = self.new.figure.report_id(&ItemRef::Edge(other));
            changed
                .entry(mine)
                .or_insert((RouteChange::Crossing, Vec::new()))
                .1
                .push(format!("{verb} {other}"));
        }
    }
}
