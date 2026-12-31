//! Boxes that are not drawn as their rectangle: their outline in the checked scene, and where a
//! line meets it.
//!
//! An outline comes from the box's [`ShapeTemplate`], compiled at the box's own rectangle: that
//! is the outer edge of the border, which is drawn within it. A line that ends on a side of the
//! rectangle is taken on to the outline, straight in from that side, and the outline is cut
//! there, so that the kernel can see that the two meet.

use tympan_kernel::curve::{CurveKind, CurvePiece};
use tympan_kernel::shape::{HALFPLANE_NORM_LIMIT, PortSpan, ShapeEnvelope, point_on_port};
use tympan_kernel::{Point, Rect, Shape};
use tympan_model::figure::Side;
use tympan_model::pack::ShapeTemplate;
use tympan_model::shape_pack;

/// How often a curved piece of an outline is halved to find where a line meets it.
const HALVINGS: usize = 24;

/// The outline of one box, with the places where lines meet it.
#[derive(Clone, Debug)]
pub(crate) struct Outline {
    item: usize,
    pieces: Vec<CurvePiece>,
    ports: Vec<PortSpan>,
}

/// The coordinate along the way in from a side, and the one along the side.
fn axes(side: Side, p: Point) -> (i32, i32) {
    match side {
        Side::E | Side::W => (p.x, p.y),
        Side::N | Side::S => (p.y, p.x),
    }
}

/// The outward direction of a side.
fn outward(side: Side) -> (i32, i32) {
    match side {
        Side::N => (0, -1),
        Side::E => (1, 0),
        Side::S => (0, 1),
        Side::W => (-1, 0),
    }
}

fn narrow(v: i64) -> i32 {
    i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX })
}

fn middle(a: Point, b: Point) -> Point {
    let mid = |a: i32, b: i32| narrow(i64::from(a).saturating_add(i64::from(b)) >> 1);
    Point {
        x: mid(a.x, b.x),
        y: mid(a.y, b.y),
    }
}

/// Both halves of a piece, by de Casteljau's construction.
fn halves(piece: CurvePiece) -> (CurvePiece, CurvePiece) {
    let part = |p0, p3, kind| CurvePiece {
        p0,
        p3,
        kind,
        half: piece.half,
    };
    match piece.kind {
        CurveKind::Line => {
            let m = middle(piece.p0, piece.p3);
            (
                part(piece.p0, m, CurveKind::Line),
                part(m, piece.p3, CurveKind::Line),
            )
        }
        CurveKind::Quad { ctrl } => {
            let (a, b) = (middle(piece.p0, ctrl), middle(ctrl, piece.p3));
            let m = middle(a, b);
            (
                part(piece.p0, m, CurveKind::Quad { ctrl: a }),
                part(m, piece.p3, CurveKind::Quad { ctrl: b }),
            )
        }
        CurveKind::Cubic { c1, c2 } => {
            let (a, b, c) = (middle(piece.p0, c1), middle(c1, c2), middle(c2, piece.p3));
            let (d, e) = (middle(a, b), middle(b, c));
            let m = middle(d, e);
            (
                part(piece.p0, m, CurveKind::Cubic { c1: a, c2: d }),
                part(m, piece.p3, CurveKind::Cubic { c1: e, c2: c }),
            )
        }
    }
}

/// Whether `at` is between the ends of a piece, counted along the side.
fn spans(piece: CurvePiece, side: Side, at: i32) -> bool {
    let (a, b) = (axes(side, piece.p0).1, axes(side, piece.p3).1);
    a.min(b) <= at && at <= a.max(b)
}

/// How far out the chord of a piece is where the line runs in, measured outward; of a piece
/// that runs along the line, its outer end.
fn reach(piece: CurvePiece, side: Side, at: i32) -> i64 {
    let ((far0, along0), (far1, along1)) = (axes(side, piece.p0), axes(side, piece.p3));
    let sign = match side {
        Side::E | Side::S => 1_i64,
        Side::N | Side::W => -1,
    };
    let (far0, far1) = (
        i64::from(far0).saturating_mul(sign),
        i64::from(far1).saturating_mul(sign),
    );
    let run = i64::from(along1).saturating_sub(i64::from(along0));
    if run == 0 {
        return far0.max(far1);
    }
    let done = i64::from(at).saturating_sub(i64::from(along0));
    far0.saturating_add(
        far1.saturating_sub(far0)
            .saturating_mul(done)
            .div_euclid(run),
    )
}

/// Cuts a curved piece where it is `at` along the side: the parts in order, and the cut.
fn cut_curve(piece: CurvePiece, side: Side, at: i32) -> (Vec<CurvePiece>, Point) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut rest = piece;
    for _ in 0..HALVINGS {
        if axes(side, rest.p0).1 == at || axes(side, rest.p3).1 == at {
            break;
        }
        let (one, two) = halves(rest);
        if spans(one, side, at) {
            after.push(two);
            rest = one;
        } else {
            before.push(one);
            rest = two;
        }
    }
    let off = |p: Point| i64::from(axes(side, p).1).abs_diff(i64::from(at));
    let cut = if off(rest.p0) <= off(rest.p3) {
        rest.p0
    } else {
        rest.p3
    };
    before.push(rest);
    before.extend(after.into_iter().rev());
    (before, cut)
}

/// Cuts a straight piece where it is `at` along the side.
fn cut_line(piece: CurvePiece, side: Side, at: i32) -> (Vec<CurvePiece>, Point) {
    let sign = match side {
        Side::E | Side::S => 1,
        Side::N | Side::W => -1,
    };
    let far = narrow(reach(piece, side, at).saturating_mul(sign));
    let cut = match side {
        Side::E | Side::W => Point { x: far, y: at },
        Side::N | Side::S => Point { x: at, y: far },
    };
    if cut == piece.p0 || cut == piece.p3 {
        return (vec![piece], cut);
    }
    let parts = vec![
        CurvePiece { p3: cut, ..piece },
        CurvePiece { p0: cut, ..piece },
    ];
    (parts, cut)
}

/// The normal of a straight piece that points out of the side, in the range of a port's.
fn normal(piece: CurvePiece, side: Side) -> (i32, i32) {
    let (ox, oy) = outward(side);
    if piece.kind != CurveKind::Line {
        return (ox, oy);
    }
    let dx = i64::from(piece.p3.x).saturating_sub(i64::from(piece.p0.x));
    let dy = i64::from(piece.p3.y).saturating_sub(i64::from(piece.p0.y));
    let out = dy
        .saturating_mul(i64::from(ox))
        .saturating_sub(dx.saturating_mul(i64::from(oy)));
    if out == 0 {
        return (ox, oy);
    }
    let (mut nx, mut ny) = if out > 0 { (dy, -dx) } else { (-dy, dx) };
    let limit = i64::from(HALFPLANE_NORM_LIMIT);
    while nx.abs() > limit || ny.abs() > limit {
        nx /= 2;
        ny /= 2;
    }
    if (nx, ny) == (0, 0) {
        return (ox, oy);
    }
    (narrow(nx), narrow(ny))
}

/// Whether a port lies on a piece the way the kernel reads it.
fn lies_on(port: &PortSpan, piece: &CurvePiece) -> bool {
    let whole = PortSpan {
        a: piece.p0,
        b: piece.p3,
        nx: 0,
        ny: 0,
        on_boundary: 0,
    };
    if piece.kind == CurveKind::Line {
        point_on_port(port.a, whole) && point_on_port(port.b, whole)
    } else {
        port.a == port.b && (port.a == piece.p0 || port.a == piece.p3)
    }
}

impl Outline {
    /// The outline of the box `item` at `frame`, and the room it gives its contents. `stroke`
    /// is the width of its border.
    pub(crate) fn new(
        item: usize,
        frame: Rect,
        template: &ShapeTemplate,
        stroke: i32,
    ) -> Option<(Outline, Rect)> {
        let compiled = shape_pack::compile(template, frame)?;
        let mut pieces: Vec<CurvePiece> = compiled
            .boundaries
            .iter()
            .map(|piece| CurvePiece {
                half: stroke.max(0),
                ..*piece
            })
            .collect();
        // Short pieces are close to their chords, which is what the kernel measures.
        for _ in 0..3 {
            pieces = pieces
                .into_iter()
                .flat_map(|piece| match piece.kind {
                    CurveKind::Line => vec![piece],
                    CurveKind::Quad { .. } | CurveKind::Cubic { .. } => {
                        let (one, two) = halves(piece);
                        vec![one, two]
                    }
                })
                .collect();
        }
        let outline = Outline {
            item,
            pieces,
            ports: Vec::new(),
        };
        Some((outline, compiled.slot))
    }

    pub(crate) fn item(&self) -> usize {
        self.item
    }

    /// Where a line that comes in at `at` along a side meets the outline; the outline is cut
    /// there. `None` where nothing is drawn on its way.
    pub(crate) fn meet(&mut self, side: Side, at: i32) -> Option<Point> {
        let (n, piece) = self
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| spans(**piece, side, at))
            .max_by_key(|(_, piece)| reach(**piece, side, at))
            .map(|(n, piece)| (n, *piece))?;
        let (nx, ny) = normal(piece, side);
        let level = axes(side, piece.p0).0 == axes(side, piece.p3).0;
        let (a, b, cut) = if piece.kind == CurveKind::Line && level {
            // The piece runs along the side: a line may end anywhere on it.
            let far = axes(side, piece.p0).0;
            let cut = match side {
                Side::E | Side::W => Point { x: far, y: at },
                Side::N | Side::S => Point { x: at, y: far },
            };
            (piece.p0, piece.p3, cut)
        } else {
            let (parts, cut) = if piece.kind == CurveKind::Line {
                cut_line(piece, side, at)
            } else {
                cut_curve(piece, side, at)
            };
            self.pieces.splice(n..=n, parts);
            (cut, cut, cut)
        };
        let port = PortSpan {
            a,
            b,
            nx,
            ny,
            on_boundary: 0,
        };
        if !self.ports.contains(&port) {
            self.ports.push(port);
        }
        Some(cut)
    }

    /// Moves the outline and its ports.
    pub(crate) fn shift(&mut self, by: (i32, i32)) {
        for piece in &mut self.pieces {
            crate::scene::shift_piece(piece, by);
        }
        for port in &mut self.ports {
            crate::scene::shift_point(&mut port.a, by);
            crate::scene::shift_point(&mut port.b, by);
        }
    }

    /// Adds the outline to a scene.
    pub(crate) fn state(&self, curved: &mut tympan_kernel::Curved) {
        let envelope = ShapeEnvelope {
            first_part: 0,
            part_count: 0,
            first_boundary: curved.boundaries.len(),
            boundary_count: self.pieces.len(),
            closed: true,
            first_port: curved.ports.len(),
            port_count: self.ports.len(),
        };
        curved.boundaries.extend_from_slice(&self.pieces);
        // The outline may have been cut since a port was found, so its piece is named last.
        curved.ports.extend(self.ports.iter().map(|port| {
            PortSpan {
                on_boundary: self
                    .pieces
                    .iter()
                    .position(|piece| lies_on(port, piece))
                    .unwrap_or(usize::MAX),
                ..*port
            }
        }));
        curved.shapes.push(Shape {
            item: self.item,
            envelope,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(p0: (i32, i32), p3: (i32, i32)) -> CurvePiece {
        CurvePiece {
            p0: Point { x: p0.0, y: p0.1 },
            p3: Point { x: p3.0, y: p3.1 },
            kind: CurveKind::Line,
            half: 0,
        }
    }

    fn outline(pieces: Vec<CurvePiece>) -> Outline {
        Outline {
            item: 0,
            pieces,
            ports: Vec::new(),
        }
    }

    #[test]
    fn a_line_meets_the_slanted_side_and_not_the_rectangle() {
        // A parallelogram 100 by 40 whose sides lean by 20.
        let mut lean = outline(vec![
            line((20, 0), (100, 0)),
            line((100, 0), (80, 40)),
            line((80, 40), (0, 40)),
            line((0, 40), (20, 0)),
        ]);
        assert_eq!(lean.meet(Side::E, 20), Some(Point { x: 90, y: 20 }));
        assert_eq!(lean.meet(Side::W, 20), Some(Point { x: 10, y: 20 }));
        assert_eq!(lean.meet(Side::N, 50), Some(Point { x: 50, y: 0 }));
        // Above the box's left corner nothing is drawn at the top: the slant is what is met.
        assert_eq!(lean.meet(Side::N, 10), Some(Point { x: 10, y: 20 }));
        assert_eq!(lean.meet(Side::E, 41), None);
        let mut curved = tympan_kernel::Curved::default();
        lean.state(&mut curved);
        assert_eq!(curved.shapes.len(), 1);
        assert!(
            curved
                .ports
                .iter()
                .all(|p| p.on_boundary < curved.boundaries.len())
        );
        assert!(curved.ports.iter().all(|p| (p.nx, p.ny) != (0, 0)));
    }

    #[test]
    fn a_line_meets_a_lobe_where_it_is() {
        let lobe = CurvePiece {
            p0: Point { x: 0, y: 0 },
            p3: Point { x: 0, y: 8000 },
            kind: CurveKind::Cubic {
                c1: Point { x: 4000, y: 0 },
                c2: Point { x: 4000, y: 8000 },
            },
            half: 0,
        };
        let mut lobed = outline(vec![lobe]);
        let met = lobed.meet(Side::E, 4000);
        // Halfway along, three quarters of the way out to the controls.
        assert!(met.is_some_and(|p| p.y == 4000 && p.x == 3000), "{met:?}");
        assert!(lobed.pieces.windows(2).all(|w| w[0].p3 == w[1].p0));
    }
}
