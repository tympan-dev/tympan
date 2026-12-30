//! What is said of a figure that passed or nearly did: the declared type size (G011, an error,
//! since the author stated it) and the warnings of taste ([diagnostics RFC, "Diagnostic
//! codes"]). Few and sure: a warning is given only for what an author can see and act on.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

mod offsets;
mod straight;

use offsets::{replaceable_offsets, routes_no_worse};
pub(crate) use straight::align_with_cure;
use straight::{Off, SEEN, align_with_edits, off_centre, off_middle};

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
use crate::{crossing, crowding, gaps, legible, reading};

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
    let target = figure.settings.target.as_ref()?.print.as_ref()?;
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
    if !figure.charts().all().is_empty() {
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
    let screen = figure
        .settings
        .target
        .as_ref()
        .and_then(|t| t.screen.as_ref());
    let width = screen.map_or(i32::try_from(PAGE).ok()?.checked_mul(1024)?, |s| {
        s.width_px.value
    });
    let (floor, code, path, span) = match screen {
        Some(s) => match &s.min_px {
            Some(min) => (min.value, Code::G011, min.path.as_str(), min.span),
            None => (
                kit.typography.min_px,
                Code::W014,
                s.width_px.path.as_str(),
                s.width_px.span,
            ),
        },
        None => (kit.typography.min_px, Code::W014, "figure", Span::default()),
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

/// Whether no edge of `after` bends more than it did, nothing crosses more and nothing is larger.
pub(crate) fn no_worse(before: &Placed, after: &Placed) -> bool {
    let (old, new): (Size, Size) = (canvas_of(before), canvas_of(after));
    routes_no_worse(before, after) && new.width.0 <= old.width.0 && new.height.0 <= old.height.0
}

/// The arrangement warnings of a figure that has no error.
pub(crate) fn warnings(
    figure: &Figure,
    kit: &Kit,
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
        found.extend(reading::findings(figure, kit, placed, &mut tries));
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
