//! Hand offsets that are redundant or that a relation could replace.

use super::*;
use tympan_model::figure::BoxDecl;
use tympan_model::geom::Point;
use tympan_model::span::Located;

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

/// The arrangement as it stands, to hold each edit of an offset against.
struct Standing<'a> {
    figure: &'a Figure,
    placed: &'a Placed,
    centres: BTreeMap<&'a Name, (i64, i64)>,
    off: Vec<Off>,
    routes: Vec<(usize, Vec<[Units; 2]>)>,
}

/// One box's hand `offset`, and where the box stands with it.
struct Nudged<'a> {
    decl: &'a BoxDecl,
    off: &'a Located<Point>,
    centre: (i64, i64),
}

/// W027: a hand `offset` that is redundant (removing it keeps the layout straight) or
/// replaceable by a symmetric `align_with` relation, with the rewrite as a tried fix.
pub(super) fn replaceable_offsets(
    figure: &Figure,
    placed: &Placed,
    tries: &mut Tries<'_>,
) -> Vec<Diagnostic> {
    let standing = Standing {
        figure,
        placed,
        centres: box_centres(placed),
        off: off_middle(figure, placed),
        routes: routes(placed),
    };
    let mut found = Vec::new();
    for decl in &figure.boxes {
        let Some(off) = &decl.geometry.offset else {
            continue;
        };
        if decl.geometry.align_with.is_some() {
            continue;
        }
        let Some(&centre) = standing.centres.get(&decl.name.value) else {
            continue;
        };
        let nudged = Nudged { decl, off, centre };
        // Removing the offset outright is the simpler cure; a relation comes after it.
        found.extend(
            standing
                .redundant(&nudged, tries)
                .or_else(|| standing.replaceable(&nudged, tries)),
        );
    }
    found
}

impl<'a> Standing<'a> {
    /// Whether removing `offset` outright keeps the arrangement at least as good.
    fn redundant(&self, nudged: &Nudged, tries: &mut Tries<'_>) -> Option<Diagnostic> {
        let &Nudged { decl, off, centre } = nudged;
        let name = &decl.name.value;
        let edits = vec![unassign(tries.source, &off.path, off.span)?];
        let after = tries.run(&edits)?;
        let after_off = off_middle(self.figure, &after);
        let same_place = box_centres(&after).get(name).is_some_and(|&(x, y)| {
            x.saturating_sub(centre.0).saturating_abs() <= SEEN
                && y.saturating_sub(centre.1).saturating_abs() <= SEEN
        });
        let (ox, oy) = (off.value.x, off.value.y);
        let moved = (ox != 0, oy != 0);
        let kept_straight = self.kept_straight_incident(name, moved, &routes(&after), &after_off);
        let redundant = (ox == 0 && oy == 0) || same_place || kept_straight;
        if !(redundant && self.no_worse(&after, &after_off)) {
            return None;
        }
        let message = format!(
            "The offset on box '{}' is redundant: removing it leaves the arrangement as \
             straight.",
            name.as_str()
        );
        let title = format!("Remove offset on box '{}'", name.as_str());
        Some(self.warning(
            nudged,
            message,
            Fix::tried(title, edits, 0, Some(canvas_of(&after))),
        ))
    }

    /// Whether `offset` aligns this box's centre with another box and can be replaced by a
    /// symmetric `align_with`.
    fn replaceable(&self, nudged: &Nudged, tries: &mut Tries<'_>) -> Option<Diagnostic> {
        let &Nudged { decl, off, .. } = nudged;
        let name = &decl.name.value;
        let (ox, oy) = (off.value.x, off.value.y);
        let x_target = (ox != 0).then(|| self.partner(nudged, true)).flatten();
        let y_target = (oy != 0).then(|| self.partner(nudged, false)).flatten();
        if (ox != 0 && x_target.is_none()) || (oy != 0 && y_target.is_none()) {
            return None;
        }
        if x_target.is_none() && y_target.is_none() {
            return None;
        }
        let (what, edits) = align_with_edits(tries.source, decl, x_target, y_target)?;
        let after = tries.run(&edits)?;
        if !self.no_worse(&after, &off_middle(self.figure, &after)) {
            return None;
        }
        let message = format!(
            "The offset on box '{}' can be replaced by {what}, which stays aligned as labels \
             change.",
            name.as_str()
        );
        let title = format!("Replace offset with {what} on box '{}'", name.as_str());
        Some(self.warning(
            nudged,
            message,
            Fix::tried(title, edits, 0, Some(canvas_of(&after))),
        ))
    }

    /// Another box, not nudged along that axis, whose centre the nudged one is on.
    fn partner(&self, nudged: &Nudged, want_x: bool) -> Option<&'a Name> {
        let figure = self.figure;
        let name = &nudged.decl.name.value;
        let target = if want_x {
            nudged.centre.0
        } else {
            nudged.centre.1
        };
        let matches = |other: &Name| {
            let other_nudged = figure
                .box_named(other)
                .and_then(|b| b.geometry.offset.as_ref())
                .is_some_and(|o| {
                    if want_x {
                        o.value.x != 0
                    } else {
                        o.value.y != 0
                    }
                });
            other != name
                && !other_nudged
                && self.centres.get(other).is_some_and(|&(ocx, ocy)| {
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
    }

    /// Whether no line bends, crosses or misses a middle more than it did.
    fn no_worse(&self, after: &Placed, after_off: &[Off]) -> bool {
        routes_no_worse(self.placed, after) && after_off.len() <= self.off.len()
    }

    /// W027 on the nudged box's `offset`, with its fix.
    fn warning(&self, nudged: &Nudged, message: String, fix: Fix) -> Diagnostic {
        let item = ItemRef::Box(nudged.decl.name.value.clone());
        let mut diagnostic = Diagnostic::new(Code::W027, message);
        let subject = self
            .figure
            .subject(Some(&item), &nudged.off.path, nudged.off.span);
        diagnostic.subjects.push(subject);
        diagnostic.fixes.push(fix);
        diagnostic
    }

    /// Whether `name` had a straight, centred incident edge along the nudged axis before that
    /// is still straight and centred after removing `offset`.
    fn kept_straight_incident(
        &self,
        name: &Name,
        (moved_x, moved_y): (bool, bool),
        after: &[(usize, Vec<[Units; 2]>)],
        after_off: &[Off],
    ) -> bool {
        self.routes.iter().any(|(edge_idx, pts)| {
            let Some(edge) = self.figure.edges.get(*edge_idx) else {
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
            if !matches_axis || self.off.iter().any(|o| o.edge == *edge_idx) {
                return false;
            }
            let centred_before = self
                .centres
                .get(&edge.from.value)
                .zip(self.centres.get(&edge.to.value))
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
