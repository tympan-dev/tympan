//! Hand offsets that are redundant or that a relation could replace.

use super::*;

/// Box centres `(cx, cy)` in sub-units from a placed scene.
pub(super) fn box_centres(placed: &Placed) -> BTreeMap<&Name, (i64, i64)> {
    placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .filter_map(|(item, what)| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            let cx = i64::from(item.rect.x0).saturating_add(i64::from(item.rect.x1)) >> 1;
            let cy = i64::from(item.rect.y0).saturating_add(i64::from(item.rect.y1)) >> 1;
            Some((name, (cx, cy)))
        })
        .collect()
}

/// W027: a hand `offset` that is redundant (removing it keeps the layout straight) or
/// replaceable by a symmetric `align_with` relation, with the rewrite as a tried fix.
pub(super) fn replaceable_offsets(
    figure: &Figure,
    placed: &Placed,
    tries: &mut Tries<'_>,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let before_centres = box_centres(placed);
    let before_off = off_middle(figure, placed);
    let before_routes = routes(placed);
    let is_off = |edge: usize| before_off.iter().any(|o| o.edge == edge);

    for decl in &figure.boxes {
        let Some(off) = &decl.offset else {
            continue;
        };
        if decl.align_with.is_some() {
            continue;
        }
        let name = &decl.name.value;
        let (ox, oy) = (off.value.x, off.value.y);
        let Some(&(bcx, bcy)) = before_centres.get(name) else {
            continue;
        };

        // 1. Check whether removing `offset` outright keeps the arrangement at least as good.
        if let Some(remove) = unassign(tries.source, &off.path, off.span) {
            let edits = vec![remove];
            if let Some(after) = tries.run(&edits) {
                let after_off = off_middle(figure, &after);
                let after_centres = box_centres(&after);
                let same_place = after_centres.get(name).is_some_and(|&(acx, acy)| {
                    acx.saturating_sub(bcx).saturating_abs() <= SEEN
                        && acy.saturating_sub(bcy).saturating_abs() <= SEEN
                });
                let kept_straight = kept_straight_incident(
                    figure,
                    name,
                    (ox != 0, oy != 0),
                    &before_centres,
                    &before_routes,
                    &routes(&after),
                    &is_off,
                    &after_off,
                );
                let redundant = (ox == 0 && oy == 0) || same_place || kept_straight;
                if redundant
                    && routes_no_worse(placed, &after)
                    && after_off.len() <= before_off.len()
                {
                    let item = ItemRef::Box(name.clone());
                    let mut diagnostic = Diagnostic::new(
                        Code::W027,
                        format!(
                            "The offset on box '{}' is redundant: removing it leaves the \
                             arrangement as straight.",
                            name.as_str()
                        ),
                    );
                    diagnostic
                        .subjects
                        .push(figure.subject(Some(&item), &off.path, off.span));
                    diagnostic.fixes.push(Fix::tried(
                        format!("Remove offset on box '{}'", name.as_str()),
                        edits,
                        0,
                        Some(canvas_of(&after)),
                    ));
                    found.push(diagnostic);
                    continue;
                }
            }
        }

        // 2. Otherwise check whether `offset` aligns this box's centre with another box and can
        //    be replaced by a symmetric `align_with`.
        let aligned_partner = |want_x: bool| -> Option<&Name> {
            let target = if want_x { bcx } else { bcy };
            let matches = |other: &Name| {
                let other_nudged = figure
                    .box_named(other)
                    .and_then(|b| b.offset.as_ref())
                    .is_some_and(|o| {
                        if want_x {
                            o.value.x != 0
                        } else {
                            o.value.y != 0
                        }
                    });
                other != name
                    && !other_nudged
                    && before_centres.get(other).is_some_and(|&(ocx, ocy)| {
                        let coord = if want_x { ocx } else { ocy };
                        coord.saturating_sub(target).saturating_abs() <= SEEN
                    })
            };
            // Prefer a box directly joined by an edge.
            figure
                .edges
                .iter()
                .filter_map(|e| {
                    if &e.from.value == name {
                        Some(&e.to.value)
                    } else if &e.to.value == name {
                        Some(&e.from.value)
                    } else {
                        None
                    }
                })
                .find(|other| matches(other))
                .or_else(|| {
                    figure
                        .boxes
                        .iter()
                        .map(|b| &b.name.value)
                        .find(|other| matches(other))
                })
        };
        let x_target = (ox != 0).then(|| aligned_partner(true)).flatten();
        let y_target = (oy != 0).then(|| aligned_partner(false)).flatten();
        if (ox != 0 && x_target.is_none()) || (oy != 0 && y_target.is_none()) {
            continue;
        }
        if x_target.is_none() && y_target.is_none() {
            continue;
        }
        let Some((what, edits)) = align_with_edits(tries.source, decl, x_target, y_target) else {
            continue;
        };
        let Some(after) = tries.run(&edits) else {
            continue;
        };
        let after_off = off_middle(figure, &after);
        if routes_no_worse(placed, &after) && after_off.len() <= before_off.len() {
            let item = ItemRef::Box(name.clone());
            let mut diagnostic = Diagnostic::new(
                Code::W027,
                format!(
                    "The offset on box '{}' can be replaced by {what}, which stays aligned as \
                     labels change.",
                    name.as_str()
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(Some(&item), &off.path, off.span));
            diagnostic.fixes.push(Fix::tried(
                format!("Replace offset with {what} on box '{}'", name.as_str()),
                edits,
                0,
                Some(canvas_of(&after)),
            ));
            found.push(diagnostic);
        }
    }
    found
}

/// Whether `name` had a straight, centred incident edge along the nudged axis before that is
/// still straight and centred after removing `offset`.
#[expect(
    clippy::too_many_arguments,
    reason = "compares incident straightness and centring before and after removing offset"
)]
pub(super) fn kept_straight_incident(
    figure: &Figure,
    name: &Name,
    (moved_x, moved_y): (bool, bool),
    before_centres: &BTreeMap<&Name, (i64, i64)>,
    before: &[(usize, Vec<[Units; 2]>)],
    after: &[(usize, Vec<[Units; 2]>)],
    before_is_off: &dyn Fn(usize) -> bool,
    after_off: &[Off],
) -> bool {
    before.iter().any(|(edge_idx, pts)| {
        let Some(edge) = figure.edges.get(*edge_idx) else {
            return false;
        };
        if &edge.from.value != name && &edge.to.value != name {
            return false;
        }
        let [[_, y0], [_, y1]] = pts.as_slice() else {
            return false;
        };
        let level = y0 == y1;
        let matches_axis = (level && moved_y) || (!level && moved_x);
        if !matches_axis || before_is_off(*edge_idx) {
            return false;
        }
        let centred_before = before_centres
            .get(&edge.from.value)
            .zip(before_centres.get(&edge.to.value))
            .is_some_and(|(&(fx, fy), &(tx, ty))| {
                let diff = if level {
                    fy.saturating_sub(ty).saturating_abs()
                } else {
                    fx.saturating_sub(tx).saturating_abs()
                };
                diff <= SEEN
            });
        if !centred_before {
            return false;
        }
        let still_straight = after
            .iter()
            .find(|(idx, _)| idx == edge_idx)
            .is_some_and(|(_, p)| p.len() == 2);
        still_straight && after_off.iter().all(|o| o.edge != *edge_idx)
    })
}

/// Whether no edge of `after` bends more than it did and nothing crosses more.
pub(super) fn routes_no_worse(before: &Placed, after: &Placed) -> bool {
    let (was, is) = (bends(before), bends(after));
    is.len() == was.len()
        && is
            .iter()
            .zip(&was)
            .all(|(&(n, now), &(m, had))| n == m && now <= had)
        && crossed(after).len() <= crossed(before).len()
}
