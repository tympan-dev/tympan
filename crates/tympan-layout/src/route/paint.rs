//! Scene item emission, route/head/stem drawing and edge label placement.
//!
//! - **Inputs:** box scene output [`Out`], box index map, routed [`Plan`]s and their [`Geometry`].
//! - **Outputs:** kernel [`Edge`] records, route/head/bend [`Op`]s, painted shared stems, placed
//!   edge/end labels and canvas growth / shift amounts.
//! - **Preconditions:** [`super::coords::geometry`] has computed concrete polylines and label
//!   homes for the settled [`Arrangement`].
//!
//! [`Op`]: tympan_model::drawing::Op
//! [`Arrangement`]: crate::place::Arrangement

mod canvas;
mod heads;
mod labels;
mod line;
mod stems;

use std::collections::BTreeMap;

use tympan_kernel::Edge;
use tympan_model::geom::Point;
use tympan_model::id::Name;
use tympan_model::kit::Rgb8;

use crate::block::to_i32;
use crate::scene::Out;

use super::types::{Geometry, Plan};

use line::{Drawn, Line};
use stems::{Branch, Ported, one_line, paint_stems};

pub(super) use canvas::short_of_room;
pub(super) use labels::label;

fn point(p: (i64, i64)) -> Point {
    Point {
        x: to_i32(p.0),
        y: to_i32(p.1),
    }
}

/// Appends the items and drawing of every route, and returns `(edges, edge_plans)` where
/// `edge_plans[e]` is the index in `plans` corresponding to `edges[e]`.
pub(super) fn draw(
    out: &mut Out,
    indexes: &BTreeMap<&Name, usize>,
    plans: &[Plan<'_>],
    geometry: &Geometry,
    stem: Rgb8,
) -> (Vec<Edge>, Vec<usize>) {
    let mut edges = Vec::new();
    let mut edge_plans = Vec::new();
    let mut ported = Vec::new();
    let mut branches = Vec::new();
    for (plan_idx, (plan, points)) in plans.iter().zip(&geometry.points).enumerate() {
        let (Some(points), Some(way)) = (points, plan.way()) else {
            continue;
        };
        let (Some(&from), Some(&to)) = (
            indexes.get(&plan.decl.from.value),
            indexes.get(&plan.decl.to.value),
        ) else {
            continue;
        };
        let line = Line {
            plan,
            way,
            points,
            from,
            to,
        };
        if line.draw_free(out) {
            continue;
        }
        let Drawn {
            first,
            op,
            points: drawn,
        } = line.draw_routed(out, edges.len());
        if let Some(trunk) = &plan.trunk {
            let ends = [&plan.decl.from.value, &plan.decl.to.value];
            branches.push(Branch {
                trunk,
                ends,
                op,
                color: plan.color.line,
                radius: plan.pen.radius,
                points: drawn,
            });
            ported.push(Ported {
                edge: edges.len(),
                trunk,
                ends,
                ports: [points.first().copied(), points.last().copied()],
            });
        }
        edges.push(Edge {
            from,
            to,
            first,
            count: points.len().saturating_sub(1),
            trunk: None,
        });
        edge_plans.push(plan_idx);
    }
    for (edge, trunk) in one_line(&ported) {
        if let Some(edge) = edges.get_mut(edge) {
            edge.trunk = Some(trunk);
        }
    }
    paint_stems(&mut out.ops, &branches, stem);
    (edges, edge_plans)
}
