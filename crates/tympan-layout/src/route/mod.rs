//! Edges: which way each one goes, and the segments, bends and arrowhead that draw it.
//!
//! # Ways
//!
//! An edge is routed in the grid of the nearest common container of its ends, between the two
//! boxes of that grid that are or hold them. Which ways there are follows from those two
//! areas alone, tried in this order:
//!
//! 1. **straight**, when they face each other (they share a row or a column);
//! 2. **one elbow**, when they are diagonal: the leg that leaves or enters at the box with more
//!    edges is the vertical one if that box is the source (a fork), the horizontal one
//!    otherwise (a join reads left to right and then down). The elbow that leaves a side free
//!    for another edge's straight line comes first;
//! 3. **a Z through the gap** between two neighbouring columns, then between two neighbouring
//!    rows.
//!
//! A way is taken when its lines meet no box, heading or other edge; the checker's own rules
//! are the test. When two edges are in each other's way, the later one in the file tries its
//! next way first. An edge with no way left is G012 and nothing is drawn.
//!
//! # Room
//!
//! A way says which gaps it needs and how many ports it puts on each side. Both are stated as
//! a [`crate::grid::Demand`], the figure is arranged again, and only then are the coordinates
//! fixed.
//!
//! # Phases
//!
//! Routing runs in ordered phases:
//! 1. [`ways`] and [`loops`] enumerate candidate shapes and self-loop corners from grid areas.
//! 2. [`plans`] builds per-edge routing plans, steers waypoints and advances blocked plans.
//! 3. [`room`] distributes ports along box sides and states gap and margin demands.
//! 4. [`straighten`] and [`nudge`] move those ports to where the lines run best.
//! 5. [`coords`] computes concrete polylines and segment rectangles for one arrangement.
//! 6. [`paint`] emits scene items, drawing operations, shared stems and edge labels.
//! 7. [`choose`] drives iterative way selection, conflict resolution, stem fallback and settling.
//! 8. [`refused`] builds diagnostics when an edge has no route, no place, or exceeds limits.

mod assign;
mod choose;
mod coords;
mod curve;
mod curve_label;
mod loops;
mod nudge;
mod paint;
mod plans;
mod refused;
mod room;
mod straighten;
mod types;
mod ways;

pub use types::ROUTING_LIMIT;

pub(crate) use choose::place;
pub(crate) use types::count;

#[cfg(test)]
mod tests {
    use tympan_model::figure::{Area, Lane, Side};
    use tympan_model::id::Name;

    use super::{coords, loops, types, ways};

    fn area(name: &str, column: usize, row: usize) -> Area {
        Area {
            name: Name::new(name).unwrap_or_else(|| panic!("valid name {name}")),
            column,
            row,
            columns: 1,
            rows: 1,
        }
    }

    #[test]
    fn ways_phase_prefers_straight_and_handles_diagonal_elbows() {
        let a = area("a", 0, 0);
        let b = area("b", 1, 0);
        assert_eq!(ways::facing(&a, &b), (Some(Side::E), None));
        let straight = ways::ways(&a, &b, false, &|_, _| 0);
        assert!(matches!(
            straight.first(),
            Some(types::Way {
                shape: types::Shape::Straight,
                leave: Side::E,
                enter: Side::W,
            })
        ));

        let c = area("c", 1, 1);
        assert_eq!(ways::facing(&a, &c), (Some(Side::E), Some(Side::S)));
        let diag = ways::ways(&a, &c, true, &|_, _| 0);
        assert!(matches!(
            diag.first(),
            Some(types::Way {
                shape: types::Shape::Elbow,
                ..
            })
        ));
        assert!(!ways::detour_ways(&a, &c).is_empty());
        assert!(!ways::lane_ways(&a, &b, Lane::Below).is_empty());
    }

    #[test]
    fn loops_phase_picks_corner_by_lane_hint() {
        let default = loops::loop_way(None);
        assert_eq!((default.leave, default.enter), (Side::N, Side::E));
        let below = loops::loop_way(Some(Lane::Below));
        assert_eq!((below.leave, below.enter), (Side::S, Side::E));
        let left = loops::loop_way(Some(Lane::Left));
        assert_eq!((left.leave, left.enter), (Side::N, Side::W));
        assert_ne!(loops::corner_key(default), loops::corner_key(below));
    }

    #[test]
    fn coords_phase_builds_axis_aligned_segment_rects() {
        let horiz = coords::segment((0, 10_240), (20_480, 10_240), 2_048, (false, false));
        assert_eq!((horiz.x0, horiz.x1), (0, 20_480));
        assert_eq!((horiz.y0, horiz.y1), (9_216, 11_264));

        let vert = coords::segment((10_240, 0), (10_240, 20_480), 2_048, (true, true));
        assert_eq!((vert.x0, vert.x1), (9_216, 11_264));
        assert_eq!((vert.y0, vert.y1), (-1_024, 21_504));
    }
}
