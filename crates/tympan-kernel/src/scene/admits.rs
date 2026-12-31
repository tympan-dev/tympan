//! The admission of the curves, the outlines and the strokes of a scene.

use crate::curve::{CurveKind, CurvePiece, curve_in_rect};
use crate::geom::{self, Point, Rect};
use crate::shape::{HALFPLANE_NORM_LIMIT, PortSpan};

use super::{
    CURVE_LIMIT, Curve, Curved, GROUP_LIMIT, HALF_LIMIT, Head, ITEM_LIMIT, Item, PIECE_LIMIT,
    Refusal, Role, STROKE_LIMIT, Scene, Shape, Stroke, StrokeGroup, StrokeGroupKind, is_box,
    same_index,
};

pub(super) fn refused_curved(whole: &Scene) -> Option<Refusal> {
    if too_many_pieces(&whole.curved) {
        return Some(Refusal::TooManyPieces);
    }
    if let Some(k) = bad_piece(&whole.curved.pieces) {
        return Some(Refusal::BadPiece(k));
    }
    if let Some(refusal) = refused_curve(whole) {
        return Some(refusal);
    }
    if let Some(k) = bad_piece(&whole.curved.boundaries) {
        return Some(Refusal::BadBoundary(k));
    }
    if let Some(refusal) = refused_port(whole) {
        return Some(refusal);
    }
    refused_shape(whole)
}

fn too_many_pieces(curved: &Curved) -> bool {
    if curved.curves.len() > CURVE_LIMIT {
        return true;
    }
    if curved.pieces.len() > PIECE_LIMIT {
        return true;
    }
    if curved.shapes.len() > ITEM_LIMIT {
        return true;
    }
    if curved.boundaries.len() > PIECE_LIMIT {
        return true;
    }
    curved.ports.len() > PIECE_LIMIT
}

/// The first piece that is not admissible.
fn bad_piece(pieces: &[CurvePiece]) -> Option<usize> {
    let mut k: usize = 0;
    while k < pieces.len() {
        if let Some(piece) = pieces.get(k)
            && !piece_ok(*piece)
        {
            return Some(k);
        }
        k = k.saturating_add(1);
    }
    None
}

fn piece_ok(piece: CurvePiece) -> bool {
    point_in_range(piece.p0)
        && point_in_range(piece.p3)
        && half_ok(piece.half)
        && kind_ok(piece.kind)
}

fn kind_ok(kind: CurveKind) -> bool {
    match kind {
        CurveKind::Line => true,
        CurveKind::Quad { ctrl } => point_in_range(ctrl),
        CurveKind::Cubic { c1, c2 } => point_in_range(c1) && point_in_range(c2),
    }
}

fn refused_curve(whole: &Scene) -> Option<Refusal> {
    let mut k: usize = 0;
    while k < whole.curved.curves.len() {
        if let Some(line) = whole.curved.curves.get(k)
            && !curve_ok(whole, k, *line)
        {
            return Some(Refusal::BadCurve(k));
        }
        k = k.saturating_add(1);
    }
    // The curves have as many items, all different, so another item of theirs has no curve.
    if curve_items(&whole.items) != whole.curved.curves.len() {
        return Some(Refusal::BadCurve(whole.curved.curves.len()));
    }
    None
}

fn curve_items(items: &[Item]) -> usize {
    let mut found: usize = 0;
    let mut i: usize = 0;
    while i < items.len() {
        if let Some(item) = items.get(i)
            && item.role == Role::Curve
        {
            found = found.saturating_add(1);
        }
        i = i.saturating_add(1);
    }
    found
}

fn curve_ok(whole: &Scene, k: usize, line: Curve) -> bool {
    if !end_ok(whole, line.from) || !end_ok(whole, line.to) || line.count == 0 {
        return false;
    }
    if !curve_follows(whole, k, line.item) {
        return false;
    }
    let Some(end) = line.first.checked_add(line.count) else {
        return false;
    };
    if end > whole.curved.pieces.len() {
        return false;
    }
    match whole.items.get(line.item) {
        Some(item) => {
            item.role == Role::Curve
                && head_ok(line.head, item.rect)
                && head_ok(line.tail, item.rect)
                && ink_within(whole, line.first, end, item.rect)
        }
        None => false,
    }
}

/// Whether item `i` is one a curve may end at.
fn end_ok(whole: &Scene, i: usize) -> bool {
    match whole.items.get(i) {
        Some(item) => matches!(item.role, Role::Box | Role::Segment | Role::Label),
        None => false,
    }
}

fn curve_follows(whole: &Scene, k: usize, item: usize) -> bool {
    if k == 0 {
        return true;
    }
    match whole.curved.curves.get(k.saturating_sub(1)) {
        Some(before) => before.item < item,
        None => false,
    }
}

fn head_ok(head: Option<Head>, outer: Rect) -> bool {
    match head {
        Some(head) => {
            geom::in_range(head.ink)
                && geom::ordered(head.ink)
                && geom::contains(outer, head.ink)
                && point_in_range(head.tip)
        }
        None => true,
    }
}

/// Whether the ink of every piece in `[first, end)` is inside `outer`.
fn ink_within(whole: &Scene, first: usize, end: usize, outer: Rect) -> bool {
    let mut k = first;
    while k < end {
        if let Some(piece) = whole.curved.pieces.get(k)
            && !curve_in_rect(*piece, outer)
        {
            return false;
        }
        k = k.saturating_add(1);
    }
    true
}

fn refused_port(whole: &Scene) -> Option<Refusal> {
    let mut k: usize = 0;
    while k < whole.curved.ports.len() {
        if let Some(port) = whole.curved.ports.get(k)
            && !port_ok(*port)
        {
            return Some(Refusal::BadPort(k));
        }
        k = k.saturating_add(1);
    }
    None
}

fn port_ok(port: PortSpan) -> bool {
    point_in_range(port.a) && point_in_range(port.b) && normal_ok(port.nx) && normal_ok(port.ny)
}

fn normal_ok(n: i32) -> bool {
    if n > HALFPLANE_NORM_LIMIT {
        return false;
    }
    0_i32.saturating_sub(n) <= HALFPLANE_NORM_LIMIT
}

fn refused_shape(whole: &Scene) -> Option<Refusal> {
    let mut k: usize = 0;
    while k < whole.curved.shapes.len() {
        if let Some(outline) = whole.curved.shapes.get(k)
            && !shape_ok(whole, k, *outline)
        {
            return Some(Refusal::BadShape(k));
        }
        k = k.saturating_add(1);
    }
    None
}

fn shape_ok(whole: &Scene, k: usize, outline: Shape) -> bool {
    let envelope = outline.envelope;
    is_box(whole, outline.item)
        && shape_follows(whole, k, outline.item)
        && envelope.part_count == 0
        && run_within(
            envelope.first_boundary,
            envelope.boundary_count,
            whole.curved.boundaries.len(),
        )
        && run_within(
            envelope.first_port,
            envelope.port_count,
            whole.curved.ports.len(),
        )
}

fn shape_follows(whole: &Scene, k: usize, item: usize) -> bool {
    if k == 0 {
        return true;
    }
    match whole.curved.shapes.get(k.saturating_sub(1)) {
        Some(before) => before.item < item,
        None => false,
    }
}

fn run_within(first: usize, count: usize, len: usize) -> bool {
    match first.checked_add(count) {
        Some(end) => end <= len,
        None => false,
    }
}

pub(super) fn refused_group(whole: &Scene) -> Option<Refusal> {
    if whole.groups.len() > GROUP_LIMIT {
        return Some(Refusal::TooManyGroups);
    }
    let mut k: usize = 0;
    while k < whole.groups.len() {
        if let Some(entry) = whole.groups.get(k)
            && !group_ok(whole, k, *entry)
        {
            return Some(Refusal::BadGroup(k));
        }
        k = k.saturating_add(1);
    }
    None
}

fn group_ok(whole: &Scene, k: usize, entry: StrokeGroup) -> bool {
    entry.group < GROUP_LIMIT && group_kind_ok(entry.kind) && group_follows(whole, k, entry)
}

fn group_kind_ok(kind: StrokeGroupKind) -> bool {
    match kind {
        StrokeGroupKind::Line | StrokeGroupKind::PassBox => true,
        StrokeGroupKind::Arrow {
            from_group,
            to_group,
        } => from_group < GROUP_LIMIT && to_group < GROUP_LIMIT,
    }
}

fn group_follows(whole: &Scene, k: usize, entry: StrokeGroup) -> bool {
    if k == 0 {
        return true;
    }
    match whole.groups.get(k.saturating_sub(1)) {
        Some(before) => before.group < entry.group,
        None => false,
    }
}

pub(super) fn refused_stroke(whole: &Scene) -> Option<Refusal> {
    if whole.strokes.len() > STROKE_LIMIT {
        return Some(Refusal::TooManyStrokes);
    }
    let mut k: usize = 0;
    while k < whole.strokes.len() {
        if let Some(piece) = whole.strokes.get(k)
            && !stroke_ok(whole, k, *piece)
        {
            return Some(Refusal::BadStroke(k));
        }
        k = k.saturating_add(1);
    }
    None
}

fn stroke_ok(whole: &Scene, k: usize, piece: Stroke) -> bool {
    point_in_range(piece.a)
        && point_in_range(piece.b)
        && half_ok(piece.half)
        && piece.group < GROUP_LIMIT
        && stroke_parent_ok(whole, piece.parent)
        && follows(whole, k, piece)
}

fn point_in_range(p: Point) -> bool {
    geom::in_range(Rect {
        x0: p.x,
        y0: p.y,
        x1: p.x,
        y1: p.y,
    })
}

fn half_ok(half: i32) -> bool {
    if half < 0 {
        return false;
    }
    half <= HALF_LIMIT
}

fn stroke_parent_ok(whole: &Scene, parent: Option<usize>) -> bool {
    match parent {
        Some(p) => is_box(whole, p),
        None => true,
    }
}

/// Whether stroke `k` may come after the one before it: a later group, or the same group with
/// the same parent.
fn follows(whole: &Scene, k: usize, piece: Stroke) -> bool {
    if k == 0 {
        return true;
    }
    match whole.strokes.get(k.saturating_sub(1)) {
        Some(before) => {
            if before.group == piece.group {
                same_index(before.parent, piece.parent)
            } else {
                before.group < piece.group
            }
        }
        None => true,
    }
}
