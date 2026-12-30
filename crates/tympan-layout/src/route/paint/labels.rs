//! The labels of the edges and of their ends, beside the routes that are drawn.

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Rect, Role};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{EdgeDecl, Side};
use tympan_model::id::{ItemRef, Name};

use crate::labels;
use crate::place::{Arrangement, Measured, Sides as Border};
use crate::route::room::track_delta;
use crate::route::types::{Geometry, Plan, Shape, UNIT, Way};
use crate::scene::Out;

use super::canvas::around_lines;

/// The items that are containers holding an end of `edge`: those its label may stand in, as its
/// line may run through them. Any other box is in its way.
fn containers(measured: &Measured<'_>, out: &Out, edge: &EdgeDecl) -> BTreeSet<usize> {
    let holders: BTreeSet<&Name> = [&edge.from.value, &edge.to.value]
        .into_iter()
        .flat_map(|end| {
            std::iter::successors(measured.figure.parent_of(end), |name| {
                measured.figure.parent_of(name)
            })
        })
        .collect();
    (0..out.items.len())
        .filter(|&i| {
            // A container's symbol goes by its name too, and holds nothing.
            out.items.get(i).is_some_and(|item| item.role == Role::Box)
                && matches!(out.what(i), Some(ItemRef::Box(name)) if holders.contains(name))
        })
        .collect()
}

/// What the labels of a plan's line keep out of. Where keeping out of the padding leaves a
/// figure the checker refuses, and for a label the author offsets from its place, they are
/// placed as if there were none.
fn border_of(arrangement: &Arrangement, plan: &Plan<'_>) -> Border {
    if plan.tight || plan.decl.labels.offset.is_some() {
        Border::default()
    } else {
        arrangement.border
    }
}

/// The labels wanted next to the ends of a plan's route.
fn ends_of<'a>(
    measured: &'a Measured<'_>,
    arrangement: &Arrangement,
    plan: &Plan<'_>,
    (edge, points): (Option<usize>, &'a [(i64, i64)]),
) -> Vec<labels::Wanted<'a>> {
    let pen = plan.pen;
    [false, true]
        .into_iter()
        .filter_map(|to| {
            let text = measured.ends.get(&(plan.number, to))?;
            Some(labels::Wanted {
                text,
                color: plan.color.text,
                edge,
                number: plan.number,
                points,
                leg: 0,
                home: None,
                forced: None,
                end: Some(to),
                pen: labels::LabelPen {
                    stroke: pen.width,
                    gap: pen.label_gap,
                    margin: pen.label_margin,
                    head: pen.head_length,
                    tail: pen.tail_length,
                },
                border: border_of(arrangement, plan),
                side: None,
                outer_sides: None,
            })
        })
        .collect()
}

/// Which side of `leg` lies on the outside of a paired reciprocal's parallel tracks: true for
/// above a level leg or right of an upright one, false for below or left.
fn reciprocal_outer_side(
    plans: &[Plan<'_>],
    geometry: &Geometry,
    p: usize,
    leg: usize,
) -> Option<bool> {
    let rec = plans.get(p)?.reciprocal?;
    let mine = geometry.points.get(p)?.as_ref()?;
    let other = geometry.points.get(rec.partner)?.as_ref()?;
    let &[a, b] = mine.windows(2).nth(leg)? else {
        return None;
    };
    let delta = track_delta((a, b), other)?;
    if a.1 == b.1 {
        // Smaller y is upper track -> outer side is above (true); lower track -> below (false).
        Some(delta < 0)
    } else {
        // Larger x is right track -> outer side is right (true); left track -> left (false).
        Some(delta > 0)
    }
}

/// Per-leg `first_side` values pointing outward from a self-loop's arc.
fn loop_outer_sides(way: Way, points: &[(i64, i64)]) -> Option<[bool; 4]> {
    if way.shape != Shape::Loop {
        return None;
    }
    if way.leave != way.enter {
        let top = way.leave == Side::N;
        let right = way.enter == Side::E;
        return Some([!right, top, right, !top]);
    }
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return None;
    };
    match way.leave {
        Side::N | Side::S => {
            let crown = way.leave == Side::N;
            let first_left = first.0 <= last.0;
            Some([!first_left, crown, first_left, crown])
        }
        Side::E | Side::W => {
            let crown = way.leave == Side::E;
            let first_above = first.1 <= last.1;
            Some([first_above, crown, !first_above, crown])
        }
    }
}

/// What was settled for the end labels of an edge when its own label was placed: the side the
/// three take, the outer arc of a loop, and whether the ends are placed already.
type LabelSideChoice = (Option<bool>, Option<[bool; 4]>, bool);

/// A label the author offsets: the item and its margin, by how much, and the containers it may
/// stand in.
type Nudged = ((usize, i64), (i64, i64), BTreeSet<usize>);

/// The labels of one figure while they are placed.
struct Labelling<'a, 'm, 'p> {
    measured: &'a Measured<'m>,
    arrangement: &'a Arrangement,
    plans: &'a [Plan<'p>],
    geometry: &'a Geometry,
    out: &'a mut Out,
    canvas: Rect,
    sides: BTreeMap<usize, LabelSideChoice>,
    nudged: Vec<Nudged>,
    found: Vec<Diagnostic>,
}

impl<'a> Labelling<'a, '_, '_> {
    /// Places the label of the edge of plan `p`, whose entry among the checked edges is `edge`.
    fn edge_label(&mut self, p: usize, edge: Option<usize>) {
        let (measured, arrangement, geometry) = (self.measured, self.arrangement, self.geometry);
        let Some(plan) = self.plans.get(p) else {
            return;
        };
        let (Some(text), Some(Some(points)), Some(&(leg, home))) = (
            measured.labels.get(&plan.number),
            geometry.points.get(p),
            geometry.homes.get(&p),
        ) else {
            return;
        };
        let count = points.len().saturating_sub(1);
        let forced = plan
            .decl
            .labels
            .at
            .as_ref()
            .map(|at| (at, at.value.get().saturating_sub(1)));
        if let Some((at, leg)) = forced
            && leg >= count
        {
            let mut diagnostic = Diagnostic::new(
                Code::S013,
                format!(
                    "{} is {}, and the route has {count} leg{}, counted from 1 at 'from'.",
                    at.path,
                    at.value.get(),
                    if count == 1 { "" } else { "s" }
                ),
            );
            let item = ItemRef::EdgeLabel(plan.number);
            diagnostic
                .subjects
                .push(measured.figure.subject(Some(&item), &at.path, at.span));
            self.found.push(diagnostic);
            return;
        }
        let pen = plan.pen;
        // For certified curved/direct edges (`edge.is_none()`), sample exact de Casteljau arc
        // tangents & unit normals verified by the proved kernel predicate `curve_label_clear` (#430).
        if edge.is_none()
            && let (Some(&p_start), Some(&p_end)) = (points.first(), points.last())
        {
            let chosen = crate::route::curve_label::place_for_curve_ops(
                &self.out.ops,
                &self.out.items,
                p_start,
                p_end,
                text.width,
                text.height(),
                pen.label_gap.max(6 * UNIT),
            );
            labels::place_at(
                self.out,
                text,
                chosen.0,
                chosen.1,
                plan.number,
                plan.color.text,
            );
            return;
        }
        let recip_side =
            reciprocal_outer_side(self.plans, geometry, p, forced.map_or(leg, |(_, l)| l));
        let wanted = labels::Wanted {
            text,
            color: plan.color.text,
            edge,
            number: plan.number,
            points,
            leg,
            home,
            forced: forced.map(|(_, leg)| leg),
            pen: labels::LabelPen {
                stroke: pen.width,
                gap: pen.label_gap,
                margin: pen.label_margin,
                head: pen.head_length,
                tail: pen.tail_length,
            },
            end: None,
            border: border_of(arrangement, plan),
            side: recip_side,
            outer_sides: None,
        };
        self.beside(plan, wanted, recip_side);
    }

    /// Places a label beside its leg, having settled with the labels of the ends which side
    /// each takes.
    fn beside(
        &mut self,
        plan: &Plan<'_>,
        mut wanted: labels::Wanted<'a>,
        recip_side: Option<bool>,
    ) {
        let measured = self.measured;
        let points = wanted.points;
        let containers = containers(measured, self.out, plan.decl);
        let ends = ends_of(measured, self.arrangement, plan, (wanted.edge, points));
        let outer_arc = plan
            .way()
            .and_then(|w| loop_outer_sides(w, points))
            .filter(|_| !ends.is_empty() && !plan.tight);
        if let Some(arc) = outer_arc
            && labels::fits_outer_arc(
                self.out,
                &|i| containers.contains(&i),
                self.canvas,
                &wanted,
                &ends,
                arc,
            )
        {
            wanted.outer_sides = Some(arc);
            self.sides.insert(plan.number, (None, Some(arc), false));
        } else if !ends.is_empty() && !plan.tight {
            let within = |i| containers.contains(&i);
            let (side, ends_first) =
                labels::together(self.out, &within, self.canvas, &wanted, &ends);
            let side = recip_side.or(side);
            self.sides.insert(plan.number, (side, None, ends_first));
            wanted.side = side;
            if ends_first {
                for end in &ends {
                    let end = labels::Wanted { side, ..*end };
                    labels::place(self.out, &within, &mut self.canvas, &end);
                }
            }
        }
        let index = self.out.items.len();
        labels::place(
            self.out,
            &|i| containers.contains(&i),
            &mut self.canvas,
            &wanted,
        );
        if let Some(offset) = &plan.decl.labels.offset
            && self.out.items.len() > index
        {
            let by = (i64::from(offset.value.x), i64::from(offset.value.y));
            self.nudged
                .push(((index, plan.pen.label_margin), by, containers));
        }
    }

    /// Places the labels of the ends of plan `p`'s route that did not have to go first.
    fn end_labels(&mut self, p: usize, edge: Option<usize>) {
        let (Some(plan), Some(Some(points))) = (self.plans.get(p), self.geometry.points.get(p))
        else {
            return;
        };
        let chosen = self.sides.get(&plan.number).copied();
        for wanted in ends_of(self.measured, self.arrangement, plan, (edge, points)) {
            let wanted = match chosen {
                Some((_, _, true)) => continue,
                Some((side, outer_sides, false)) => labels::Wanted {
                    side,
                    outer_sides,
                    ..wanted
                },
                None => wanted,
            };
            let containers = containers(self.measured, self.out, plan.decl);
            labels::place(
                self.out,
                &|i| containers.contains(&i),
                &mut self.canvas,
                &wanted,
            );
        }
    }
}

/// Puts every edge's label beside its route, in the order of the edges.
pub(in crate::route) fn label(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
    plans: &[Plan<'_>],
    geometry: &Geometry,
    routed: &[usize],
    edge_plans: &[usize],
) -> Result<(), Vec<Diagnostic>> {
    let margin = crate::place::Sides::new(measured.kit.spacing.margin, 0);
    let canvas = around_lines(arrangement, margin, plans, geometry);
    let mut labelling = Labelling {
        measured,
        arrangement,
        plans,
        geometry,
        out,
        canvas,
        sides: BTreeMap::new(),
        nudged: Vec::new(),
        found: Vec::new(),
    };
    let edge_of = |p: usize| edge_plans.iter().position(|&ep| ep == p);
    for &p in routed {
        labelling.edge_label(p, edge_of(p));
    }
    // The labels of the ends go in once every edge's own label has its place, but for those of
    // a line whose ends had to go first.
    for &p in routed {
        labelling.end_labels(p, edge_of(p));
    }
    let Labelling {
        out,
        mut canvas,
        nudged,
        found,
        ..
    } = labelling;
    for (label, by, containers) in nudged {
        labels::nudge(out, &|i| containers.contains(&i), &mut canvas, label, by);
    }
    arrangement.canvas = canvas;
    if found.is_empty() { Ok(()) } else { Err(found) }
}
