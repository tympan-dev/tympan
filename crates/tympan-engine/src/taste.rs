//! What is said of a figure that passed or nearly did: the declared type size (G011, an error,
//! since the author stated it) and the warnings of taste ([diagnostics RFC, "Diagnostic
//! codes"]). Few and sure: a warning is given only for what an author can see and act on.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use std::collections::BTreeMap;

use tympan_kernel::{Rect, print_size_holds};
use tympan_layout::ROUTING_LIMIT;
use tympan_model::diag::{Code, Diagnostic, Edit, EditOp, Fix, Severity, Size, Units};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{Align, EdgeDecl, Figure};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::span::{LineIndex, Span};

use crate::changes::crossed;
use crate::findings::number;
use crate::fixes::{apply, assign, edge_end};
use crate::pipeline::{canvas_of, routes};
use crate::route_facts;
use crate::{crossing, crowding, detour, gaps, legible};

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

/// W006: an edge that steps aside, though aligning or nudging one of its boxes would draw it
/// straight and leave everything else no worse. Only a move that was tried is offered.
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
        // How far the last corner is across from the first: what a nudge has to make up.
        let step = points.first().zip(points.last()).and_then(|(a, b)| {
            let axis = usize::from(level);
            Some(b.get(axis)?.0.saturating_sub(a.get(axis)?.0))
        });
        let ends: [(&Name, i32); 2] = [(&edge.to.value, -1), (&edge.from.value, 1)];
        let mut tried = |name: &Name, key: &str, stated: Option<Span>, value: String| {
            let decl = figure.box_named(name)?;
            let edit = assign(
                tries.source,
                &format!("box.{}.{key}", name.as_str()),
                stated,
                decl.label.span.end(),
                value.clone(),
            )?;
            let edits = vec![edit];
            let after = tries.run(&edits)?;
            let what = format!("{key} = {value}");
            straighter(placed, &after, n).then(|| (name.clone(), what, edits, canvas_of(&after)))
        };
        let aligned = ends.into_iter().find_map(|(name, _)| {
            let stated = figure.box_named(name)?.align.as_ref();
            let now = stated.map(|a| a.value).unwrap_or_default();
            // Stretching a box is another look, not the same one without the step.
            let tries = [Align::Center, Align::Start, Align::End];
            tries.into_iter().find_map(|to| {
                if to == if level { now.y } else { now.x } {
                    return None;
                }
                // A box fills its column unless it is placed, and `stretch` says the same.
                let across = if stated.is_some() {
                    word(now.x)
                } else {
                    "stretch"
                };
                let value = if level {
                    format!("[\"{across}\", \"{}\"]", word(to))
                } else {
                    format!("[\"{}\", \"{}\"]", word(to), word(now.y))
                };
                tried(name, "align", stated.map(|a| a.span), value)
            })
        });
        // Where no alignment does it, a nudge by the height of the step may.
        let fix = aligned.or_else(|| {
            ends.into_iter().find_map(|(name, sign)| {
                let by = step?.saturating_mul(sign);
                if figure.box_named(name)?.offset.is_some() {
                    return None;
                }
                let value = if level {
                    format!("[0, {}]", number(by))
                } else {
                    format!("[{}, 0]", number(by))
                };
                tried(name, "offset", None, value)
            })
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
    let off = |(edge, points): &(usize, Vec<[Units; 2]>)| {
        let decl = figure.edges.get(*edge)?;
        let [[x0, y0], [_, y1]] = points.as_slice() else {
            return None;
        };
        let level = y0 == y1;
        let line = i64::from(if level { y0.0 } else { x0.0 });
        let across = |name: &Name| {
            let r = boxes.get(name)?;
            let (low, high) = if level { (r.y0, r.y1) } else { (r.x0, r.x1) };
            let (low, high) = (i64::from(low), i64::from(high));
            Some((low.saturating_add(high) >> 1, high.saturating_sub(low)))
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

/// W017: a straight line that meets one box in the middle and the other off it, though moving
/// one of them brings both middles into line and leaves everything else no worse.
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
        let ends = [(&edge.to.value, -1_i64), (&edge.from.value, 1)];
        let fix = ends.into_iter().find_map(|(name, sign)| {
            let decl = figure.box_named(name)?;
            let stated = decl.offset.as_ref();
            let was = stated.map_or((0, 0), |o| (o.value.x, o.value.y));
            let by = i32::try_from(apart.saturating_mul(sign)).ok()?;
            let (x, y) = if level {
                (was.0, was.1.saturating_add(by))
            } else {
                (was.0.saturating_add(by), was.1)
            };
            let value = format!("[{}, {}]", number(x), number(y));
            let edit = assign(
                tries.source,
                &format!("box.{}.offset", name.as_str()),
                stated.map(|o| o.span),
                decl.label.span.end(),
                value.clone(),
            )?;
            let edits = vec![edit];
            let after = tries.run(&edits)?;
            let still = off_middle(figure, &after);
            let better = still.iter().all(|o| o.edge != n)
                && still.len() < off.len()
                && no_worse(placed, &after);
            better.then(|| (name.clone(), value, edits, canvas_of(&after)))
        });
        let Some((name, value, edits, canvas)) = fix else {
            continue;
        };
        let item = ItemRef::Edge(n);
        let mut diagnostic = Diagnostic::new(
            Code::W017,
            format!(
                "'{}' runs straight between boxes whose middles are {} units apart, so it meets \
                 one off its middle: offset = {value} on box '{}' brings them into line.",
                figure.report_id(&item),
                number(i32::try_from(apart.saturating_abs()).unwrap_or(i32::MAX)),
                name.as_str()
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &figure.edge_path(n), edge.span));
        diagnostic.fixes.push(Fix::tried(
            format!("Set offset = {value} on box '{}'", name.as_str()),
            edits,
            0,
            Some(canvas),
        ));
        found.push(diagnostic);
    }
    found
}

/// Whether no edge of `after` bends more than it did, nothing crosses more and nothing is larger.
pub(crate) fn no_worse(before: &Placed, after: &Placed) -> bool {
    let (was, is) = (bends(before), bends(after));
    let (old, new): (Size, Size) = (canvas_of(before), canvas_of(after));
    is.len() == was.len()
        && is
            .iter()
            .zip(&was)
            .all(|(&(n, now), &(m, had))| n == m && now <= had)
        && new.width.0 <= old.width.0
        && new.height.0 <= old.height.0
        && crossed(after).len() <= crossed(before).len()
}

/// Removes a single element at `item_span` from a comma-separated TOML array literal.
fn remove_array_item(source: &str, path: &str, item_span: Span) -> Option<Edit> {
    let before = source.get(..item_span.start())?;
    let after = source.get(item_span.end()..)?;
    let (from, to) = if let Some(prefix) = before.trim_end().strip_suffix(',') {
        (prefix.len(), item_span.end())
    } else {
        let comma = after.find(',')?;
        let rest = after.get(comma.saturating_add(1)..)?;
        let ws = rest.len().saturating_sub(rest.trim_start().len());
        (
            item_span.start(),
            item_span
                .end()
                .saturating_add(comma)
                .saturating_add(1)
                .saturating_add(ws),
        )
    };
    let span = Span::new(from, to);
    let line = LineIndex::new(source).position(item_span.start()).line;
    Some(Edit {
        path: path.to_owned(),
        op: EditOp::Remove,
        old: source
            .get(item_span.start()..item_span.end())
            .map(str::to_owned),
        value: None,
        line,
        span,
        text: String::new(),
        file: None,
    })
}

/// Removes an `[[edge]]` table, inline edge entry, or duplicate list-edge entry.
fn remove_edge_edit(source: &str, edge: &EdgeDecl, path: &str) -> Option<Edit> {
    if edge.by_row {
        return None;
    }
    if edge.list_entry().is_some() {
        let item_span = if edge.to.path.ends_with(']') {
            edge.to.span
        } else {
            edge.from.span
        };
        return remove_array_item(source, path, item_span);
    }
    if source
        .get(edge.span.start()..edge.span.end())?
        .starts_with('{')
    {
        return remove_array_item(source, path, edge.span);
    }
    let mut start = source
        .get(..edge.span.start())?
        .rfind('\n')
        .map_or(0, |at| at.saturating_add(1));
    let tail_from = edge_end(source, edge).max(edge.span.end());
    let rest = source.get(tail_from..)?;
    let end = match rest.find("\n[") {
        Some(at) => tail_from.saturating_add(at).saturating_add(1),
        None => {
            if start >= 2 && source.get(..start).is_some_and(|s| s.ends_with("\n\n")) {
                start = start.saturating_sub(1);
            }
            source.len()
        }
    };
    let span = Span::new(start, end);
    let line = LineIndex::new(source).position(edge.span.start()).line;
    Some(Edit {
        path: path.to_owned(),
        op: EditOp::Remove,
        old: source.get(span.start()..span.end()).map(str::to_owned),
        value: None,
        line,
        span,
        text: String::new(),
        file: None,
    })
}

/// W022: an edge that says again what an earlier edge already says — identical ends (including
/// row references), heads, style and label — with removing the second edge offered as a tried fix.
fn duplicate_edges(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    if figure.edges.len() < 2 {
        return Vec::new();
    }
    let route_map: BTreeMap<usize, Vec<[Units; 2]>> = routes(placed).into_iter().collect();
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Key<'a> {
        from: &'a Name,
        from_row: Option<&'a str>,
        to: &'a Name,
        to_row: Option<&'a str>,
        heads: [String; 2],
        style: &'a str,
        label: Option<&'a str>,
        from_label: Option<&'a str>,
        to_label: Option<&'a str>,
    }
    fn non_empty(v: &Option<tympan_model::span::Located<String>>) -> Option<&str> {
        v.as_ref()
            .map(|s| s.value.as_str())
            .filter(|s| !s.is_empty())
    }
    let mut seen: BTreeMap<Key<'_>, usize> = BTreeMap::new();
    let mut found = Vec::new();
    for (n, edge) in figure.edges.iter().enumerate() {
        let heads = route_map.get(&n).map_or_else(
            || ["none".to_owned(), "none".to_owned()],
            |pts| route_facts::heads_of(placed, n, pts),
        );
        let key = Key {
            from: &edge.from.value,
            from_row: edge.row(false),
            to: &edge.to.value,
            to_row: edge.row(true),
            heads,
            style: edge.style.as_ref().map_or("default", |s| s.value.as_str()),
            label: non_empty(&edge.label),
            from_label: non_empty(&edge.from_label),
            to_label: non_empty(&edge.to_label),
        };
        let Some(&first) = seen.get(&key) else {
            seen.insert(key, n);
            continue;
        };
        let first_id = figure.report_id(&ItemRef::Edge(first));
        let second_item = ItemRef::Edge(n);
        let second_id = figure.report_id(&second_item);
        let path = figure.edge_path(n);
        let span = if edge.list_entry().is_some() {
            if edge.to.path.ends_with(']') {
                edge.to.span
            } else {
                edge.from.span
            }
        } else {
            edge.span
        };
        let mut diagnostic = Diagnostic::new(
            Code::W022,
            format!(
                "'{second_id}' says again what '{first_id}' says: the same ends, heads, style \
                 and label."
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&second_item), &path, span));
        if let Some(edit) = remove_edge_edit(tries.source, edge, &path) {
            let edits = vec![edit];
            if let Some(after) = tries.run(&edits) {
                diagnostic.fixes.push(Fix::tried(
                    format!("Remove duplicate edge '{second_id}'"),
                    edits,
                    0,
                    Some(canvas_of(&after)),
                ));
            }
        }
        found.push(diagnostic);
    }
    found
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
        found.extend(duplicate_edges(figure, placed, &mut tries));
        found.extend(needless_bends(figure, placed, &mut tries));
        found.extend(detour::findings(figure, placed, &mut tries));
        if let Some(found) = found.get_mut(..crossed) {
            crossing::offer(figure, placed, &mut tries, found);
        }
        found.extend(gaps::findings(figure, placed, &mut tries));
        // Last, so that it takes no trial from a warning that was given before it.
        found.extend(off_centre(figure, placed, &mut tries));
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
