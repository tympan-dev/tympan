//! W036 (`label-sides`): "Label sides" ([reading rules RFC]).
//!
//! Labels of straight level (horizontal) edges in one row sit on different sides (some above,
//! some below) of their lines. Reciprocal / parallel horizontal edges sharing the same two boxes
//! are excluded because their labels intentionally sit on opposite outer sides.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::pipeline::routes;
use crate::route_facts;

/// Which side of a horizontal line its middle label sits on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LabelSide {
    Above,
    Below,
}

/// One straight horizontal labelled edge with its vertical row band.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct LevelLabel {
    edge: usize,
    band_y0: i32,
    band_y1: i32,
    side: LabelSide,
}

/// One row disagreement: `(first_above_edge, first_below_edge, above_count, below_count)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct RowConflict {
    above_edge: usize,
    below_edge: usize,
    above: usize,
    below: usize,
}

/// Pure integer evaluation: groups level labelled edges into overlapping vertical bands and
/// reports each band that has labels both above and below their lines.
fn evaluate_rows(entries: &[LevelLabel]) -> Vec<RowConflict> {
    if entries.len() < 2 {
        return Vec::new();
    }
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| (e.band_y0, e.band_y1, e.edge));

    let mut bands: Vec<(i32, i32, Vec<LevelLabel>)> = Vec::new();
    for entry in sorted {
        if let Some(last) = bands.last_mut()
            && entry.band_y0 < last.1
        {
            last.0 = last.0.min(entry.band_y0);
            last.1 = last.1.max(entry.band_y1);
            last.2.push(entry);
        } else {
            bands.push((entry.band_y0, entry.band_y1, vec![entry]));
        }
    }

    let mut conflicts = Vec::new();
    for (_, _, mut members) in bands {
        members.sort_by_key(|e| e.edge);
        let mut first_above = None;
        let mut first_below = None;
        let mut above = 0_usize;
        let mut below = 0_usize;
        for m in members {
            match m.side {
                LabelSide::Above => {
                    above = above.saturating_add(1);
                    if first_above.is_none() {
                        first_above = Some(m.edge);
                    }
                }
                LabelSide::Below => {
                    below = below.saturating_add(1);
                    if first_below.is_none() {
                        first_below = Some(m.edge);
                    }
                }
            }
        }
        if let (Some(above_edge), Some(below_edge)) = (first_above, first_below) {
            conflicts.push(RowConflict {
                above_edge,
                below_edge,
                above,
                below,
            });
        }
    }
    conflicts
}

fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W036: rows whose straight level edges place labels on opposite sides of their lines.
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

    let mut label_rects: BTreeMap<usize, Rect> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if item.role == Role::Label
            && let ItemRef::EdgeLabel(edge_idx) = what
        {
            label_rects
                .entry(*edge_idx)
                .and_modify(|r| *r = union(*r, item.rect))
                .or_insert(item.rect);
        }
    }
    if label_rects.len() < 2 {
        return Vec::new();
    }

    // Collect straight horizontal edges and count parallel/reciprocal pairs between the same boxes.
    let mut level_edges = Vec::new();
    let mut pair_counts: BTreeMap<(&Name, &Name), usize> = BTreeMap::new();
    for (edge_idx, points) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        if decl.from.value == decl.to.value {
            continue;
        }
        let corners = route_facts::collapse_legs(&points);
        let [a, b] = corners.as_slice() else {
            continue;
        };
        if a[1] != b[1] {
            continue;
        }
        let pair = if decl.from.value <= decl.to.value {
            (&decl.from.value, &decl.to.value)
        } else {
            (&decl.to.value, &decl.from.value)
        };
        let count = pair_counts.entry(pair).or_default();
        *count = count.saturating_add(1);
        level_edges.push((edge_idx, a[1].0, decl, pair));
    }

    let mut by_parent: BTreeMap<Option<&Name>, Vec<LevelLabel>> = BTreeMap::new();
    for (edge_idx, line_y, decl, pair) in level_edges {
        // Reciprocal / parallel horizontal edges between the same two boxes place labels on
        // opposite outer sides by design.
        if pair_counts.get(&pair).copied().unwrap_or(0) > 1 {
            continue;
        }
        let Some(&label_rect) = label_rects.get(&edge_idx) else {
            continue;
        };
        let (Some(&from_rect), Some(&to_rect)) = (
            box_rects.get(&decl.from.value),
            box_rects.get(&decl.to.value),
        ) else {
            continue;
        };
        let label_mid2 = i64::from(label_rect.y0).saturating_add(i64::from(label_rect.y1));
        let line_y2 = i64::from(line_y).saturating_mul(2);
        let side = match label_mid2.cmp(&line_y2) {
            std::cmp::Ordering::Less => LabelSide::Above,
            std::cmp::Ordering::Greater => LabelSide::Below,
            std::cmp::Ordering::Equal => continue,
        };
        let parent = figure.parent_of(&decl.from.value);
        let parent_key = if parent == figure.parent_of(&decl.to.value) {
            parent
        } else {
            None
        };
        by_parent.entry(parent_key).or_default().push(LevelLabel {
            edge: edge_idx,
            band_y0: from_rect.y0.min(to_rect.y0),
            band_y1: from_rect.y1.max(to_rect.y1),
            side,
        });
    }

    let mut found = Vec::new();
    for entries in by_parent.values() {
        for conflict in evaluate_rows(entries) {
            let (Some(decl_a), Some(decl_b)) = (
                figure.edges.get(conflict.above_edge),
                figure.edges.get(conflict.below_edge),
            ) else {
                continue;
            };
            let item_a = ItemRef::Edge(conflict.above_edge);
            let item_b = ItemRef::Edge(conflict.below_edge);
            let id_a = figure.report_id(&item_a);
            let id_b = figure.report_id(&item_b);
            let flipped = conflict.above.min(conflict.below);
            let mut diagnostic = Diagnostic::new(
                Code::W036,
                format!(
                    "Level lines in one row place labels on different sides ('{id_a}' above, \
                     '{id_b}' below; {flipped} flipped, limit 0). No cure was found."
                ),
            );
            diagnostic.subjects.push(figure.subject(
                Some(&item_a),
                &figure.edge_path(conflict.above_edge),
                decl_a.span,
            ));
            diagnostic.subjects.push(figure.subject(
                Some(&item_b),
                &figure.edge_path(conflict.below_edge),
                decl_b.span,
            ));
            diagnostic.measurements.set("flipped", to_units(flipped));
            diagnostic.measurements.set("limit", Units(0));
            diagnostic
                .measurements
                .set("above", to_units(conflict.above));
            diagnostic
                .measurements
                .set("below", to_units(conflict.below));
            found.push(diagnostic);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent graph-connected-components oracle for overlapping Y intervals.
    fn oracle(entries: &[LevelLabel]) -> Vec<RowConflict> {
        let n = entries.len();
        if n < 2 {
            return Vec::new();
        }
        let mut visited = vec![false; n];
        let mut comps: Vec<(i32, Vec<LevelLabel>)> = Vec::new();
        for start in 0..n {
            if visited[start] {
                continue;
            }
            let mut stack = vec![start];
            visited[start] = true;
            let mut comp = Vec::new();
            while let Some(u) = stack.pop() {
                comp.push(entries[u]);
                for v in 0..n {
                    if !visited[v]
                        && entries[u].band_y0 < entries[v].band_y1
                        && entries[v].band_y0 < entries[u].band_y1
                    {
                        visited[v] = true;
                        stack.push(v);
                    }
                }
            }
            let min_y0 = comp.iter().map(|e| e.band_y0).min().unwrap();
            comps.push((min_y0, comp));
        }
        comps.sort_by_key(|(y0, _)| *y0);
        let mut out = Vec::new();
        for (_, mut comp) in comps {
            comp.sort_by_key(|e| e.edge);
            let aboves: Vec<usize> = comp
                .iter()
                .filter(|e| e.side == LabelSide::Above)
                .map(|e| e.edge)
                .collect();
            let belows: Vec<usize> = comp
                .iter()
                .filter(|e| e.side == LabelSide::Below)
                .map(|e| e.edge)
                .collect();
            if let (Some(&a), Some(&b)) = (aboves.first(), belows.first()) {
                out.push(RowConflict {
                    above_edge: a,
                    below_edge: b,
                    above: aboves.len(),
                    below: belows.len(),
                });
            }
        }
        out
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_rows() {
        let mut seed: u64 = 0x1abe_0036_feed_beef;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i32::try_from((seed >> 33) % 100).unwrap_or(0)
        };
        for _ in 0..2000 {
            let count = usize::try_from(next() % 7).unwrap_or(0);
            let entries: Vec<LevelLabel> = (0..count)
                .map(|edge| {
                    let y0 = (next() % 5) * 40 * 1024;
                    let y1 = y0 + (20 + (next() % 25)) * 1024;
                    let side = if next() % 2 == 0 {
                        LabelSide::Above
                    } else {
                        LabelSide::Below
                    };
                    LevelLabel {
                        edge,
                        band_y0: y0,
                        band_y1: y1,
                        side,
                    }
                })
                .collect();
            assert_eq!(evaluate_rows(&entries), oracle(&entries), "{entries:?}");
        }
    }
}
