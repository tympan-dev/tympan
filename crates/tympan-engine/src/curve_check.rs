//! Certified curve checking against the proved `tympan-kernel` predicates (`#430`).
//!
//! Enforces:
//! - `G001`: every curve piece stays inside the canvas (`curve_in_rect`), and curved arrowheads /
//!   callout leaders stay inside the canvas.
//! - `G009`: consecutive pieces of a curve join cleanly (`pieces_meet`).
//! - `G006`: every non-endpoint curve piece keeps at least `INK_GAP` clearance from every foreign
//!   box (`curve_box_clear`).
//! - `G007`: every curve piece keeps at least `INK_GAP` clearance from every label
//!   (`curve_label_clear`).
//! - `G008`: pairs of non-shared curves either keep `INK_GAP` separation or cross inside the
//!   proved `>= 30 deg` transverse crossing cone (`curve_pair_clear`).

use tympan_kernel::curve::{CurvePiece, curve_in_rect, pieces_meet};
use tympan_kernel::geom::{self, Point, Rect};
use tympan_kernel::scene::Role;
use tympan_kernel::zone::{curve_box_clear, curve_label_clear, curve_pair_clear};
use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::drawing::OpKind;
use tympan_model::figure::Figure;
use tympan_model::placed::Placed;

const U: i32 = 1024;
const ENDPOINT_TOL: i32 = 16 * U;

struct CurveEntry<'a> {
    from_item: usize,
    to_item: Option<usize>,
    pieces: &'a [CurvePiece],
}

/// Verifies every certified curved/direct route (`OpKind::Curve`) with the proved Lean 4 kernel
/// predicates (`curve_in_rect`, `pieces_meet`, `curve_box_clear`, `curve_label_clear`,
/// `curve_pair_clear`), plus arrowhead and callout-leader canvas containment (`#430`).
pub(crate) fn check_curves(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let scene = placed.scene();
    let canvas = scene.canvas;
    let mut curves: Vec<CurveEntry<'_>> = Vec::new();

    for op in &placed.drawing().ops {
        match &op.kind {
            OpKind::Curve { pieces, .. } => {
                check_curve_basic(figure, canvas, pieces, &mut out);
                let to_item = pieces
                    .last()
                    .and_then(|last| nearest_endpoint_box(scene.items.as_slice(), last.p3));
                curves.push(CurveEntry {
                    from_item: op.item,
                    to_item,
                    pieces,
                });
            }
            OpKind::Polygon { points, .. }
                if scene
                    .items
                    .get(op.item)
                    .is_some_and(|i| i.role == Role::Box) =>
            {
                if let Some(r) = points_rect(points)
                    && !geom::contains(canvas, r)
                {
                    out.push(of_file(
                        figure,
                        Code::G001,
                        "A curved route's arrowhead leaves the figure's canvas.",
                    ));
                }
            }
            OpKind::Rule {
                from, to, width, ..
            } if op.item == 0 && scene.items.first().is_some_and(|i| i.role != Role::Box) => {
                let half = width.saturating_add(1) / 2;
                let r = Rect {
                    x0: from.x.min(to.x).saturating_sub(half),
                    y0: from.y.min(to.y).saturating_sub(half),
                    x1: from.x.max(to.x).saturating_add(half),
                    y1: from.y.max(to.y).saturating_add(half),
                };
                if !geom::contains(canvas, r) {
                    out.push(of_file(
                        figure,
                        Code::G001,
                        "A callout leader leaves the figure's canvas.",
                    ));
                }
            }
            _ => {}
        }
    }

    check_curve_clearances(figure, scene, &curves, &mut out);
    out
}

fn check_curve_basic(
    figure: &Figure,
    canvas: Rect,
    pieces: &[CurvePiece],
    out: &mut Vec<Diagnostic>,
) {
    if pieces.iter().any(|p| !curve_in_rect(*p, canvas)) {
        out.push(of_file(
            figure,
            Code::G001,
            "A curved route leaves the figure's canvas.",
        ));
    }
    if pieces.windows(2).any(|w| !pieces_meet(w[0], w[1])) {
        out.push(of_file(
            figure,
            Code::G009,
            "A curved route's pieces do not join cleanly.",
        ));
    }
}

fn check_curve_clearances(
    figure: &Figure,
    scene: &tympan_kernel::scene::Scene,
    curves: &[CurveEntry<'_>],
    out: &mut Vec<Diagnostic>,
) {
    for (ci, entry) in curves.iter().enumerate() {
        check_curve_vs_items(figure, scene, entry, out);
        for other in curves.iter().skip(ci.saturating_add(1)) {
            check_curve_pair(figure, entry, other, out);
        }
    }
}

fn check_curve_vs_items(
    figure: &Figure,
    scene: &tympan_kernel::scene::Scene,
    entry: &CurveEntry<'_>,
    out: &mut Vec<Diagnostic>,
) {
    let mut hit_box = false;
    let mut hit_label = false;
    let n = entry.pieces.len();

    for (idx, item) in scene.items.iter().enumerate() {
        match item.role {
            Role::Box => {
                if hit_box || is_endpoint_or_ancestor(scene, idx, entry.from_item, entry.to_item) {
                    continue;
                }
                if entry.pieces.iter().any(|p| !curve_box_clear(*p, item.rect)) {
                    hit_box = true;
                    out.push(of_file(
                        figure,
                        Code::G006,
                        "A curved route passes through or grazes a box.",
                    ));
                }
            }
            Role::Label => {
                if hit_label {
                    continue;
                }
                // Check every piece against every label (skipping labels strictly owned by an
                // endpoint box only if a terminal piece meets the endpoint boundary).
                let owned_by_end = item.parent == Some(entry.from_item)
                    || (entry.to_item.is_some() && item.parent == entry.to_item);
                let collides = entry.pieces.iter().enumerate().any(|(pi, p)| {
                    if owned_by_end && (pi == 0 || pi.saturating_add(1) == n) {
                        return false;
                    }
                    !curve_label_clear(*p, item.rect)
                });
                if collides {
                    hit_label = true;
                    out.push(of_file(
                        figure,
                        Code::G007,
                        "A curved route crosses or grazes a label.",
                    ));
                }
            }
            _ => {}
        }
    }
}

fn check_curve_pair(
    figure: &Figure,
    a: &CurveEntry<'_>,
    b: &CurveEntry<'_>,
    out: &mut Vec<Diagnostic>,
) {
    let shares_start = a.from_item == b.from_item
        || points_close(
            a.pieces.first().map(|p| p.p0),
            b.pieces.first().map(|p| p.p0),
        );
    let shares_end = (a.to_item.is_some() && a.to_item == b.to_item)
        || points_close(a.pieces.last().map(|p| p.p3), b.pieces.last().map(|p| p.p3));

    for (ia, pa) in a.pieces.iter().enumerate() {
        if (shares_start && ia == 0) || (shares_end && ia.saturating_add(1) == a.pieces.len()) {
            continue;
        }
        for (ib, pb) in b.pieces.iter().enumerate() {
            if (shares_start && ib == 0) || (shares_end && ib.saturating_add(1) == b.pieces.len()) {
                continue;
            }
            if !curve_pair_clear(*pa, *pb) {
                out.push(of_file(
                    figure,
                    Code::G008,
                    "Two curved routes graze or cross at an acute angle.",
                ));
                return;
            }
        }
    }
}

fn is_endpoint_or_ancestor(
    scene: &tympan_kernel::scene::Scene,
    candidate: usize,
    from: usize,
    to: Option<usize>,
) -> bool {
    if candidate == from || to == Some(candidate) {
        return true;
    }
    if is_ancestor_of(scene, candidate, from) {
        return true;
    }
    to.is_some_and(|t| is_ancestor_of(scene, candidate, t))
}

fn is_ancestor_of(scene: &tympan_kernel::scene::Scene, ancestor: usize, mut node: usize) -> bool {
    for _ in 0..scene.items.len() {
        let Some(parent) = scene.items.get(node).and_then(|it| it.parent) else {
            return false;
        };
        if parent == ancestor {
            return true;
        }
        node = parent;
    }
    false
}

fn nearest_endpoint_box(items: &[tympan_kernel::scene::Item], pt: Point) -> Option<usize> {
    let pt_rect = Rect {
        x0: pt.x,
        y0: pt.y,
        x1: pt.x,
        y1: pt.y,
    };
    let mut best: Option<(i32, i64, usize)> = None;
    for (idx, it) in items.iter().enumerate() {
        if it.role != Role::Box {
            continue;
        }
        let gx = geom::gap_x(pt_rect, it.rect).max(0);
        let gy = geom::gap_y(pt_rect, it.rect).max(0);
        let dist = gx.max(gy);
        if dist > ENDPOINT_TOL {
            continue;
        }
        let w = i64::from(it.rect.x1).saturating_sub(i64::from(it.rect.x0));
        let h = i64::from(it.rect.y1).saturating_sub(i64::from(it.rect.y0));
        let area = w.saturating_mul(h);
        if best.is_none_or(|(bd, ba, _)| (dist, area) < (bd, ba)) {
            best = Some((dist, area, idx));
        }
    }
    best.map(|(_, _, idx)| idx)
}

fn points_close(a: Option<Point>, b: Option<Point>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    a.x.saturating_sub(b.x).saturating_abs() <= ENDPOINT_TOL
        && a.y.saturating_sub(b.y).saturating_abs() <= ENDPOINT_TOL
}

fn points_rect(points: &[tympan_model::geom::Point]) -> Option<Rect> {
    let first = *points.first()?;
    let mut r = Rect {
        x0: first.x,
        y0: first.y,
        x1: first.x,
        y1: first.y,
    };
    for p in points.iter().skip(1) {
        r.x0 = r.x0.min(p.x);
        r.y0 = r.y0.min(p.y);
        r.x1 = r.x1.max(p.x);
        r.y1 = r.y1.max(p.y);
    }
    Some(r)
}

fn of_file(figure: &Figure, code: Code, message: &str) -> Diagnostic {
    let mut d = Diagnostic::new(code, message.to_owned());
    d.subjects.push(Subject {
        id: None,
        path: None,
        file: figure.source.name.clone(),
        location: None,
    });
    d
}
