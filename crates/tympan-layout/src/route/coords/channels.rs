//! The routes that turn in a gap: which track each takes there, how wide that makes the gap,
//! and the stretch of each leg its label has.

use std::collections::BTreeMap;

use tympan_model::figure::Side;
use tympan_model::id::Name;

use crate::block::{add, floor_whole, half, sub, up_whole};
use crate::channel::{Leg, Run, tracks};
use crate::grid::Demand;
use crate::place::{Arrangement, Measured};
use crate::ports::{border, side_key, sideways};
use crate::route::room::{air, gap_size, label_end, label_need, require_gap};
use crate::route::types::{Home, Pen, Plan, Shape, Sides, Trunk, fixed_gap, frame};
use crate::route::ways::gap_between;

/// A gap of a grid: by the grid's container, columns or rows, and the gap's index.
type Gap<'a> = (Option<&'a Name>, bool, usize);

/// Fixed gaps smaller than what turns in them: grid, columns or rows, gap, size, least.
type Misfit = (Option<Name>, bool, usize, i64, i64);

/// The plans that turn in each gap, and where each would turn.
type Turning<'a> = BTreeMap<Gap<'a>, Vec<(usize, Run)>>;

/// What the gaps give the routes that turn in them.
pub(super) struct Channels {
    /// Where each plan turns.
    pub(super) turns: BTreeMap<usize, i64>,
    pub(super) homes: BTreeMap<usize, Home>,
    pub(super) misfits: Vec<Misfit>,
}

/// Asks every gap for the room its routes turn in, and gives each route its track.
pub(super) fn channels(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'_>],
    sides: &Sides,
    need: &mut Demand,
) -> Channels {
    let mut made = Channels {
        turns: BTreeMap::new(),
        homes: BTreeMap::new(),
        misfits: Vec::new(),
    };
    let turning = turning(measured, arrangement, plans, sides, need, &mut made.misfits);
    for ((grid, columns, gap), routes) in turning {
        let channel = Channel {
            measured,
            arrangement,
            plans,
            sides,
            grid,
            columns,
            gap,
        };
        channel.lay(&routes, need, &mut made);
    }
    made
}

/// Every simple route asks its gaps for a turn's room; those that turn in one are collected.
fn turning<'a>(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    plans: &[Plan<'a>],
    sides: &Sides,
    need: &mut Demand,
    too_narrow: &mut Vec<Misfit>,
) -> Turning<'a> {
    let mut channels = Turning::new();
    for (p, plan) in plans.iter().enumerate() {
        let Some(way) = plan.way() else { continue };
        let simple = matches!(
            way.shape,
            Shape::Straight | Shape::Elbow | Shape::Channel(_)
        );
        for (columns, gap) in plan.boundaries().filter(|_| simple && !plan.returns()) {
            require_gap(need, plan.grid, columns, gap, plan.pen.lead());
            let (start, end) = gap_size(arrangement, plan.grid, columns, gap);
            let size = sub(end, start);
            let least = up_whole(plan.pen.head_leg(1));
            if way.shape == Shape::Straight
                && sideways(way.leave) == columns
                && size < least
                && fixed_gap(measured, plan.grid, columns, gap).is_some()
            {
                too_narrow.push((plan.grid.cloned(), columns, gap, size, least));
            }
        }
        if let Shape::Channel(gap) = way.shape
            && let (Some(from), Some(to)) = (sides.at(p, false), sides.at(p, true))
            && from != to
        {
            let high = |side: Side| matches!(side, Side::W | Side::N);
            let legs = vec![
                Leg {
                    at: from,
                    high: high(way.leave),
                },
                Leg {
                    at: to,
                    high: high(way.enter),
                },
            ];
            channels
                .entry((plan.grid, sideways(way.leave), gap))
                .or_default()
                .push((p, Run { legs }));
        }
    }
    channels
}

/// The room on each side of a gap's tracks, and the labels that asked for it.
struct Leads {
    /// Before the first track and after the last.
    leads: (i64, i64),
    /// For each labelled route: the plan, its labelled leg, whether that is on the low side,
    /// and where the leg starts from there.
    ends: Vec<(usize, usize, bool, i64)>,
}

/// One gap that routes turn in.
struct Channel<'a, 'm, 'p> {
    measured: &'a Measured<'m>,
    arrangement: &'a Arrangement,
    plans: &'a [Plan<'p>],
    sides: &'a Sides,
    grid: Option<&'p Name>,
    columns: bool,
    gap: usize,
}

impl<'p> Channel<'_, '_, 'p> {
    fn lay(&self, routes: &[(usize, Run)], need: &mut Demand, made: &mut Channels) {
        let plans = self.plans;
        let (grid, columns, gap) = (self.grid, self.columns, self.gap);
        let pens = || {
            routes
                .iter()
                .filter_map(|(p, _)| plans.get(*p))
                .map(|p| p.pen)
        };
        let pitch = pens().map(|p| p.pitch).max().unwrap_or(0);
        let lead = pens().map(Pen::lead).max().unwrap_or(0);
        let near = pens().map(|p| add(p.width, p.radius)).max().unwrap_or(0);
        let least = pens()
            .map(|p| add(p.head_leg(2), p.tail_leg()))
            .max()
            .unwrap_or(0);
        let (runs, group) = self.runs(routes);
        let at_rows = routes
            .iter()
            .any(|(p, _)| plans.get(*p).is_some_and(Plan::at_rows));
        let (track, count) = tracks(&runs, near, at_rows);
        let span = pitch.saturating_mul(i64::try_from(count.saturating_sub(1)).unwrap_or(0));
        let (start, end) = gap_size(self.arrangement, grid, columns, gap);

        let Leads { leads, ends } = self.leads(routes, lead, &mut made.homes);
        require_gap(need, grid, columns, gap, add(add(leads.0, leads.1), span));
        let size = sub(end, start);
        if size < add(least, span) && fixed_gap(self.measured, grid, columns, gap).is_some() {
            made.misfits
                .push((grid.cloned(), columns, gap, size, add(least, span)));
        }
        let spare = sub(size, add(add(leads.0, leads.1), span));
        let first = if spare >= 0 {
            add(add(start, leads.0), half(spare))
        } else {
            add(start, half(sub(size, span)))
        };
        for (p, leg, low, port) in ends {
            let home = if low {
                (port, add(start, leads.0))
            } else {
                (sub(end, leads.1), port)
            };
            made.homes.insert(p, (leg, Some(home)));
        }
        // Edges of one trunk that share an end turn on one line.
        let mut trunks: BTreeMap<(&Trunk, &Name, bool), i64> = BTreeMap::new();
        for ((p, _), run) in routes.iter().zip(group) {
            let t = track.get(run).copied().unwrap_or(0);
            let t = i64::try_from(t).unwrap_or(0);
            let mut turn = floor_whole(add(first, pitch.saturating_mul(t)));
            if let Some(plan) = plans.get(*p)
                && let Some(trunk) = &plan.trunk
            {
                let keys = [
                    (trunk, &plan.decl.from.value, false),
                    (trunk, &plan.decl.to.value, true),
                ];
                if let Some(&known) = keys.iter().find_map(|k| trunks.get(k)) {
                    turn = known;
                }
                for key in keys {
                    trunks.entry(key).or_insert(turn);
                }
            }
            made.turns.insert(*p, turn);
        }
    }

    /// What refers to one row turns on one line, and is one run. Returns the runs, and the run
    /// of each route.
    fn runs(&self, routes: &[(usize, Run)]) -> (Vec<Run>, Vec<usize>) {
        let mut runs: Vec<Run> = Vec::new();
        let mut group = Vec::with_capacity(routes.len());
        let mut together: BTreeMap<(&Trunk, u8), usize> = BTreeMap::new();
        for (p, run) in routes {
            let plan = self.plans.get(*p);
            let join = plan.and_then(|plan| match &plan.trunk {
                Some(trunk @ Trunk::Row(..)) => Some((trunk, side_key(plan.way()?.enter))),
                _ => None,
            });
            let known = join.and_then(|join| together.get(&join).copied());
            if let Some(joined) = known.and_then(|i| runs.get_mut(i)) {
                joined.legs.extend(&run.legs);
            } else {
                if let Some(join) = join {
                    together.insert(join, runs.len());
                }
                runs.push(run.clone());
            }
            group.push(known.unwrap_or(runs.len().saturating_sub(1)));
        }
        (runs, group)
    }

    /// The room on each side of the tracks: a route's own, or more for a label there. A label
    /// that stands level across the gap has its home at once.
    fn leads(
        &self,
        routes: &[(usize, Run)],
        lead: i64,
        homes: &mut BTreeMap<usize, Home>,
    ) -> Leads {
        let plans = self.plans;
        let (grid, columns, gap) = (self.grid, self.columns, self.gap);
        let mut found = Leads {
            leads: (lead, lead),
            ends: Vec::new(),
        };
        // Lines that go straight through the gap carry their labels beside the turns, so they
        // need the same room as those that turn.
        let through = plans.iter().enumerate().filter_map(|(p, plan)| {
            let way = plan.way()?;
            let here = way.shape == Shape::Straight
                && plan.grid == grid
                && sideways(way.leave) == columns
                && gap_between(plan, columns) == Some(gap);
            here.then_some((p, None))
        });
        let reach = |run: &Run| match run.legs.as_slice() {
            [a, b] => sub(a.at, b.at).saturating_abs(),
            _ => 0,
        };
        let turning = routes.iter().map(|(p, run)| (*p, Some(reach(run))));
        for (p, run) in turning.chain(through) {
            self.lead_of(p, run, &mut found, homes);
        }
        found
    }

    /// Makes room for the label of one route of the gap; `run` is how far along the gap a
    /// route that turns there goes.
    fn lead_of(
        &self,
        p: usize,
        run: Option<i64>,
        found: &mut Leads,
        homes: &mut BTreeMap<usize, Home>,
    ) {
        let columns = self.columns;
        let Some((plan, way)) = self.plans.get(p).and_then(|plan| Some((plan, plan.way()?))) else {
            return;
        };
        let Some(text) = self.measured.labels.get(&plan.number) else {
            return;
        };
        let (branch, target) = self.labelled_end(p, plan, way);
        let pen = plan.pen;
        // The source is on the low side when the route leaves east or south.
        let side = if target { way.enter } else { way.leave };
        let low = matches!(side, Side::E | Side::S);
        let level_middle = !columns
            && !branch
            && run.is_some_and(|reach| reach >= label_need(pen, text, true, false));
        if level_middle {
            let above = add(add(pen.label_gap, pen.label_gap), pen.width);
            found.leads.0 = found.leads.0.max(add(text.height(), above));
            homes.insert(p, (1, None));
            return;
        }
        let (name, side) = if target {
            (&plan.decl.to.value, way.enter)
        } else {
            (&plan.decl.from.value, way.leave)
        };
        let port = border(frame(self.arrangement, name), side);
        let (start, end) = gap_size(self.arrangement, self.grid, columns, self.gap);
        let edge = if low { start } else { end };
        // A label stands wholly inside a container or wholly outside it, so for a box
        // inside one only the gap itself counts.
        let nested = self.measured.figure.parent_of(name) != plan.grid;
        let outside = if nested {
            0
        } else {
            sub(port, edge).saturating_abs()
        };
        let air = if columns {
            0
        } else {
            air(self.measured, plan, self.gap)
        };
        // A branch that turns into a level drop has its label clear of that bend as well,
        // so that the labels of a fork all find room above their lines.
        let bend = if branch && columns { pen.radius } else { 0 };
        let taken = add(add(label_need(pen, text, columns, target), air), bend);
        let need = sub(taken, outside);
        if low {
            found.leads.0 = found.leads.0.max(up_whole(need));
        } else {
            found.leads.1 = found.leads.1.max(up_whole(need));
        }
        let from = if nested { edge } else { port };
        let leg = if target && run.is_some() { 2 } else { 0 };
        found.ends.push((p, leg, low, from));
    }

    /// Whether a route is a branch of a fork, and whether its label is by its target.
    fn labelled_end(
        &self,
        p: usize,
        plan: &Plan<'p>,
        way: crate::route::types::Way,
    ) -> (bool, bool) {
        let count = self.sides.counts.get(p).copied().unwrap_or_default();
        // A straight line has its label at the end a Z would.
        // A branch of a fork (automatic or named trunk) is labelled on its drop, where it is
        // by itself.
        let named_fork = matches!(plan.trunk, Some(Trunk::Named(_)))
            && self
                .plans
                .iter()
                .filter(|other| {
                    other.trunk == plan.trunk && other.decl.from.value == plan.decl.from.value
                })
                .count()
                > 1;
        let branch = matches!(plan.trunk, Some(Trunk::Fork(..))) || named_fork;
        let target = branch || label_end(way, count).unwrap_or(count[0] > count[1]);
        (branch, target)
    }
}
