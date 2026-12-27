//! What is said of a figure that passed or nearly did: the declared type size (G011, an error,
//! since the author stated it) and the warnings of taste ([diagnostics RFC, "Diagnostic
//! codes"]). Few and sure: a warning is given only for what an author can see and act on.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use std::collections::BTreeMap;

use tympan_kernel::{Rect, print_size_holds};
use tympan_layout::ROUTING_LIMIT;
use tympan_model::diag::{Code, Diagnostic, Edit, Fix, Severity, Size, Units};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{Align, Figure};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::Kit;
use tympan_model::outline::{BoxShape, Edge, Span as OutlineSpan};
use tympan_model::placed::Placed;
use tympan_model::span::Span;

use crate::changes::crossed;
use crate::findings::number;
use crate::fixes::{apply, assign, unassign};
use crate::pipeline::{canvas_of, routes};
use crate::{crossing, crowding, detour, gaps, legible, reading};

/// A README column, in pixels before device scaling.
pub(crate) const PAGE: u32 = 830;

/// The most candidates laid out in looking for bends that need not be there. A figure whose
/// routes are costly gets fewer, so that the search never costs more than one routing limit.
const TRIALS: u64 = 24;

/// The most W001 diagnostics of one run.
pub(crate) const SHOWN: usize = 10;

/// A clean placement and whether it also passes on the requested pixel grid.
type Candidate<'a> = dyn Fn(&[u8]) -> Option<(Placed, bool)> + 'a;

/// Candidate sources, laid out until a budget is spent.
pub(crate) struct Tries<'a> {
    pub(crate) source: &'a str,
    pipeline: &'a Candidate<'a>,
    refused: Vec<Vec<Edit>>,
    left: u64,
}

impl Tries<'_> {
    pub(crate) fn run(&mut self, edits: &[Edit]) -> Option<Placed> {
        self.left = self.left.checked_sub(1)?;
        let (placed, passed) = (self.pipeline)(apply(self.source, edits)?.as_bytes())?;
        // A warning such as W006 depends on a better arrangement existing. A pixel grid
        // can rule out its fix, but must not turn the warning's exception into A001.
        if !passed {
            self.refused.push(edits.to_vec());
        }
        Some(placed)
    }
}

/// The smallest text in sub-units. Count a line at the size it is set in, not its scripts.
fn smallest(placed: &Placed) -> Option<i32> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| {
            let OpKind::Glyphs { line, .. } = &op.kind else {
                return None;
            };
            Some(line.em)
        })
        .min()
}

/// One decimal place of `numerator / denominator`, rounded down.
fn tenths(numerator: i128, denominator: i128) -> String {
    let t = numerator
        .saturating_mul(10)
        .checked_div(denominator)
        .unwrap_or_default();
    format!(
        "{}.{}",
        t.saturating_div(10),
        t.checked_rem(10).unwrap_or_default()
    )
}

/// G011: `[figure.target]` says how wide the figure is placed and how small its type may be
/// there. The kernel decides it ([`print_size_holds`], exact); the numbers of the message are
/// worked out here.
pub(crate) fn target(figure: &Figure, placed: &Placed) -> Option<Diagnostic> {
    let target = figure.target.as_ref()?.print.as_ref()?;
    let em = smallest(placed)?;
    let (mm, min_pt) = (&target.width_mm, &target.min_pt);
    if print_size_holds(em, mm.value, min_pt.value, placed.drawing().width) {
        return None;
    }
    let canvas = i128::from(placed.drawing().width);
    // Both of the target's lengths are fixed-point numbers of 1024 to one, as the lengths of
    // the drawing are. None of these products comes near the ends of i128.
    let have = i128::from(em)
        .saturating_mul(i128::from(mm.value))
        .saturating_mul(720);
    let per_point = i128::from(min_pt.value).saturating_mul(254);
    let widest = have.checked_div(per_point).unwrap_or_default();
    let mut diagnostic = Diagnostic::new(
        Code::G011,
        format!(
            "Placed {} mm wide, the smallest type is {} pt; the figure asks for {}. The canvas \
             is {} units wide and may be at most {}.",
            tenths(i128::from(mm.value), 1024),
            tenths(have, canvas.saturating_mul(254 * 1024)),
            tenths(i128::from(min_pt.value), 1024),
            tenths(canvas, 1024),
            tenths(widest, 1024),
        )
        .replace(".0 ", " ")
        .replace(".0.", "."),
    );
    if !figure.charts().is_empty() {
        diagnostic.message.push_str(legible::CHART_SIZE);
    }
    diagnostic
        .subjects
        .push(figure.subject(None, &min_pt.path, min_pt.span));
    let measurements = &mut diagnostic.measurements;
    measurements.set("canvas_width", Units(placed.drawing().width));
    measurements.set(
        "widest_canvas",
        Units(i32::try_from(widest).unwrap_or(i32::MAX)),
    );
    Some(diagnostic)
}

/// The screen page of `[figure.target]`: G011 where the figure states its own `min_px`, else
/// W014 against the kit's floor. A figure narrower than the page is shown at its own size.
pub(crate) fn screen(figure: &Figure, kit: &Kit, placed: &Placed) -> Option<Diagnostic> {
    let screen = figure.target.as_ref().and_then(|t| t.screen.as_ref());
    let width = screen.map_or(i32::try_from(PAGE).ok()?.checked_mul(1024)?, |s| {
        s.width_px.value
    });
    let (floor, code, path, span) = match screen {
        Some(s) => match &s.min_px {
            Some(min) => (min.value, Code::G011, min.path.as_str(), min.span),
            None => (
                kit.min_px,
                Code::W014,
                s.width_px.path.as_str(),
                s.width_px.span,
            ),
        },
        None => (kit.min_px, Code::W014, "figure", Span::default()),
    };
    let width = width.min(placed.drawing().width);
    let mut diagnostic = legible::small(figure, placed, width, floor)?.said(code, false);
    diagnostic.subjects.push(figure.subject(None, path, span));
    Some(diagnostic)
}

/// The most corners an arrow of a timeline turns without a W021.
const MOST_CORNERS: usize = 4;

/// W001: each pair of edges that cross.
fn crossings(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    crossed(placed)
        .into_iter()
        .map(|(a, b)| {
            let name = |n| figure.report_id(&ItemRef::Edge(n));
            let parting = if figure.timeline().is_some() {
                "Another order of the lanes or the items"
            } else {
                "Another order in `areas`, or a lane,"
            };
            let mut diagnostic = Diagnostic::new(
                Code::W001,
                format!(
                    "'{}' and '{}' cross. {parting} may part them.",
                    name(a),
                    name(b)
                ),
            );
            if let Some(timeline) = figure.timeline() {
                let arrows = timeline.arrows();
                for n in [a, b] {
                    let later = arrows.get(n).and_then(|&(_, l)| timeline.items.get(l));
                    if let Some(later) = later {
                        let item = ItemRef::Edge(n);
                        let label = &later.label;
                        diagnostic.subjects.push(figure.subject(
                            Some(&item),
                            &label.path,
                            label.span,
                        ));
                    }
                }
            }
            for n in [a, b] {
                if let Some(edge) = figure.edges.get(n) {
                    let item = ItemRef::Edge(n);
                    let path = figure.edge_path(n);
                    diagnostic
                        .subjects
                        .push(figure.subject(Some(&item), &path, edge.span));
                }
            }
            diagnostic
        })
        .collect()
}

/// W021: an arrow of a timeline that turns too often to be followed at a glance.
fn long_arrows(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    let Some(timeline) = figure.timeline() else {
        return Vec::new();
    };
    let arrows = timeline.arrows();
    bends(placed)
        .into_iter()
        .filter(|&(_, turns)| turns > MOST_CORNERS)
        .filter_map(|(n, turns)| {
            let &(earlier, later) = arrows.get(n)?;
            let (earlier, later) = (timeline.items.get(earlier)?, timeline.items.get(later)?);
            let mut diagnostic = Diagnostic::new(
                Code::W021,
                format!(
                    "The arrow from '{}' to '{}' turns {turns} corners, more than the eye \
                     follows at a glance. Put the lanes or the items in another order, give the \
                     axis more room, or shorten a label in its way.",
                    earlier.id, later.id
                ),
            );
            diagnostic.subjects.push(figure.subject(
                Some(&ItemRef::Edge(n)),
                &later.label.path,
                later.label.span,
            ));
            Some(diagnostic)
        })
        .collect()
}

/// The bends of each edge.
fn bends(placed: &Placed) -> Vec<(usize, usize)> {
    routes(placed)
        .into_iter()
        .map(|(edge, points)| (edge, points.len().saturating_sub(2)))
        .collect()
}

/// Whether an edge steps aside and goes on: two bends, leaving and arriving the same way.
fn steps_aside(points: &[[Units; 2]]) -> bool {
    let way = |from: &[Units; 2], to: &[Units; 2]| {
        let [x0, y0] = from.map(|u| u.0);
        let [x1, y1] = to.map(|u| u.0);
        (
            x1.saturating_sub(x0).signum(),
            y1.saturating_sub(y0).signum(),
        )
    };
    let [a, b, c, d] = points else {
        return false;
    };
    way(a, b) == way(c, d)
}

fn word(align: Align) -> &'static str {
    match align {
        Align::Center => "center",
        Align::Start => "start",
        Align::End => "end",
        Align::Stretch => "stretch",
    }
}

/// Whether `after` has the edge straight, no edge bent more than it was, and nothing larger.
fn straighter(before: &Placed, after: &Placed, edge: usize) -> bool {
    let (was, is) = (bends(before), bends(after));
    let kept = is.len() == was.len()
        && is
            .iter()
            .zip(&was)
            .all(|(&(n, now), &(m, had))| n == m && now <= had && (n != edge || now == 0));
    let (old, new): (Size, Size) = (canvas_of(before), canvas_of(after));
    kept && new.width.0 <= old.width.0
        && new.height.0 <= old.height.0
        && crossed(after).len() <= crossed(before).len()
}

/// Builds the TOML value and edits to set `align_with` on `decl` for `axis` (`"x"` or `"y"`),
/// removing any conflicting `offset` or conflicting `align` on that axis.
fn align_with_edits(
    source: &str,
    decl: &tympan_model::figure::BoxDecl,
    x_target: Option<&Name>,
    y_target: Option<&Name>,
) -> Option<(String, Vec<Edit>)> {
    let existing = decl.align_with.as_ref();
    let final_x = x_target.or_else(|| existing.and_then(|a| a.x.as_ref()).map(|l| &l.value));
    let final_y = y_target.or_else(|| existing.and_then(|a| a.y.as_ref()).map(|l| &l.value));
    let mut parts = Vec::new();
    if let Some(x) = final_x {
        parts.push(format!("x = \"{}\"", x.as_str()));
    }
    if let Some(y) = final_y {
        parts.push(format!("y = \"{}\"", y.as_str()));
    }
    if parts.is_empty() {
        return None;
    }
    let value = format!("{{ {} }}", parts.join(", "));
    let name = decl.name.value.as_str();
    let mut edits = Vec::new();
    if let Some(off) = &decl.offset {
        edits.push(unassign(source, &off.path, off.span)?);
    }
    if let Some(al) = &decl.align {
        let written = source.get(al.span.start()..al.span.end()).unwrap_or("");
        let scalar = !written.trim_start().starts_with('[');
        let both_center = al.value.x == Align::Center && al.value.y == Align::Center;
        let x_conflicts =
            final_x.is_some() && (scalar || both_center || al.value.x != Align::Center);
        let y_conflicts =
            final_y.is_some() && (scalar || both_center || al.value.y != Align::Center);
        if x_conflicts || y_conflicts {
            let keep_x = if x_conflicts {
                Align::Center
            } else {
                al.value.x
            };
            let keep_y = if y_conflicts {
                Align::Center
            } else {
                al.value.y
            };
            if keep_x == Align::Center && keep_y == Align::Center {
                edits.push(unassign(source, &al.path, al.span)?);
            } else {
                let replacement = format!("[\"{}\", \"{}\"]", word(keep_x), word(keep_y));
                edits.push(assign(
                    source,
                    &al.path,
                    Some(al.span),
                    decl.label.span.end(),
                    replacement,
                )?);
            }
        }
    }
    let after = decl.label.span.end();
    edits.push(assign(
        source,
        &format!("box.{name}.align_with"),
        existing.map(|a| a.span),
        after,
        value.clone(),
    )?);
    Some((format!("align_with = {value}"), edits))
}

/// W006: an edge that steps aside, though aligning one of its boxes with `align_with` would draw
/// it straight and leave everything else no worse. Only a move that was tried is offered, and
/// never a pixel `offset`.
fn needless_bends(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let all = routes(placed);
    let ends_of = |n: usize, points: &[[Units; 2]]| {
        let edge = figure.edges.get(n)?;
        let side = |from: &[Units; 2], to: &[Units; 2]| {
            let [x0, y0] = from.map(|u| u.0);
            let [x1, y1] = to.map(|u| u.0);
            (
                x1.saturating_sub(x0).signum(),
                y1.saturating_sub(y0).signum(),
            )
        };
        let (first, second) = (points.first()?, points.get(1)?);
        let (last, before) = (points.last()?, points.iter().rev().nth(1)?);
        Some([
            (&edge.from.value, side(first, second)),
            (&edge.to.value, side(last, before)),
        ])
    };
    let sides: Vec<_> = all.iter().filter_map(|(n, p)| ends_of(*n, p)).collect();
    // A side that several edges share spreads them: a step there is how they are told apart.
    let shared = |of: (&Name, (i32, i32))| sides.iter().flatten().filter(|&&s| s == of).count() > 1;
    for (n, points) in &all {
        let n = *n;
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        // What the author placed by hand is as meant.
        let by_hand = edge.lane.is_some()
            || edge.via.is_some()
            || edge.from_port.is_some()
            || edge.to_port.is_some();
        let crowded = ends_of(n, points).is_none_or(|ends| ends.into_iter().any(shared));
        if by_hand || crowded || !steps_aside(points) {
            continue;
        }
        // The edge leaves sideways or downwards; the boxes move across it.
        let level = points
            .first()
            .zip(points.get(1))
            .is_some_and(|(a, b)| a.get(1) == b.get(1));
        let ends: [(&Name, &Name); 2] = [
            (&edge.to.value, &edge.from.value),
            (&edge.from.value, &edge.to.value),
        ];
        let fix = ends.into_iter().find_map(|(name, other)| {
            let decl = figure.box_named(name)?;
            let (x_target, y_target) = if level {
                (None, Some(other))
            } else {
                (Some(other), None)
            };
            let (what, edits) = align_with_edits(tries.source, decl, x_target, y_target)?;
            let after = tries.run(&edits)?;
            straighter(placed, &after, n).then(|| (name.clone(), what, edits, canvas_of(&after)))
        });
        let Some((name, what, edits, canvas)) = fix else {
            continue;
        };
        let item = ItemRef::Edge(n);
        let mut diagnostic = Diagnostic::new(
            Code::W006,
            format!(
                "'{}' bends twice where it could run straight: {what} on box '{}' removes \
                 the step.",
                figure.report_id(&item),
                name.as_str()
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &figure.edge_path(n), edge.span));
        diagnostic.fixes.push(Fix::tried(
            format!("Set {what} on box '{}'", name.as_str()),
            edits,
            0,
            Some(canvas),
        ));
        found.push(diagnostic);
    }
    found
}

/// The least two centres are apart for a line between them to be seen to miss one.
const SEEN: i64 = 2 * 1024;

/// A straight edge between boxes whose centres are a little apart: how far the centre of `to`
/// is from that of `from`, across the line, and whether the line is level.
struct Off {
    edge: usize,
    apart: i64,
    level: bool,
}

/// Where the line of each straight edge misses the middle of one of its boxes by enough to be
/// seen and by less than a quarter of the narrower box: further off is another arrangement.
fn off_middle(figure: &Figure, placed: &Placed) -> Vec<Off> {
    let boxes: BTreeMap<&Name, Rect> = (placed.scene().items.iter().zip(placed.items().iter()))
        .filter_map(|(item, what)| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            Some((name, item.rect))
        })
        .collect();
    let shapes: BTreeMap<&Name, BoxShape> = placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
            (OpKind::Outline { shape, .. }, Some(ItemRef::Box(name))) => Some((name, *shape)),
            _ => None,
        })
        .collect();
    let off = |(edge, points): &(usize, Vec<[Units; 2]>)| {
        let decl = figure.edges.get(*edge)?;
        let [[x0, y0], [_, y1]] = points.as_slice() else {
            return None;
        };
        let level = y0 == y1;
        let line = i64::from(if level { y0.0 } else { x0.0 });
        let across = |name: &Name| {
            let r = *boxes.get(name)?;
            let shape = shapes.get(name).copied().unwrap_or(BoxShape::Rectangle);
            let side = if level { Edge::Right } else { Edge::Top };
            let (low, high) = if level { (r.y0, r.y1) } else { (r.x0, r.x1) };
            let extent = i64::from(high).saturating_sub(i64::from(low));
            let middle = match shape.span(r, side) {
                OutlineSpan::All(a, b) => i64::from(a).saturating_add(i64::from(b)) >> 1,
                OutlineSpan::Point(at) => i64::from(at),
                OutlineSpan::Nothing => i64::from(low).saturating_add(i64::from(high)) >> 1,
            };
            Some((middle, extent))
        };
        let (from, one) = across(&decl.from.value)?;
        let (to, other) = across(&decl.to.value)?;
        let apart = to.saturating_sub(from);
        let missed = |middle: i64| middle.saturating_sub(line).saturating_abs() >= SEEN;
        // A row is met at its middle, wherever in its box it is.
        let at_row = decl.from_row.is_some() || decl.to_row.is_some();
        (decl.from.value != decl.to.value
            && !at_row
            && (missed(from) || missed(to))
            && apart.saturating_abs() >= SEEN
            && apart.saturating_abs() <= one.min(other) >> 2)
            .then_some(Off {
                edge: *edge,
                apart,
                level,
            })
    };
    routes(placed).iter().filter_map(off).collect()
}

/// W017: a straight line that meets one box in the middle and the other off it, though
/// `align_with` brings both middles into line and leaves everything else no worse. Never emits a
/// pixel `offset`.
fn off_centre(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let off = off_middle(figure, placed);
    for &Off {
        edge: n,
        apart,
        level,
    } in &off
    {
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        // What the author placed by hand is as meant.
        if edge.lane.is_some()
            || edge.via.is_some()
            || edge.from_port.is_some()
            || edge.to_port.is_some()
        {
            continue;
        }
        let ends = [
            (&edge.to.value, &edge.from.value),
            (&edge.from.value, &edge.to.value),
        ];
        let fix = ends.into_iter().find_map(|(name, other)| {
            let decl = figure.box_named(name)?;
            let (x_target, y_target) = if level {
                (None, Some(other))
            } else {
                (Some(other), None)
            };
            let (what, edits) = align_with_edits(tries.source, decl, x_target, y_target)?;
            let after = tries.run(&edits)?;
            let still = off_middle(figure, &after);
            let better = still.iter().all(|o| o.edge != n)
                && still.len() < off.len()
                && no_worse(placed, &after);
            better.then(|| (name.clone(), what, edits, canvas_of(&after)))
        });
        let Some((name, what, edits, canvas)) = fix else {
            continue;
        };
        let item = ItemRef::Edge(n);
        let mut diagnostic = Diagnostic::new(
            Code::W017,
            format!(
                "'{}' runs straight between boxes whose middles are {} units apart, so it meets \
                 one off its middle: {what} on box '{}' brings them into line.",
                figure.report_id(&item),
                number(i32::try_from(apart.saturating_abs()).unwrap_or(i32::MAX)),
                name.as_str()
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &figure.edge_path(n), edge.span));
        diagnostic.fixes.push(Fix::tried(
            format!("Set {what} on box '{}'", name.as_str()),
            edits,
            0,
            Some(canvas),
        ));
        found.push(diagnostic);
    }
    found
}

/// Box centres `(cx, cy)` in sub-units from a placed scene.
fn box_centres(placed: &Placed) -> BTreeMap<&Name, (i64, i64)> {
    placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .filter_map(|(item, what)| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            let cx = i64::from(item.rect.x0).saturating_add(i64::from(item.rect.x1)) >> 1;
            let cy = i64::from(item.rect.y0).saturating_add(i64::from(item.rect.y1)) >> 1;
            Some((name, (cx, cy)))
        })
        .collect()
}

/// W027: a hand `offset` that is redundant (removing it keeps the layout straight) or
/// replaceable by a symmetric `align_with` relation, with the rewrite as a tried fix.
fn replaceable_offsets(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let before_centres = box_centres(placed);
    let before_off = off_middle(figure, placed);
    let before_routes = routes(placed);
    let is_off = |edge: usize| before_off.iter().any(|o| o.edge == edge);

    for decl in &figure.boxes {
        let Some(off) = &decl.offset else {
            continue;
        };
        if decl.align_with.is_some() {
            continue;
        }
        let name = &decl.name.value;
        let (ox, oy) = (off.value.x, off.value.y);
        let Some(&(bcx, bcy)) = before_centres.get(name) else {
            continue;
        };

        // 1. Check whether removing `offset` outright keeps the arrangement at least as good.
        if let Some(remove) = unassign(tries.source, &off.path, off.span) {
            let edits = vec![remove];
            if let Some(after) = tries.run(&edits) {
                let after_off = off_middle(figure, &after);
                let after_centres = box_centres(&after);
                let same_place = after_centres.get(name).is_some_and(|&(acx, acy)| {
                    acx.saturating_sub(bcx).saturating_abs() <= SEEN
                        && acy.saturating_sub(bcy).saturating_abs() <= SEEN
                });
                let kept_straight = kept_straight_incident(
                    figure,
                    name,
                    (ox != 0, oy != 0),
                    &before_centres,
                    &before_routes,
                    &routes(&after),
                    &is_off,
                    &after_off,
                );
                let redundant = (ox == 0 && oy == 0) || same_place || kept_straight;
                if redundant
                    && routes_no_worse(placed, &after)
                    && after_off.len() <= before_off.len()
                {
                    let item = ItemRef::Box(name.clone());
                    let mut diagnostic = Diagnostic::new(
                        Code::W027,
                        format!(
                            "The offset on box '{}' is redundant: removing it leaves the \
                             arrangement as straight.",
                            name.as_str()
                        ),
                    );
                    diagnostic
                        .subjects
                        .push(figure.subject(Some(&item), &off.path, off.span));
                    diagnostic.fixes.push(Fix::tried(
                        format!("Remove offset on box '{}'", name.as_str()),
                        edits,
                        0,
                        Some(canvas_of(&after)),
                    ));
                    found.push(diagnostic);
                    continue;
                }
            }
        }

        // 2. Otherwise check whether `offset` aligns this box's centre with another box and can
        //    be replaced by a symmetric `align_with`.
        let aligned_partner = |want_x: bool| -> Option<&Name> {
            let target = if want_x { bcx } else { bcy };
            let matches = |other: &Name| {
                let other_nudged = figure
                    .box_named(other)
                    .and_then(|b| b.offset.as_ref())
                    .is_some_and(|o| {
                        if want_x {
                            o.value.x != 0
                        } else {
                            o.value.y != 0
                        }
                    });
                other != name
                    && !other_nudged
                    && before_centres.get(other).is_some_and(|&(ocx, ocy)| {
                        let coord = if want_x { ocx } else { ocy };
                        coord.saturating_sub(target).saturating_abs() <= SEEN
                    })
            };
            // Prefer a box directly joined by an edge.
            figure
                .edges
                .iter()
                .filter_map(|e| {
                    if &e.from.value == name {
                        Some(&e.to.value)
                    } else if &e.to.value == name {
                        Some(&e.from.value)
                    } else {
                        None
                    }
                })
                .find(|other| matches(other))
                .or_else(|| {
                    figure
                        .boxes
                        .iter()
                        .map(|b| &b.name.value)
                        .find(|other| matches(other))
                })
        };
        let x_target = (ox != 0).then(|| aligned_partner(true)).flatten();
        let y_target = (oy != 0).then(|| aligned_partner(false)).flatten();
        if (ox != 0 && x_target.is_none()) || (oy != 0 && y_target.is_none()) {
            continue;
        }
        if x_target.is_none() && y_target.is_none() {
            continue;
        }
        let Some((what, edits)) = align_with_edits(tries.source, decl, x_target, y_target) else {
            continue;
        };
        let Some(after) = tries.run(&edits) else {
            continue;
        };
        let after_off = off_middle(figure, &after);
        if routes_no_worse(placed, &after) && after_off.len() <= before_off.len() {
            let item = ItemRef::Box(name.clone());
            let mut diagnostic = Diagnostic::new(
                Code::W027,
                format!(
                    "The offset on box '{}' can be replaced by {what}, which stays aligned as \
                     labels change.",
                    name.as_str()
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(Some(&item), &off.path, off.span));
            diagnostic.fixes.push(Fix::tried(
                format!("Replace offset with {what} on box '{}'", name.as_str()),
                edits,
                0,
                Some(canvas_of(&after)),
            ));
            found.push(diagnostic);
        }
    }
    found
}

/// Whether `name` had a straight, centred incident edge along the nudged axis before that is
/// still straight and centred after removing `offset`.
#[expect(
    clippy::too_many_arguments,
    reason = "compares incident straightness and centring before and after removing offset"
)]
fn kept_straight_incident(
    figure: &Figure,
    name: &Name,
    (moved_x, moved_y): (bool, bool),
    before_centres: &BTreeMap<&Name, (i64, i64)>,
    before: &[(usize, Vec<[Units; 2]>)],
    after: &[(usize, Vec<[Units; 2]>)],
    before_is_off: &dyn Fn(usize) -> bool,
    after_off: &[Off],
) -> bool {
    before.iter().any(|(edge_idx, pts)| {
        let Some(edge) = figure.edges.get(*edge_idx) else {
            return false;
        };
        if &edge.from.value != name && &edge.to.value != name {
            return false;
        }
        let [[_, y0], [_, y1]] = pts.as_slice() else {
            return false;
        };
        let level = y0 == y1;
        let matches_axis = (level && moved_y) || (!level && moved_x);
        if !matches_axis || before_is_off(*edge_idx) {
            return false;
        }
        let centred_before = before_centres
            .get(&edge.from.value)
            .zip(before_centres.get(&edge.to.value))
            .is_some_and(|(&(fx, fy), &(tx, ty))| {
                let diff = if level {
                    fy.saturating_sub(ty).saturating_abs()
                } else {
                    fx.saturating_sub(tx).saturating_abs()
                };
                diff <= SEEN
            });
        if !centred_before {
            return false;
        }
        let still_straight = after
            .iter()
            .find(|(idx, _)| idx == edge_idx)
            .is_some_and(|(_, p)| p.len() == 2);
        still_straight && after_off.iter().all(|o| o.edge != *edge_idx)
    })
}

/// Whether no edge of `after` bends more than it did and nothing crosses more.
fn routes_no_worse(before: &Placed, after: &Placed) -> bool {
    let (was, is) = (bends(before), bends(after));
    is.len() == was.len()
        && is
            .iter()
            .zip(&was)
            .all(|(&(n, now), &(m, had))| n == m && now <= had)
        && crossed(after).len() <= crossed(before).len()
}

/// Whether no edge of `after` bends more than it did, nothing crosses more and nothing is larger.
pub(crate) fn no_worse(before: &Placed, after: &Placed) -> bool {
    let (old, new): (Size, Size) = (canvas_of(before), canvas_of(after));
    routes_no_worse(before, after) && new.width.0 <= old.width.0 && new.height.0 <= old.height.0
}

/// The arrangement warnings of a figure that has no error.
pub(crate) fn warnings(
    figure: &Figure,
    source: &[u8],
    placed: &Placed,
    pipeline: &Candidate<'_>,
    work: u64,
) -> Vec<Diagnostic> {
    // Every crossing until the fixes are matched to their pairs; the cap comes after, and keeps
    // those an exception names wherever they stand.
    let mut found = crossings(figure, placed);
    let crossed = found.len();
    found.extend(long_arrows(figure, placed));
    if let Ok(source) = std::str::from_utf8(source) {
        let affordable = ROUTING_LIMIT.checked_div(work).unwrap_or(TRIALS);
        let mut tries = Tries {
            source,
            pipeline,
            refused: Vec::new(),
            left: TRIALS.min(affordable),
        };
        found.extend(reading::findings(figure, placed, &mut tries));
        found.extend(needless_bends(figure, placed, &mut tries));
        found.extend(detour::findings(figure, placed, &mut tries));
        if let Some(found) = found.get_mut(..crossed) {
            crossing::offer(figure, placed, &mut tries, found);
        }
        found.extend(gaps::findings(figure, placed, &mut tries));
        // Last, so that it takes no trial from a warning that was given before it.
        found.extend(off_centre(figure, placed, &mut tries));
        found.extend(replaceable_offsets(figure, placed, &mut tries));
        found.extend(crowding::findings(figure, placed, &mut tries));
        for warning in &mut found {
            warning
                .fixes
                .retain(|fix| !tries.refused.iter().any(|edits| edits == fix.edits()));
        }
    }
    debug_assert!(found.iter().all(|d| d.severity() == Severity::Warning));
    let rest = found.split_off(crossed);
    figure.keep_most(&mut found, SHOWN);
    found.extend(rest);
    found
}
