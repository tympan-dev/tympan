//! The scene the checker judges, and admission: the one way to obtain an [`Admitted`] scene.
//!
//! Admission establishes the facts every later function relies on: rectangles are well formed
//! and in range, every index names an item of the right kind, parents come before children, and
//! an edge and its segments name each other.

use alloc::vec::Vec;

use crate::curve::CurvePiece;
use crate::geom::{self, Point, Rect};
use crate::shape::{ConvexPart, HalfPlane, PortSpan, ShapeEnvelope};
use crate::{CANVAS_LIMIT_UNITS, SUBUNITS_PER_UNIT};

mod admits;

use admits::{refused_curved, refused_group, refused_stroke};

/// The most items a scene may hold. It bounds the pairwise rules at about 2^24 tests.
pub const ITEM_LIMIT: usize = 4096;

/// The most exceptions a scene may declare. It bounds the findings the checker can return.
pub const ALLOW_LIMIT: usize = 65_536;

/// The most strokes a scene may hold.
pub const STROKE_LIMIT: usize = 65_536;

/// Stroke groups are numbered below this.
pub const GROUP_LIMIT: usize = 1024;

/// The most curves a scene may hold.
pub const CURVE_LIMIT: usize = 1024;

/// The most pieces the curves of a scene, and the outlines of its shapes, may be made of.
pub const PIECE_LIMIT: usize = 65_536;

/// The largest half width of a stroke, in sub-units.
pub const HALF_LIMIT: i32 = 1_048_576;

/// The largest canvas side in sub-units.
pub const CANVAS_LIMIT: i32 = CANVAS_LIMIT_UNITS * SUBUNITS_PER_UNIT;

/// What an item is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// A node or a container.
    Box,
    /// A text block: `rect` is its ink, `slot` the room reserved for it.
    Label,
    /// One straight stroked piece of a route, stroke width included.
    Segment,
    /// An arrowhead, a start dot, anything else an edge paints.
    Mark,
    /// A line that is not a run of segments, its heads included: `rect` holds all its ink, and a
    /// [`Curve`] says what it is made of.
    Curve,
}

/// One painted thing, as the checker sees it: a rectangle that contains all of its ink.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item {
    /// What the item is.
    pub role: Role,
    /// A rectangle containing all of the item's ink.
    pub rect: Rect,
    /// The room something is given. For a label, the room reserved for its ink. For a box, the
    /// inside of its border, where its contents may lie; it is within `rect`. Equal to `rect`
    /// for a segment or a mark.
    pub slot: Rect,
    /// The enclosing box, which comes earlier in the item list.
    pub parent: Option<usize>,
    /// The owning edge. Required for segments and marks, optional for labels, absent for boxes.
    pub edge: Option<usize>,
}

/// A connection: its two boxes and the run of segments that draws it, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Edge {
    /// The box the route leaves. Equal to `to` for a self-loop.
    pub from: usize,
    /// The box the route enters.
    pub to: usize,
    /// Index of the first segment.
    pub first: usize,
    /// Number of segments, at least one.
    pub count: usize,
    /// The trunk this edge belongs to, if the author asked for one. Two edges of one trunk that
    /// leave or arrive by one port may run as one line from it.
    pub trunk: Option<u32>,
}

/// A rule of the checker. The diagnostic codes are in the kernel RFC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    /// G001: outside the canvas.
    OutsideCanvas,
    /// G002: outside the enclosing box.
    OutsideParent,
    /// G003: two unrelated boxes closer than the clearance.
    BoxOverlap,
    /// G004: ink outside the label's slot.
    LabelOverflow,
    /// G005: a label slot meets another slot or a foreign box.
    LabelCollision,
    /// G006: a route meets a box it does not belong in.
    EdgeThroughBox,
    /// G007: two routes run along each other.
    EdgeOverlap,
    /// G008: a route meets a label slot.
    EdgeOverLabel,
    /// G009: a route is not a chain from its first box to its second.
    RouteBroken,
    /// G001: a stroke reaches out of the canvas.
    StrokeOutsideCanvas,
    /// G002: a stroke reaches out of the slot of the box it belongs to.
    StrokeOutsideParent,
    /// G013: a stroke comes within the ink gap of a label.
    LabelOnStroke,
    /// G006: a stroke comes within the ink gap of a foreign box.
    StrokeThroughBox,
    /// G009: an arrow stroke group does not join its source or target stroke group.
    StrokeBroken,
    /// G006: a curve comes within the ink gap of a box it does not join, comes back to one it
    /// joins, leaves one it goes into, or runs along the border of one round an end of it.
    CurveThroughBox,
    /// G007: a curve runs along a route.
    CurveOverRoute,
    /// G008: a curve comes within the ink gap of a label.
    CurveOverLabel,
    /// G007: two curves run along each other.
    CurvesMeet,
    /// G009: a route stops at the rectangle of a shaped box, short of its outline.
    RouteOffOutline,
    /// G009: a curve is not a chain from what it leaves to what it enters, from outline to
    /// outline.
    CurveBroken,
    /// G002: the room a shaped box gives its contents reaches its outline.
    ShapeOverflow,
    /// A001: a declared exception that excuses nothing.
    UnusedAllow,
}

/// An exception the author declared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Allow {
    /// The rule it excuses.
    pub rule: Rule,
    /// The item it is about.
    pub a: usize,
    /// The second item, for rules about pairs.
    pub b: Option<usize>,
}

/// A straight piece of a chart's line with its half width; a point when the ends are one. The
/// checker takes the ink to be the square swept along the segment from `a` to `b`, which holds
/// the round or butt ended ink that is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    /// One end.
    pub a: Point,
    /// The other.
    pub b: Point,
    /// Half the width, rounded up.
    pub half: i32,
    /// The box that must hold the ink, if any.
    pub parent: Option<usize>,
    /// What the piece is part of: a series, the gridlines. A finding and an exception name the
    /// group, not the piece.
    pub group: usize,
}

/// What a stroke group is, for the box and endpoint rules (G006, G009).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeGroupKind {
    /// A line that keeps [`crate::INK_GAP`] from every foreign box (G006).
    Line,
    /// A line allowed to pass through boxes (such as a sequence lifeline or activation bar).
    PassBox,
    /// A directed arrow that keeps [`crate::INK_GAP`] from every foreign box (G006) and whose
    /// first stroke's start meets `from_group` and last stroke's end meets `to_group` (G009).
    Arrow {
        /// The group the arrow leaves.
        from_group: usize,
        /// The group the arrow enters.
        to_group: usize,
    },
}

/// Rules metadata for one stroke group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StrokeGroup {
    /// The group number (`< GROUP_LIMIT`), matching [`Stroke::group`].
    pub group: usize,
    /// How strokes of this group are checked against boxes and endpoints.
    pub kind: StrokeGroupKind,
}

/// An arrowhead at an end of a curve.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Head {
    /// Where it points.
    pub tip: Point,
    /// A rectangle containing all of its ink.
    pub ink: Rect,
}

/// A line that does not follow the axes: a run of pieces from one item to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Curve {
    /// Its item, of role [`Role::Curve`].
    pub item: usize,
    /// What it leaves: a box, or a segment that it goes on from.
    pub from: usize,
    /// What it enters: a box, a segment, or a label that it points at.
    pub to: usize,
    /// Index of its first piece.
    pub first: usize,
    /// Number of pieces, at least one.
    pub count: usize,
    /// The head at `to`.
    pub head: Option<Head>,
    /// The head at `from`.
    pub tail: Option<Head>,
}

/// The outline of a box that is not drawn as its rectangle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    /// The box.
    pub item: usize,
    /// Its runs of parts, outline pieces and ports.
    pub envelope: ShapeEnvelope,
}

/// The curves of a scene and the outlines of its shaped boxes, each listed by item.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Curved {
    /// The curves, in strictly increasing order of their items.
    pub curves: Vec<Curve>,
    /// The pieces the curves are made of.
    pub pieces: Vec<CurvePiece>,
    /// The shaped boxes, in strictly increasing order of their items.
    pub shapes: Vec<Shape>,
    /// The pieces the outlines are made of.
    pub boundaries: Vec<CurvePiece>,
    /// Where lines join the outlines.
    pub ports: Vec<PortSpan>,
    /// The convex parts of the shapes that state any.
    pub parts: Vec<ConvexPart>,
    /// The half-planes of those parts.
    pub planes: Vec<HalfPlane>,
}

/// Everything the checker judges.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Scene {
    /// The drawing area.
    pub canvas: Rect,
    /// The least distance between unrelated boxes, at least zero.
    pub clearance: i32,
    /// The painted items, parents before children.
    pub items: Vec<Item>,
    /// The connections.
    pub edges: Vec<Edge>,
    /// The declared exceptions.
    pub allows: Vec<Allow>,
    /// The straight pieces of charts and sequences, listed by group.
    pub strokes: Vec<Stroke>,
    /// Rules metadata for stroke groups, in strictly increasing order of `group`.
    pub groups: Vec<StrokeGroup>,
    /// The lines and outlines that are not rectangles.
    pub curved: Curved,
}

/// One violation, with the exact amount per axis in sub-units.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Finding {
    /// The rule that was violated.
    pub rule: Rule,
    /// The item it is about; for [`Rule::UnusedAllow`], the index of the exception.
    pub a: usize,
    /// The second item, for rules about pairs.
    pub b: Option<usize>,
    /// The horizontal amount.
    pub dx: i32,
    /// The vertical amount.
    pub dy: i32,
}

/// Why a scene was not admitted. The index names the offending item, edge or exception.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// More than [`ITEM_LIMIT`] items.
    TooManyItems,
    /// More than [`ALLOW_LIMIT`] exceptions.
    TooManyAllows,
    /// A negative clearance.
    NegativeClearance,
    /// The canvas is malformed, out of range or larger than [`CANVAS_LIMIT`] on a side.
    BadCanvas,
    /// An item has a coordinate beyond [`crate::COORD_LIMIT`].
    OutOfRange(usize),
    /// An item's `rect` or `slot` has its sides out of order, a box's slot reaches out of its
    /// `rect`, or the slot of a segment or mark differs from it.
    MalformedRect(usize),
    /// An item's parent is not an earlier box.
    BadParent(usize),
    /// An item's edge is missing, unwanted or does not exist, or a segment is outside its
    /// edge's run.
    BadItemEdge(usize),
    /// An edge names something other than two boxes and a non-empty run of its own segments.
    BadEdge(usize),
    /// An exception names something that cannot exist.
    BadAllow(usize),
    /// More than [`STROKE_LIMIT`] strokes.
    TooManyStrokes,
    /// A stroke is out of range, has a half width or a group out of bounds, comes after a
    /// stroke of a higher group, has a parent that is not a box, or has another parent than the
    /// stroke of its group before it.
    BadStroke(usize),
    /// More than [`GROUP_LIMIT`] stroke groups.
    TooManyGroups,
    /// A stroke group has a group or endpoint out of bounds, or is not strictly after the one
    /// before it.
    BadGroup(usize),
    /// More than [`CURVE_LIMIT`] curves or [`PIECE_LIMIT`] pieces, or as many shapes, outline
    /// pieces, ports, parts or half-planes.
    TooManyPieces,
    /// A piece of a curve is out of range or has a half width out of bounds.
    BadPiece(usize),
    /// A curve's item is not a [`Role::Curve`] after that of the curve before it, an end is of
    /// the wrong kind, its run is empty or past the pieces, or ink of it is outside its item.
    /// Past the last curve: an item of a curve has none.
    BadCurve(usize),
    /// A piece of an outline is out of range or has a half width out of bounds.
    BadBoundary(usize),
    /// A port is out of range, or its normal is.
    BadPort(usize),
    /// A shape's item is not a box after that of the shape before it, or a run of it is past
    /// what it runs in. A shape states no convex parts yet.
    BadShape(usize),
}

/// A scene that passed [`admit`]. There is no other way to make one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Admitted {
    scene: Scene,
}

impl Admitted {
    /// The admitted scene.
    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
}

/// Admits a scene, or names the first thing wrong with it.
///
/// # Errors
///
/// A [`Refusal`] when the scene breaks a structural rule. This is a fault in the program that
/// built the scene, not in the figure: placement mistakes are findings, not refusals.
pub fn admit(whole: Scene) -> Result<Admitted, Refusal> {
    match first_refusal(&whole) {
        Some(refusal) => Err(refusal),
        None => Ok(Admitted { scene: whole }),
    }
}

fn first_refusal(whole: &Scene) -> Option<Refusal> {
    if whole.items.len() > ITEM_LIMIT {
        return Some(Refusal::TooManyItems);
    }
    if whole.allows.len() > ALLOW_LIMIT {
        return Some(Refusal::TooManyAllows);
    }
    if whole.clearance < 0 {
        return Some(Refusal::NegativeClearance);
    }
    if !canvas_ok(whole.canvas) {
        return Some(Refusal::BadCanvas);
    }
    if let Some(refusal) = refused_item(whole) {
        return Some(refusal);
    }
    if let Some(refusal) = refused_edge(whole) {
        return Some(refusal);
    }
    if let Some(refusal) = refused_allow(whole) {
        return Some(refusal);
    }
    if let Some(refusal) = refused_stroke(whole) {
        return Some(refusal);
    }
    if let Some(refusal) = refused_group(whole) {
        return Some(refusal);
    }
    refused_curved(whole)
}

fn canvas_ok(canvas: Rect) -> bool {
    geom::in_range(canvas)
        && geom::ordered(canvas)
        && geom::width(canvas) <= CANVAS_LIMIT
        && geom::height(canvas) <= CANVAS_LIMIT
}

fn refused_item(whole: &Scene) -> Option<Refusal> {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i) {
            let refusal = item_refusal(whole, i, *item);
            if refusal.is_some() {
                return refusal;
            }
        }
        i = i.saturating_add(1);
    }
    None
}

fn item_refusal(whole: &Scene, i: usize, item: Item) -> Option<Refusal> {
    if !geom::in_range(item.rect) || !geom::in_range(item.slot) {
        return Some(Refusal::OutOfRange(i));
    }
    if !geom::ordered(item.rect) || !geom::ordered(item.slot) || !slot_ok(item) {
        return Some(Refusal::MalformedRect(i));
    }
    if !parent_ok(whole, i, item.parent) {
        return Some(Refusal::BadParent(i));
    }
    if !item_edge_ok(whole, i, item) {
        return Some(Refusal::BadItemEdge(i));
    }
    None
}

fn slot_ok(item: Item) -> bool {
    match item.role {
        Role::Label => true,
        Role::Box => geom::contains(item.rect, item.slot),
        Role::Segment | Role::Mark | Role::Curve => item.slot == item.rect,
    }
}

fn parent_ok(whole: &Scene, i: usize, parent: Option<usize>) -> bool {
    match parent {
        Some(p) => p < i && is_box(whole, p),
        None => true,
    }
}

fn is_box(whole: &Scene, i: usize) -> bool {
    match whole.items.get(i) {
        Some(item) => item.role == Role::Box,
        None => false,
    }
}

fn item_edge_ok(whole: &Scene, i: usize, item: Item) -> bool {
    match item.role {
        Role::Box | Role::Curve => item.edge.is_none(),
        Role::Label => match item.edge {
            Some(e) => e < whole.edges.len(),
            None => true,
        },
        Role::Segment => match item.edge {
            Some(e) => in_run(whole, e, i),
            None => false,
        },
        Role::Mark => match item.edge {
            Some(e) => e < whole.edges.len(),
            None => false,
        },
    }
}

/// Whether item `i` lies in the segment run of edge `e`.
fn in_run(whole: &Scene, e: usize, i: usize) -> bool {
    match whole.edges.get(e) {
        Some(edge) => match edge.first.checked_add(edge.count) {
            Some(end) => edge.first <= i && i < end,
            None => false,
        },
        None => false,
    }
}

fn refused_edge(whole: &Scene) -> Option<Refusal> {
    let mut e: usize = 0;
    while e < whole.edges.len() {
        if let Some(edge) = whole.edges.get(e)
            && !edge_ok(whole, e, *edge)
        {
            return Some(Refusal::BadEdge(e));
        }
        e = e.saturating_add(1);
    }
    None
}

fn edge_ok(whole: &Scene, e: usize, edge: Edge) -> bool {
    if !is_box(whole, edge.from) || !is_box(whole, edge.to) || edge.count == 0 {
        return false;
    }
    match edge.first.checked_add(edge.count) {
        Some(end) => end <= whole.items.len() && run_ok(whole, e, edge.first, end),
        None => false,
    }
}

/// Whether every item in `[first, end)` is a segment of edge `e`.
fn run_ok(whole: &Scene, e: usize, first: usize, end: usize) -> bool {
    let mut i = first;
    while i < end {
        if !is_segment_of(whole, i, e) {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

fn is_segment_of(whole: &Scene, i: usize, e: usize) -> bool {
    match whole.items.get(i) {
        Some(item) => item.role == Role::Segment && same_index(item.edge, Some(e)),
        None => false,
    }
}

/// Whether two optional indexes are the same, both absent included. `==` on an `Option` does not
/// translate (`AGENTS.md`, hard rule 3).
pub(crate) fn same_index(a: Option<usize>, b: Option<usize>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        (None, None) => true,
        _ => false,
    }
}

fn refused_allow(whole: &Scene) -> Option<Refusal> {
    let mut k: usize = 0;
    while k < whole.allows.len() {
        if let Some(allow) = whole.allows.get(k)
            && !allow_ok(whole, *allow)
        {
            return Some(Refusal::BadAllow(k));
        }
        k = k.saturating_add(1);
    }
    None
}

/// Whether the indexes of an exception are of the kinds its rule reports.
fn allow_ok(whole: &Scene, allow: Allow) -> bool {
    let items = whole.items.len();
    match allow.rule {
        Rule::LabelOnStroke | Rule::StrokeThroughBox => {
            allow.a < items && some_below(allow.b, GROUP_LIMIT)
        }
        Rule::StrokeOutsideCanvas | Rule::StrokeBroken => {
            allow.a < GROUP_LIMIT && allow.b.is_none()
        }
        Rule::StrokeOutsideParent => allow.a < GROUP_LIMIT && some_below(allow.b, items),
        Rule::OutsideCanvas
        | Rule::OutsideParent
        | Rule::BoxOverlap
        | Rule::LabelOverflow
        | Rule::LabelCollision
        | Rule::EdgeThroughBox
        | Rule::EdgeOverlap
        | Rule::EdgeOverLabel
        | Rule::RouteBroken
        | Rule::CurveThroughBox
        | Rule::CurveOverRoute
        | Rule::CurveOverLabel
        | Rule::CurvesMeet
        | Rule::RouteOffOutline
        | Rule::CurveBroken
        | Rule::ShapeOverflow
        | Rule::UnusedAllow => {
            let second = match allow.b {
                Some(b) => b < items,
                None => true,
            };
            allow.a < items && second
        }
    }
}

fn some_below(b: Option<usize>, limit: usize) -> bool {
    match b {
        Some(b) => b < limit,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::COORD_LIMIT;
    use alloc::vec;

    fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    fn item(role: Role, rect: Rect, parent: Option<usize>, edge: Option<usize>) -> Item {
        Item {
            role,
            rect,
            slot: rect,
            parent,
            edge,
        }
    }

    /// Two boxes joined by one segment, a mark and an edge label.
    fn good() -> Scene {
        Scene {
            canvas: r(0, 0, 100, 40),
            clearance: 4,
            items: vec![
                item(Role::Box, r(0, 0, 20, 20), None, None),
                item(Role::Box, r(60, 0, 80, 20), None, None),
                item(Role::Segment, r(20, 9, 60, 11), None, Some(0)),
                item(Role::Mark, r(55, 7, 60, 13), None, Some(0)),
                item(Role::Label, r(30, 0, 50, 6), None, Some(0)),
                item(Role::Label, r(2, 2, 18, 18), Some(0), None),
            ],
            edges: vec![Edge {
                from: 0,
                to: 1,
                first: 2,
                count: 1,
                trunk: None,
            }],
            allows: vec![Allow {
                rule: Rule::BoxOverlap,
                a: 0,
                b: Some(1),
            }],
            strokes: Vec::new(),
            groups: Vec::new(),
            curved: Curved::default(),
        }
    }

    fn refusal(change: impl FnOnce(&mut Scene)) -> Option<Refusal> {
        let mut scene = good();
        change(&mut scene);
        admit(scene).err()
    }

    #[test]
    fn a_good_scene_is_admitted_unchanged() {
        assert_eq!(admit(good()).map(|a| a.scene().clone()), Ok(good()));
        // A self-loop is an ordinary edge, and ink outside its slot is a finding, not a refusal.
        assert_eq!(refusal(|s| s.edges[0].to = 0), None);
        assert_eq!(refusal(|s| s.items[5].slot = r(5, 5, 6, 6)), None);
        assert_eq!(refusal(|s| s.edges[0].trunk = Some(7)), None);
    }

    #[test]
    fn whole_scene_refusals() {
        let extra = item(Role::Box, r(0, 0, 1, 1), None, None);
        assert_eq!(refusal(|s| s.items.resize(ITEM_LIMIT, extra)), None);
        assert_eq!(
            refusal(|s| s.items.resize(ITEM_LIMIT + 1, extra)),
            Some(Refusal::TooManyItems)
        );
        let excused = good().allows[0];
        assert_eq!(refusal(|s| s.allows.resize(ALLOW_LIMIT, excused)), None);
        assert_eq!(
            refusal(|s| s.allows.resize(ALLOW_LIMIT + 1, excused)),
            Some(Refusal::TooManyAllows)
        );
        assert_eq!(
            refusal(|s| s.clearance = -1),
            Some(Refusal::NegativeClearance)
        );
        assert_eq!(refusal(|s| s.canvas = r(0, 0, CANVAS_LIMIT, 1)), None);
        assert_eq!(
            refusal(|s| s.canvas = r(-1, 0, CANVAS_LIMIT, 1)),
            Some(Refusal::BadCanvas)
        );
        assert_eq!(
            refusal(|s| s.canvas = r(5, 0, 4, 1)),
            Some(Refusal::BadCanvas)
        );
    }

    #[test]
    fn item_refusals() {
        let far = r(0, 0, COORD_LIMIT + 1, 1);
        assert_eq!(
            refusal(|s| s.items[1].rect = far),
            Some(Refusal::OutOfRange(1))
        );
        assert_eq!(
            refusal(|s| s.items[4].slot = far),
            Some(Refusal::OutOfRange(4))
        );
        assert_eq!(
            refusal(|s| s.items[4].slot = r(9, 0, 8, 1)),
            Some(Refusal::MalformedRect(4))
        );
        // A box's slot is the inside of its border: anywhere within, and nowhere else.
        assert_eq!(refusal(|s| s.items[0].slot = r(1, 1, 9, 9)), None);
        assert_eq!(
            refusal(|s| s.items[0].slot = r(0, 0, 21, 9)),
            Some(Refusal::MalformedRect(0))
        );
        assert_eq!(
            refusal(|s| s.items[1].parent = Some(1)),
            Some(Refusal::BadParent(1))
        );
        assert_eq!(
            refusal(|s| s.items[0].parent = Some(1)),
            Some(Refusal::BadParent(0))
        );
        assert_eq!(
            refusal(|s| s.items[5].parent = Some(2)),
            Some(Refusal::BadParent(5))
        );
        assert_eq!(
            refusal(|s| s.items[0].edge = Some(0)),
            Some(Refusal::BadItemEdge(0))
        );
        assert_eq!(
            refusal(|s| s.items[2].edge = None),
            Some(Refusal::BadItemEdge(2))
        );
        assert_eq!(
            refusal(|s| s.items[3].edge = None),
            Some(Refusal::BadItemEdge(3))
        );
        assert_eq!(
            refusal(|s| s.items[3].edge = Some(1)),
            Some(Refusal::BadItemEdge(3))
        );
        assert_eq!(
            refusal(|s| s.items[4].edge = Some(1)),
            Some(Refusal::BadItemEdge(4))
        );
        let stray = item(Role::Segment, r(0, 30, 9, 31), None, Some(0));
        assert_eq!(
            refusal(|s| s.items.push(stray)),
            Some(Refusal::BadItemEdge(6))
        );
    }

    #[test]
    fn edge_and_allow_refusals() {
        assert_eq!(refusal(|s| s.edges[0].from = 2), Some(Refusal::BadEdge(0)));
        assert_eq!(refusal(|s| s.edges[0].to = 99), Some(Refusal::BadEdge(0)));
        assert_eq!(refusal(|s| s.edges[0].count = 2), Some(Refusal::BadEdge(0)));
        let empty = Edge {
            from: 0,
            to: 1,
            first: 0,
            count: 0,
            trunk: None,
        };
        assert_eq!(refusal(|s| s.edges.push(empty)), Some(Refusal::BadEdge(1)));
        let wild = Edge {
            from: 0,
            to: 1,
            first: usize::MAX,
            count: 2,
            trunk: None,
        };
        assert_eq!(refusal(|s| s.edges.push(wild)), Some(Refusal::BadEdge(1)));
        assert_eq!(refusal(|s| s.allows[0].a = 6), Some(Refusal::BadAllow(0)));
        assert_eq!(
            refusal(|s| s.allows[0].b = Some(6)),
            Some(Refusal::BadAllow(0))
        );
        assert_eq!(refusal(|s| s.allows[0].b = None), None);
    }
}
