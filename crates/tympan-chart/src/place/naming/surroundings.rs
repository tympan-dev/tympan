//! What a place for a name is weighed against.

use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::ColorRole;

use crate::leaders;
use crate::place::geometry::{U, grown};

/// The most free places weighed for one marked point's name.
pub(in crate::place) const MOST_PLACES: usize = 600;

/// What a marked point's name is weighed against: none of it is wrong to touch, but a name
/// reads worse for each.
pub(in crate::place) struct Surroundings<'a> {
    /// The data lines, segment by segment.
    data: Vec<(Point, Point)>,
    /// The heights of the gridlines, the axis and the reference lines.
    level: Vec<i32>,
    bands: &'a [(i32, i32, ColorRole)],
    /// The other points.
    dots: Vec<Point>,
    own: Point,
    /// In a scatter chart a leader may cross points, and an unnamed one is never far.
    scatter: bool,
}

impl<'a> Surroundings<'a> {
    pub(in crate::place) fn of(
        ops: &[Op],
        bands: &'a [(i32, i32, ColorRole)],
        own: Point,
        scatter: bool,
    ) -> Surroundings<'a> {
        let mut found = Surroundings {
            data: Vec::new(),
            level: Vec::new(),
            bands,
            dots: Vec::new(),
            own,
            scatter,
        };
        for op in ops {
            match &op.kind {
                OpKind::Line { points, width, .. } if *width > U => {
                    for pair in points.windows(2) {
                        if let [a, b] = pair {
                            found.data.push((*a, *b));
                        }
                    }
                }
                OpKind::Rule { from, to, .. } if from.y == to.y => found.level.push(from.y),
                OpKind::Dot { centre, .. } if *centre != own => found.dots.push(*centre),
                OpKind::Line { .. }
                | OpKind::Rect { .. }
                | OpKind::Route { .. }
                | OpKind::Head { .. }
                | OpKind::Polygon { .. }
                | OpKind::Area { .. }
                | OpKind::Glyphs { .. }
                | OpKind::Outline { .. }
                | OpKind::Rule { .. }
                | OpKind::Dot { .. }
                | OpKind::Curve { .. }
                | OpKind::Symbol { .. } => {}
            }
        }
        found
    }

    /// Whether a band's edge runs through `block`.
    pub(in crate::place) fn straddles(bands: &[(i32, i32, ColorRole)], block: Rect) -> bool {
        bands
            .iter()
            .flat_map(|&(top, foot, _)| [top, foot])
            .any(|edge| block.y0 < edge && edge < block.y1)
    }

    /// How many pieces of the data lines a leader crosses.
    pub(in crate::place) fn crossings(&self, from: Point, to: Point) -> usize {
        let data = self.data.iter();
        data.filter(|&&line| leaders::cross((from, to), line))
            .count()
    }

    /// How much counts against a name at `block` with this leader: most for each line of
    /// data the leader crosses and for a leader lying along a level line, then for a name
    /// nearer to another point than to its own, then for one across a band's edge.
    pub(in crate::place) fn against(&self, block: Rect, lead: Option<(Point, Point)>) -> u32 {
        let mut count = u32::from(Surroundings::straddles(self.bands, block));
        match lead {
            Some((from, to)) => {
                for &line in &self.data {
                    if leaders::cross((from, to), line) {
                        count = count.saturating_add(8);
                    }
                }
                // The fewer points a leader crosses the better, and a name right beside another
                // point reads as that one's.
                for &point in self.dots.iter().filter(|_| self.scatter) {
                    if leaders::on_point((from, to), point, U) {
                        count = count.saturating_add(1);
                    }
                    let room = grown(block, 16 * U);
                    let beside = room.x0 < point.x && point.x < room.x1;
                    if beside && room.y0 < point.y && point.y < room.y1 {
                        count = count.saturating_add(3);
                    }
                }
                let dx = to.x.saturating_sub(from.x).saturating_abs();
                let dy = to.y.saturating_sub(from.y).saturating_abs();
                let flat = dy.saturating_mul(6) < dx;
                let close = |&y: &i32| y.saturating_sub(from.y).saturating_abs() < 10 * U;
                if flat && self.level.iter().any(close) {
                    count = count.saturating_add(8);
                }
            }
            None => {
                let apart = |p: Point| {
                    let past = |v: i32, low: i32, high: i32| {
                        i64::from(low.saturating_sub(v).max(v.saturating_sub(high)).max(0))
                    };
                    let (dx, dy) = (past(p.x, block.x0, block.x1), past(p.y, block.y0, block.y1));
                    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
                };
                let own = apart(self.own);
                if self.dots.iter().any(|&p| apart(p) < own) {
                    count = count.saturating_add(2);
                }
            }
        }
        count
    }
}
