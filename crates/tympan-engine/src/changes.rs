//! What differs between two placed versions of a figure ([diagnostics RFC, "What changed since
//! an earlier version"]). It states facts of the two drawings and of the two sources; it does
//! not guess which edit moved what.
//!
//! [diagnostics RFC, "What changed since an earlier version"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#what-changed-since-an-earlier-version

mod chart;
mod timeline;

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Rect, admit, crossings};
use tympan_model::diag::{
    Bounds, ChangedRoute, Changes, ChartChanges, Moved, Resize, Resized, RouteChange, Size,
    SourceChange, TimelineChanges, Units,
};
use tympan_model::figure::{Figure, Grid};
use tympan_model::id::{ChartPart, ItemRef, Name};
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

/// Which edge of the earlier version each edge of the later one is: by `id`; then by `from`,
/// `to` and label; then by `from` and `to`; alike ones in their order.
fn matched(old: &Figure, new: &Figure) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = vec![None; new.edges.len()];
    let mut free: BTreeSet<usize> = (0..old.edges.len()).collect();
    for round in 0..3 {
        // The earlier edges still free, by what this round compares, in their order.
        let mut by: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, edge) in old.edges.iter().enumerate().rev() {
            if free.contains(&i)
                && let Some(key) = key(round, edge)
            {
                by.entry(key).or_default().push(i);
            }
        }
        for (edge, slot) in new.edges.iter().zip(&mut found) {
            if slot.is_none()
                && let Some(i) = key(round, edge).and_then(|k| by.get_mut(&k)?.pop())
            {
                free.remove(&i);
                *slot = Some(i);
            }
        }
    }
    found
}

fn key(round: u8, edge: &tympan_model::figure::EdgeDecl) -> Option<String> {
    let end = |name: &Name, row: Option<&str>| {
        row.map_or_else(|| name.to_string(), |row| format!("{name}.{row}"))
    };
    let ends = format!(
        "{}>{}",
        end(&edge.from.value, edge.row(false)),
        end(&edge.to.value, edge.row(true))
    );
    match round {
        0 => edge.id.as_ref().map(|id| id.value.to_string()),
        1 => Some(format!(
            "{ends}>{:?}",
            edge.label.as_ref().map(|l| &l.value)
        )),
        _ => Some(ends),
    }
}

/// Which step of the later version each step of the earlier one is: the one with its id, which
/// follows from its ends and its words.
fn matched_steps(old: &Figure, new: &Figure) -> BTreeMap<usize, usize> {
    let (Some(was), Some(is)) = (old.sequence(), new.sequence()) else {
        return BTreeMap::new();
    };
    let by: BTreeMap<String, usize> = is
        .steps
        .iter()
        .enumerate()
        .map(|(j, step)| (step.id.to_string(), j))
        .collect();
    was.steps
        .iter()
        .enumerate()
        .filter_map(|(i, step)| Some((i, *by.get(&step.id.to_string())?)))
        .collect()
}

/// Something with a rectangle. An edge is named by its index in the later version, or in the
/// earlier one when it is gone.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Thing {
    Item(ItemRef),
    Gone(ItemRef),
}

/// The rectangles of the boxes and of every text, in the order layout placed them.
fn rects(placed: &Placed, named: impl Fn(&ItemRef) -> Thing) -> Vec<(Thing, Rect)> {
    let mut order: Vec<(Thing, Rect)> = Vec::new();
    let mut at: BTreeMap<Thing, usize> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if matches!(what, ItemRef::Edge(_) | ItemRef::EdgeMark(_)) {
            continue;
        }
        // The area of a sequence is as large as what is in it.
        if chart::counted_apart(what) || matches!(what, ItemRef::Sequence) {
            continue;
        }
        let thing = named(what);
        let r = item.rect;
        match at.get(&thing).and_then(|&i| order.get_mut(i)) {
            // A text of several lines is one thing.
            Some((_, all)) => {
                all.x0 = all.x0.min(r.x0);
                all.y0 = all.y0.min(r.y0);
                all.x1 = all.x1.max(r.x1);
                all.y1 = all.y1.max(r.y1);
            }
            None => {
                at.insert(thing.clone(), order.len());
                order.push((thing, r));
            }
        }
    }
    order
}

/// The pairs of edges that cross.
pub(crate) fn crossed(placed: &Placed) -> BTreeSet<(usize, usize)> {
    let mut scene = placed.scene().clone();
    scene.allows.clear();
    let Ok(admitted) = admit(scene) else {
        return BTreeSet::new();
    };
    let edge = |e: usize| {
        let first = admitted.scene().edges.get(e)?.first;
        let &ItemRef::Edge(n) = placed.items().get(first)? else {
            return None;
        };
        Some(n)
    };
    crossings(&admitted)
        .into_iter()
        .filter_map(|(a, b)| Some((edge(a)?, edge(b)?)))
        .collect()
}

/// Where each box stands in the pictures of the grids: its container and its cells.
fn cells(figure: &Figure) -> BTreeMap<Name, (Option<Name>, [usize; 4])> {
    let mut found = BTreeMap::new();
    let mut grid = |of: Option<&Name>, grid: &Grid| {
        for area in grid.areas.value.areas() {
            let cells = [area.column, area.row, area.columns, area.rows];
            found.insert(area.name.clone(), (of.cloned(), cells));
        }
    };
    grid(None, &figure.grid);
    for decl in &figure.boxes {
        if let Some(container) = &decl.container {
            grid(Some(&decl.name.value), &container.grid);
        }
    }
    found
}

/// What the source changes speak of.
struct Spoken {
    boxes: BTreeSet<Name>,
    /// By index in the later version.
    edges: BTreeSet<usize>,
    /// The steps of the later version that the earlier one has not.
    steps: BTreeSet<usize>,
    /// Key entries touched by the source changes.
    keys: BTreeSet<usize>,
    title: bool,
}

impl Spoken {
    fn new(old: &Figure, new: &Figure, pairs: &[Option<usize>], source: &[SourceChange]) -> Spoken {
        let touched = |path: &str| {
            source.iter().any(|c| {
                c.path
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('.'))
            })
        };
        let was = cells(old);
        let is = cells(new);
        let boxes = is
            .iter()
            .filter(|(name, at)| {
                was.get(*name) != Some(*at)
                    || touched(&format!("box.{name}"))
                    || touched(&format!("chart.{name}"))
            })
            .map(|(name, _)| name.clone())
            .collect();
        let moved_edges: BTreeSet<&str> = source
            .iter()
            .filter(|c| c.op == tympan_model::diag::ChangeOp::Move)
            .map(|c| c.path.as_str())
            .collect();
        let table_touched = |table: &str| {
            source.iter().any(|c| {
                c.path
                    .strip_prefix(table)
                    .and_then(|rest| rest.strip_prefix('.'))
                    .is_some_and(|key| !key.starts_with("to[") && !key.starts_with("from["))
            })
        };
        let edges = pairs
            .iter()
            .enumerate()
            .filter(|(j, was)| {
                let path = new.edge_path(*j);
                let by_table = new
                    .edges
                    .get(*j)
                    .and_then(tympan_model::figure::EdgeDecl::table_path)
                    .is_some_and(table_touched);
                was.is_none() || touched(&path) || by_table || moved_edges.contains(path.as_str())
            })
            .map(|(j, _)| j)
            .collect();
        let kept: BTreeSet<usize> = matched_steps(old, new).into_values().collect();
        let steps = new.sequence().map_or(0, |s| s.steps.len());
        let keys = (0..new.key.len())
            .filter(|&k| {
                let path = format!("key[{k}]");
                source.iter().any(|c| {
                    c.path == path
                        || c.path
                            .strip_prefix(&path)
                            .is_some_and(|rest| rest.starts_with('.'))
                })
            })
            .collect();
        Spoken {
            steps: (0..steps).filter(|j| !kept.contains(j)).collect(),
            keys,
            boxes,
            edges,
            title: source.iter().any(|c| c.path == "figure.title"),
        }
    }

    fn of(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Figure => self.title,
            ItemRef::Box(name)
            | ItemRef::BoxLabel(name)
            | ItemRef::BoxNote(name)
            | ItemRef::Row(name, ..) => self.boxes.contains(name),
            ItemRef::Chart(name, _) => self.boxes.contains(name),
            ItemRef::Edge(n)
            | ItemRef::EdgeLabel(n)
            | ItemRef::EndLabel(n, _)
            | ItemRef::EdgeMark(n) => self.edges.contains(n),
            ItemRef::Step(n) => self.steps.contains(n),
            ItemRef::Key(n, _) => self.keys.contains(n),
            ItemRef::Sequence => false,
        }
    }
}

/// The displacement from `a` to `b`, if `b` is `a` elsewhere.
fn displaced(a: Rect, b: Rect) -> Option<(i32, i32)> {
    let size = |r: Rect| (r.x1.saturating_sub(r.x0), r.y1.saturating_sub(r.y0));
    (size(a) == size(b)).then(|| (b.x0.saturating_sub(a.x0), b.y0.saturating_sub(a.y0)))
}

/// The displacement of a route whose every corner moved alike.
fn translated(a: &[[Units; 2]], b: &[[Units; 2]]) -> Option<(i32, i32)> {
    let delta = |(p, q): (&[Units; 2], &[Units; 2])| {
        (q[0].0.saturating_sub(p[0].0), q[1].0.saturating_sub(p[1].0))
    };
    let first = a.iter().zip(b).next().map(delta)?;
    (a.len() == b.len() && a.iter().zip(b).map(delta).all(|d| d == first)).then_some(first)
}

/// The things that moved, gathered by displacement.
#[derive(Default)]
struct Groups(BTreeMap<(bool, i32, i32), Vec<String>>);

impl Groups {
    fn add(&mut self, named: bool, by: (i32, i32), id: String) {
        // `false < true`: what the edit names is listed first.
        self.0.entry((!named, by.0, by.1)).or_default().push(id);
    }

    fn listed(self) -> Vec<Moved> {
        let mut all: Vec<Moved> = self
            .0
            .into_iter()
            .map(|((unnamed, dx, dy), ids)| Moved {
                dx: Units(dx),
                dy: Units(dy),
                named: !unnamed,
                ids,
            })
            .collect();
        // The larger groups first; the order of the keys settles the rest.
        all.sort_by_key(|g| (!g.named, std::cmp::Reverse(g.ids.len())));
        all
    }
}

/// A side of a box, as a reader says it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Side::Left => "on the left",
            Side::Right => "on the right",
            Side::Top => "at the top",
            Side::Bottom => "at the bottom",
        }
    }

    /// The side of `r` nearest to an end of a route.
    fn of(end: [Units; 2], r: Rect) -> Side {
        let far = |a: i32, b: i32| a.saturating_sub(b).saturating_abs();
        let [Units(x), Units(y)] = end;
        [
            (far(x, r.x0), Side::Left),
            (far(x, r.x1), Side::Right),
            (far(y, r.y0), Side::Top),
            (far(y, r.y1), Side::Bottom),
        ]
        .into_iter()
        .min_by_key(|&(d, _)| d)
        .map_or(Side::Left, |(_, side)| side)
    }
}

/// The way each leg runs.
fn headings(points: &[[Units; 2]]) -> Vec<(i32, i32)> {
    points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(p, q)| {
            (
                q[0].0.saturating_sub(p[0].0).signum(),
                q[1].0.saturating_sub(p[1].0).signum(),
            )
        })
        .collect()
}

/// On which side of `r` a leg runs past it: -1 before (left or above), 1 after, `None` when it
/// does not run past it.
fn passes(p: [Units; 2], q: [Units; 2], r: Rect) -> Option<(bool, i32)> {
    let vertical = p[0] == q[0];
    let (across, a, b, low, high, from, to) = if vertical {
        (p[0].0, p[1].0, q[1].0, r.x0, r.x1, r.y0, r.y1)
    } else {
        (p[1].0, p[0].0, q[0].0, r.y0, r.y1, r.x0, r.x1)
    };
    if a.min(b) >= to || a.max(b) <= from {
        return None;
    }
    if across <= low {
        Some((vertical, -1))
    } else if across >= high {
        Some((vertical, 1))
    } else {
        None
    }
}

/// The boxes or timeline items of both versions by name, earlier and later.
type Both = Vec<(String, Rect, Rect)>;

/// The inner legs that now run past the other side of a box.
fn flips(before: &[[Units; 2]], after: &[[Units; 2]], boxes: &Both) -> Vec<String> {
    let legs = |points: &[[Units; 2]]| -> Vec<([Units; 2], [Units; 2])> {
        points
            .iter()
            .copied()
            .zip(points.iter().copied().skip(1))
            .collect()
    };
    let count = before.len().saturating_sub(1);
    let mut notes = Vec::new();
    for (i, ((a, b), (c, d))) in legs(before).into_iter().zip(legs(after)).enumerate() {
        // The first and last legs go where their ends are.
        if i == 0 || i.saturating_add(1) >= count {
            continue;
        }
        let mut now: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (name, old, new) in boxes {
            let (Some((vertical, was)), Some((_, is))) = (passes(a, b, *old), passes(c, d, *new))
            else {
                continue;
            };
            let word = match (was == is, vertical, is) {
                (true, _, _) => continue,
                (false, true, 1) => "to the right of",
                (false, true, _) => "to the left of",
                (false, false, 1) => "below",
                (false, false, _) => "above",
            };
            now.entry(word).or_default().push(format!("'{name}'"));
        }
        for (word, names) in now {
            let leg = i.saturating_add(1);
            notes.push(format!("leg {leg} now passes {word} {}", names.join(", ")));
        }
    }
    notes
}

/// How a route changed, and in what words.
fn route_change(
    before: &[[Units; 2]],
    after: &[[Units; 2]],
    ends: [(&str, Rect, Rect); 2],
    boxes: &Both,
) -> (RouteChange, Vec<String>) {
    let mut notes = Vec::new();
    let tips = [
        (before.first(), after.first(), "leaves"),
        (before.last(), after.last(), "enters"),
    ];
    for ((was, is, verb), (name, old, new)) in tips.into_iter().zip(ends) {
        if let (Some(&was), Some(&is)) = (was, is) {
            let (was, is) = (Side::of(was, old), Side::of(is, new));
            if was != is {
                notes.push(format!(
                    "{verb} '{name}' {} (was {})",
                    is.word(),
                    was.word()
                ));
            }
        }
    }
    let (was, is) = (headings(before), headings(after));
    if was != is {
        if notes.is_empty() {
            let (was, is) = (was.len(), is.len());
            notes.push(format!("takes another path: {is} leg(s), before {was}"));
        }
        return (RouteChange::Rerouted, notes);
    }
    notes.extend(flips(before, after, boxes));
    let change = if notes.is_empty() {
        RouteChange::Reshaped
    } else {
        RouteChange::Rerouted
    };
    (change, notes)
}

struct Comparer<'a> {
    old: Laid<'a>,
    new: Laid<'a>,
    /// The earlier edge of each later one.
    pairs: Vec<Option<usize>>,
    /// The later edge of each earlier one.
    back: BTreeMap<usize, usize>,
    /// The later step of each earlier one.
    steps: BTreeMap<usize, usize>,
    spoken: Spoken,
    groups: Groups,
    added: Vec<String>,
    removed: Vec<String>,
    resized: Vec<Resized>,
    routes: Vec<ChangedRoute>,
    unmoved: usize,
    /// For two versions of a standalone chart.
    chart: Option<(chart::Matched, ChartChanges)>,
    /// For embedded charts matched by id between two diagram versions.
    charts: BTreeMap<Name, (chart::Matched, ChartChanges)>,
    /// For two versions of a timeline.
    timeline: Option<(timeline::Matched, TimelineChanges)>,
    source: &'a [SourceChange],
}

impl Comparer<'_> {
    fn id(&self, thing: &Thing) -> String {
        match thing {
            Thing::Item(item) => self.new.figure.report_id(item),
            Thing::Gone(item) => self.old.figure.report_id(item),
        }
    }

    /// An item of the earlier version in the terms of the later one.
    fn renamed(&self, item: &ItemRef) -> Thing {
        let edge = |n: &usize, of: fn(usize) -> ItemRef| {
            self.back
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
            ItemRef::Figure
            | ItemRef::BoxLabel(_)
            | ItemRef::BoxNote(_)
            | ItemRef::Row(..)
            | ItemRef::Sequence
            | ItemRef::Key(..) => Thing::Item(item.clone()),
            ItemRef::Step(n) => self.steps.get(n).map_or_else(
                || Thing::Gone(item.clone()),
                |&j| Thing::Item(ItemRef::Step(j)),
            ),
            ItemRef::Chart(name, part) => {
                if let (Some((matched, _)), Some(now)) =
                    (&self.timeline, self.new.figure.timeline())
                {
                    return match matched.part(*part) {
                        Some(part) => Thing::Item(ItemRef::Chart(now.name.value.clone(), part)),
                        None => Thing::Gone(ItemRef::Chart(name.clone(), *part)),
                    };
                }
                if let Some((m, _)) = self.charts.get(name) {
                    return match m.part(*part) {
                        Some(part) => Thing::Item(ItemRef::Chart(name.clone(), part)),
                        None => Thing::Gone(ItemRef::Chart(name.clone(), *part)),
                    };
                }
                let as_now = self.chart.as_ref().and_then(|(m, _)| m.part(*part));
                let now = self.new.figure.chart().map(|c| c.name.value.clone());
                match (now, as_now) {
                    (Some(now), Some(part)) => Thing::Item(ItemRef::Chart(now, part)),
                    _ => Thing::Gone(ItemRef::Chart(name.clone(), *part)),
                }
            }
        }
    }

    /// Whether the source changes speak of `item`.
    fn speaks(&self, item: &ItemRef) -> bool {
        if let (Some((_, data)), Some(now)) = (&self.timeline, self.new.figure.timeline()) {
            return match item {
                ItemRef::Chart(_, part) => timeline::named(self.source, data, now, *part),
                ItemRef::Edge(n) | ItemRef::EdgeMark(n) => {
                    timeline::arrow_named(self.source, data, now, *n)
                }
                ItemRef::Figure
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
            && let (Some((_, data)), Some(now)) =
                (self.charts.get(name), self.new.figure.chart_named(name))
        {
            return chart::named(self.source, data, now, *part) || self.spoken.of(item);
        }
        match (item, &self.chart, self.new.figure.chart()) {
            (ItemRef::Chart(_, part), Some((_, data)), Some(now)) => {
                chart::named(self.source, data, now, *part)
            }
            _ => self.spoken.of(item),
        }
    }

    fn resized(&mut self, item: &ItemRef, before: Rect, after: Rect) {
        self.resized.push(Resized {
            id: self.new.figure.report_id(item),
            named: self.speaks(item),
            before: Bounds::from(before),
            after: Bounds::from(after),
        });
    }

    /// The boxes, the title and the texts.
    fn rectangles(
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
                self.added.push(self.id(thing));
                continue;
            };
            let named = self.speaks(item);
            // A box's own text goes with its box, and is listed only for moving inside it.
            if let ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) | ItemRef::Row(name, ..) = item
            {
                let of = Thing::Item(ItemRef::Box(name.clone()));
                if let (Some(&a), Some(&b)) = (before.get(&of), after.get(&of))
                    && let Some(went) = displaced(a, b)
                {
                    match displaced(old, *rect) {
                        Some(by) if by == went => {}
                        Some(by) => self.groups.add(named, by, self.id(thing)),
                        None => self.resized(item, old, *rect),
                    }
                }
                continue;
            }
            // A timeline item's own label goes with its bar/diamond when it moves the same way.
            if let ItemRef::Chart(name, ChartPart::ItemLabel(n)) = item {
                let of = Thing::Item(ItemRef::Chart(name.clone(), ChartPart::Item(*n)));
                if let (Some(&a), Some(&b)) = (before.get(&of), after.get(&of))
                    && let Some(went) = displaced(a, b)
                {
                    match displaced(old, *rect) {
                        Some(by) if by == went => continue,
                        Some(by) => {
                            self.groups.add(named, by, self.id(thing));
                            continue;
                        }
                        None => {
                            self.resized(item, old, *rect);
                            continue;
                        }
                    }
                }
            }
            // An embedded chart's labels ride along with its chart box when displaced alike.
            if let ItemRef::Chart(name, _) = item
                && !self.new.figure.embedded_charts().is_empty()
            {
                let of = Thing::Item(ItemRef::Box(name.clone()));
                if let (Some(&a), Some(&b)) = (before.get(&of), after.get(&of))
                    && let Some(went) = displaced(a, b)
                {
                    match displaced(old, *rect) {
                        Some(by) if by == went => continue,
                        Some(by) => {
                            self.groups.add(named, by, self.id(thing));
                            continue;
                        }
                        None => {
                            self.resized(item, old, *rect);
                            continue;
                        }
                    }
                }
            }
            match displaced(old, *rect) {
                Some((0, 0)) => self.unmoved = self.unmoved.saturating_add(1),
                // A label that went as its route did says nothing more.
                Some(by)
                    if matches!(item, ItemRef::EdgeLabel(n) | ItemRef::EndLabel(n, _)
                        if routes.get(n) == Some(&by)) => {}
                Some(by) => self.groups.add(named, by, self.id(thing)),
                None => self.resized(item, old, *rect),
            }
        }
        for (thing, _) in was {
            if !after.contains_key(thing) {
                self.removed.push(self.id(thing));
            }
        }
    }

    /// The routes, and the displacement of each that only moved.
    fn routes(
        &mut self,
        was: &[(usize, Points)],
        is: &[(usize, Points)],
        boxes: &Both,
    ) -> BTreeMap<usize, (i32, i32)> {
        let before: BTreeMap<usize, &Points> = was
            .iter()
            .filter_map(|(n, p)| Some((*self.back.get(n)?, p)))
            .collect();
        let of: BTreeMap<&str, (Rect, Rect)> = boxes
            .iter()
            .map(|(n, a, b)| (n.as_str(), (*a, *b)))
            .collect();
        let crossed_before: BTreeSet<(usize, usize)> = crossed(self.old.placed)
            .into_iter()
            .filter_map(|(a, b)| {
                let (a, b) = (*self.back.get(&a)?, *self.back.get(&b)?);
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
                self.added
                    .push(self.new.figure.report_id(&ItemRef::Edge(*j)));
                continue;
            };
            if let Some(by) = translated(before, after) {
                translations.insert(*j, by);
                if by == (0, 0) {
                    self.unmoved = self.unmoved.saturating_add(1);
                } else {
                    let item = ItemRef::Edge(*j);
                    let id = self.new.figure.report_id(&item);
                    self.groups.add(self.speaks(&item), by, id);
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
            if !self.back.contains_key(&j) {
                self.removed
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
            self.routes.push(ChangedRoute {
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
    fn crossing_notes(
        &self,
        before: &BTreeSet<(usize, usize)>,
        after: &BTreeSet<(usize, usize)>,
        changed: &mut BTreeMap<usize, (RouteChange, Vec<String>)>,
    ) {
        let kept = |pair: &&(usize, usize)| {
            self.pairs.get(pair.0).is_some_and(Option::is_some)
                && self.pairs.get(pair.1).is_some_and(Option::is_some)
        };
        let gained = after.difference(before).map(|&p| (p, "now crosses"));
        let lost = before
            .difference(after)
            .filter(kept)
            .map(|&p| (p, "no longer crosses"));
        for ((a, b), verb) in gained.chain(lost) {
            // Of the two, one that was there before, and preferably one that changed.
            let was_there = |n: usize| self.pairs.get(n).is_some_and(Option::is_some);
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
    let chart = old.figure.chart().zip(new.figure.chart()).map(|(was, is)| {
        let matched = chart::Matched::new(was, is);
        let data = chart::compare(was, old.placed, is, new.placed, &matched);
        (matched, data)
    });
    let mut charts: BTreeMap<Name, (chart::Matched, ChartChanges)> = BTreeMap::new();
    for is in new.figure.embedded_charts() {
        if let Some(was) = old.figure.chart_named(&is.name.value) {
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
    let mut comparer = Comparer {
        chart,
        charts,
        timeline: timeline_pair,
        source: &source,
        old,
        new,
        pairs,
        back,
        steps: matched_steps(old.figure, new.figure),
        spoken,
        groups: Groups::default(),
        added: Vec::new(),
        removed: Vec::new(),
        resized: Vec::new(),
        routes: Vec::new(),
        unmoved: 0,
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
    let moved = comparer.groups.listed();
    let chart = comparer.chart.map(|(_, data)| data);
    let charts: BTreeMap<String, ChartChanges> = comparer
        .charts
        .into_iter()
        .filter(|(_, (_, data))| !data.is_empty())
        .map(|(name, (_, data))| (name.to_string(), data))
        .collect();
    let timeline = comparer.timeline.map(|(_, data)| data);
    let same = chart.as_ref().is_none_or(ChartChanges::is_empty)
        && charts.is_empty()
        && timeline.as_ref().is_none_or(TimelineChanges::is_empty)
        && source.is_empty()
        && canvas.is_none()
        && moved.is_empty()
        && comparer.added.is_empty()
        && comparer.removed.is_empty()
        && comparer.resized.is_empty()
        && comparer.routes.is_empty();
    Changes {
        before: before.to_owned(),
        same,
        chart,
        charts,
        timeline,
        source: source.clone(),
        canvas,
        added: comparer.added,
        removed: comparer.removed,
        moved,
        resized: comparer.resized,
        routes: comparer.routes,
        unmoved: comparer.unmoved,
    }
}
