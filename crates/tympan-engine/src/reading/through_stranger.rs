//! W031 (`through-a-stranger`): "Through a stranger" ([reading rules RFC]).
//!
//! A route segment passes strictly inside a container box that holds neither endpoint of its edge
//! (excluding the endpoints themselves and all ancestors of either endpoint).
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::pipeline::routes;
use crate::route_facts;

/// Whether the orthogonal segment `(a, b)` passes strictly inside `rect`.
fn segment_enters_rect(a: [Units; 2], b: [Units; 2], rect: Rect) -> bool {
    let [Units(ax), Units(ay)] = a;
    let [Units(bx), Units(by)] = b;
    if ay == by {
        let lo = ax.min(bx);
        let hi = ax.max(bx);
        rect.y0 < ay && ay < rect.y1 && lo < rect.x1 && rect.x0 < hi
    } else if ax == bx {
        let lo = ay.min(by);
        let hi = ay.max(by);
        rect.x0 < ax && ax < rect.x1 && lo < rect.y1 && rect.y0 < hi
    } else {
        false
    }
}

/// Indices into `containers` that `corners` passes strictly inside, skipping any container in
/// `allowed`.
fn crossed_strangers(
    corners: &[[Units; 2]],
    containers: &[(usize, Rect)],
    allowed: &BTreeSet<usize>,
) -> Vec<usize> {
    let mut hit = Vec::new();
    for &(container_id, rect) in containers {
        if allowed.contains(&container_id) {
            continue;
        }
        let enters = corners
            .windows(2)
            .any(|seg| matches!(seg, [a, b] if segment_enters_rect(*a, *b, rect)));
        if enters {
            hit.push(container_id);
        }
    }
    hit
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W031: every edge whose route passes through a container that holds neither of its ends.
pub(crate) fn findings(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
        return Vec::new();
    }

    let mut box_rects: BTreeMap<&Name, Rect> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if item.role == Role::Box
            && let ItemRef::Box(name) = what
        {
            box_rects.insert(name, item.rect);
        }
    }
    let box_index: BTreeMap<&Name, usize> = figure
        .boxes
        .iter()
        .enumerate()
        .map(|(i, decl)| (&decl.name.value, i))
        .collect();

    let containers: Vec<(usize, Rect)> = figure
        .boxes
        .iter()
        .enumerate()
        .filter(|(_, decl)| decl.inside.container.is_some())
        .filter_map(|(i, decl)| Some((i, *box_rects.get(&decl.name.value)?)))
        .collect();
    if containers.is_empty() {
        return Vec::new();
    }

    let ancestors = |start: &Name| {
        let mut set = BTreeSet::new();
        let mut cursor = Some(start);
        let mut steps = 0_usize;
        while let Some(name) = cursor {
            if let Some(&idx) = box_index.get(name) {
                set.insert(idx);
            }
            steps = steps.saturating_add(1);
            if steps > figure.boxes.len() {
                break;
            }
            cursor = figure.parent_of(name);
        }
        set
    };

    let mut found = Vec::new();
    for (edge_idx, points) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        let mut allowed = ancestors(&decl.from.value);
        allowed.extend(ancestors(&decl.to.value));
        let corners = route_facts::collapse_legs(&points);
        let strangers = crossed_strangers(&corners, &containers, &allowed);
        if strangers.is_empty() {
            continue;
        }

        let item = ItemRef::Edge(edge_idx);
        let edge_id = figure.report_id(&item);
        let names: Vec<String> = strangers
            .iter()
            .filter_map(|&idx| Some(format!("'{}'", figure.boxes.get(idx)?.name.value.as_str())))
            .collect();
        let count = strangers.len();
        let noun = if count == 1 {
            "container"
        } else {
            "containers"
        };
        let mut diagnostic = Diagnostic::new(
            Code::W031,
            format!(
                "'{edge_id}' passes through stranger {noun} {} ({count} {noun}, limit 0). No \
                 cure was found.",
                names.join(", "),
            ),
        );
        diagnostic.subjects.push(figure.subject(
            Some(&item),
            &figure.edge_path(edge_idx),
            decl.span,
        ));
        diagnostic.measurements.set("containers", to_units(count));
        diagnostic.measurements.set("limit", Units(0));
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent integer grid-sampling oracle on unit-grid coordinates: checks whether any
    /// half-unit midpoint along an orthogonal segment lies strictly inside a rectangle.
    fn oracle(
        corners: &[[Units; 2]],
        containers: &[(usize, Rect)],
        allowed: &BTreeSet<usize>,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        for &(id, rect) in containers {
            if allowed.contains(&id) {
                continue;
            }
            let mut hit = false;
            for seg in corners.windows(2) {
                let [a, b] = *seg else { continue };
                let (ax, ay) = (a[0].0 / 1024, a[1].0 / 1024);
                let (bx, by) = (b[0].0 / 1024, b[1].0 / 1024);
                let (rx0, ry0, rx1, ry1) = (
                    rect.x0 / 1024,
                    rect.y0 / 1024,
                    rect.x1 / 1024,
                    rect.y1 / 1024,
                );
                if ay == by {
                    for x in ax.min(bx)..ax.max(bx) {
                        // Sample at (x + 0.5, ay) in doubled coordinates: (2*x + 1, 2*ay).
                        if 2 * rx0 < 2 * x + 1
                            && 2 * x + 1 < 2 * rx1
                            && 2 * ry0 < 2 * ay
                            && 2 * ay < 2 * ry1
                        {
                            hit = true;
                            break;
                        }
                    }
                } else if ax == bx {
                    for y in ay.min(by)..ay.max(by) {
                        if 2 * rx0 < 2 * ax
                            && 2 * ax < 2 * rx1
                            && 2 * ry0 < 2 * y + 1
                            && 2 * y + 1 < 2 * ry1
                        {
                            hit = true;
                            break;
                        }
                    }
                }
                if hit {
                    break;
                }
            }
            if hit {
                out.push(id);
            }
        }
        out
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_scenes() {
        let mut seed: u64 = 0x572a_0031_c0de_f00d;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i32::try_from((seed >> 33) % 14).unwrap_or(0)
        };
        for _ in 0..2000 {
            let mut corners = vec![[Units(next() * 1024), Units(next() * 1024)]];
            let legs = usize::try_from(1 + (next() % 4)).unwrap_or(1);
            for step in 0..legs {
                let prev = *corners.last().unwrap();
                let next_pt = if step % 2 == 0 {
                    [Units(next() * 1024), prev[1]]
                } else {
                    [prev[0], Units(next() * 1024)]
                };
                corners.push(next_pt);
            }
            let c_count = usize::try_from(1 + (next() % 4)).unwrap_or(1);
            let mut containers = Vec::with_capacity(c_count);
            let mut allowed = BTreeSet::new();
            for id in 0..c_count {
                let x0 = next() * 1024;
                let y0 = next() * 1024;
                let w = (1 + (next() % 5)) * 1024;
                let h = (1 + (next() % 5)) * 1024;
                containers.push((
                    id,
                    Rect {
                        x0,
                        y0,
                        x1: x0 + w,
                        y1: y0 + h,
                    },
                ));
                if next() % 4 == 0 {
                    allowed.insert(id);
                }
            }
            assert_eq!(
                crossed_strangers(&corners, &containers, &allowed),
                oracle(&corners, &containers, &allowed),
                "{corners:?} vs {containers:?}"
            );
        }
    }
}
