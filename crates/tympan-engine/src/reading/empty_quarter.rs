//! W038 (`empty-quarter`): "An empty quarter" ([reading rules RFC]).
//!
//! For a diagram with at least 4 leaf non-`text` boxes, one or more quadrants of the diagram's
//! box bounding box contains no leaf box.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock; measured only.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;
use tympan_model::span::Span;

/// Minimum leaf boxes required before checking for an empty quarter.
const MIN_BOXES: usize = 4;

/// Pure integer evaluation: returns `[nw_empty, ne_empty, sw_empty, se_empty]`.
///
/// Only evaluates 2D quadrants when boxes have genuine 2D spread (both a horizontally separated
/// pair and a vertically separated pair), preventing 1-row pipelines with one tall card from
/// triggering false positives (#424). A ±5% central band counts boxes straddling the midline.
fn evaluate_quarters(rects: &[Rect]) -> [bool; 4] {
    if rects.len() < MIN_BOXES {
        return [false; 4];
    }
    let mut bx0 = i32::MAX;
    let mut by0 = i32::MAX;
    let mut bx1 = i32::MIN;
    let mut by1 = i32::MIN;
    for r in rects {
        bx0 = bx0.min(r.x0);
        by0 = by0.min(r.y0);
        bx1 = bx1.max(r.x1);
        by1 = by1.max(r.y1);
    }
    if bx1 <= bx0 || by1 <= by0 {
        return [false; 4];
    }
    // Require genuine 2D intent: at least two boxes separated horizontally AND two vertically.
    let mut two_cols = false;
    let mut two_rows = false;
    for a in rects {
        for b in rects {
            if a.x1 <= b.x0 {
                two_cols = true;
            }
            if a.y1 <= b.y0 {
                two_rows = true;
            }
        }
    }
    if !two_cols || !two_rows {
        return [false; 4];
    }
    let mx2 = i64::from(bx0).saturating_add(i64::from(bx1));
    let my2 = i64::from(by0).saturating_add(i64::from(by1));
    // ±5% of total span in doubled coordinates is `span / 10`.
    let tol_x = i64::from(bx1).saturating_sub(i64::from(bx0)) / 10;
    let tol_y = i64::from(by1).saturating_sub(i64::from(by0)) / 10;
    let mut occupied = [false; 4];
    for r in rects {
        let rx0 = i64::from(r.x0).saturating_mul(2);
        let ry0 = i64::from(r.y0).saturating_mul(2);
        let rx1 = i64::from(r.x1).saturating_mul(2);
        let ry1 = i64::from(r.y1).saturating_mul(2);
        if rx0 < mx2.saturating_add(tol_x) && ry0 < my2.saturating_add(tol_y) {
            occupied[0] = true;
        }
        if rx1 > mx2.saturating_sub(tol_x) && ry0 < my2.saturating_add(tol_y) {
            occupied[1] = true;
        }
        if rx0 < mx2.saturating_add(tol_x) && ry1 > my2.saturating_sub(tol_y) {
            occupied[2] = true;
        }
        if rx1 > mx2.saturating_sub(tol_x) && ry1 > my2.saturating_sub(tol_y) {
            occupied[3] = true;
        }
    }
    [!occupied[0], !occupied[1], !occupied[2], !occupied[3]]
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W038: empty quadrant(s) of the diagram's leaf-box bounding box (for figures with >= 4 boxes).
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

    let mut leaf_rects: Vec<Rect> = figure
        .boxes
        .iter()
        .filter(|decl| decl.inside.container.is_none() && !decl.asks_words())
        .filter_map(|decl| box_rects.get(&decl.name.value).copied())
        .collect();
    // Include placed legend entries in occupied visual mass (#424).
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if matches!(what, ItemRef::Key(..)) {
            leaf_rects.push(item.rect);
        }
    }

    let empty = evaluate_quarters(&leaf_rects);
    let count = empty.iter().filter(|&&e| e).count();
    if count == 0 {
        return Vec::new();
    }

    let names = ["top-left", "top-right", "bottom-left", "bottom-right"];
    let empty_names: Vec<&str> = names
        .iter()
        .zip(empty)
        .filter_map(|(&label, is_empty)| is_empty.then_some(label))
        .collect();
    let noun = if count == 1 { "quarter" } else { "quarters" };
    let verb = if count == 1 { "holds" } else { "hold" };
    let mut diagnostic = Diagnostic::new(
        Code::W038,
        format!(
            "The {} {noun} of the diagram {verb} no boxes ({count} empty {noun}, limit 0). No \
             cure was found.",
            empty_names.join(" and "),
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, "figure", Span::default()));
    diagnostic
        .measurements
        .set("empty_quarters", to_units(count));
    diagnostic.measurements.set("limit", Units(0));
    vec![diagnostic]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent rectangle-intersection oracle in doubled coordinates.
    fn oracle(rects: &[Rect]) -> [bool; 4] {
        if rects.len() < 4 {
            return [false; 4];
        }
        let x0 = i64::from(rects.iter().map(|r| r.x0).min().unwrap()) * 2;
        let y0 = i64::from(rects.iter().map(|r| r.y0).min().unwrap()) * 2;
        let x1 = i64::from(rects.iter().map(|r| r.x1).max().unwrap()) * 2;
        let y1 = i64::from(rects.iter().map(|r| r.y1).max().unwrap()) * 2;
        if x1 <= x0 || y1 <= y0 {
            return [false; 4];
        }
        let two_cols = rects.iter().any(|a| rects.iter().any(|b| a.x1 <= b.x0));
        let two_rows = rects.iter().any(|a| rects.iter().any(|b| a.y1 <= b.y0));
        if !two_cols || !two_rows {
            return [false; 4];
        }
        let mx = (x0 + x1) / 2;
        let my = (y0 + y1) / 2;
        let tx = (x1 - x0) / 20;
        let ty = (y1 - y0) / 20;
        let quads = [
            (x0, y0, mx + tx, my + ty),
            (mx - tx, y0, x1, my + ty),
            (x0, my - ty, mx + tx, y1),
            (mx - tx, my - ty, x1, y1),
        ];
        let mut out = [false; 4];
        for (i, &(qx0, qy0, qx1, qy1)) in quads.iter().enumerate() {
            let hit = rects.iter().any(|r| {
                let rx0 = i64::from(r.x0) * 2;
                let ry0 = i64::from(r.y0) * 2;
                let rx1 = i64::from(r.x1) * 2;
                let ry1 = i64::from(r.y1) * 2;
                rx0 < qx1 && qx0 < rx1 && ry0 < qy1 && qy0 < ry1
            });
            out[i] = !hit;
        }
        out
    }

    #[test]
    fn single_row_pipeline_with_tall_card_is_not_an_empty_quarter() {
        let rects = vec![
            Rect {
                x0: 0,
                y0: 0,
                x1: 100,
                y1: 36,
            },
            Rect {
                x0: 130,
                y0: 0,
                x1: 230,
                y1: 36,
            },
            Rect {
                x0: 260,
                y0: 0,
                x1: 360,
                y1: 36,
            },
            Rect {
                x0: 390,
                y0: 0,
                x1: 520,
                y1: 120,
            },
        ];
        assert_eq!(evaluate_quarters(&rects), [false, false, false, false]);
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_diagrams() {
        let mut seed: u64 = 0xe380_0038_1357_2468;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i32::try_from((seed >> 33) % 30).unwrap_or(0)
        };
        for _ in 0..2000 {
            let count = usize::try_from(next() % 8).unwrap_or(0);
            let rects: Vec<Rect> = (0..count)
                .map(|_| {
                    let x0 = next() * 1024;
                    let y0 = next() * 1024;
                    let w = (1 + (next() % 6)) * 1024;
                    let h = (1 + (next() % 6)) * 1024;
                    Rect {
                        x0,
                        y0,
                        x1: x0 + w,
                        y1: y0 + h,
                    }
                })
                .collect();
            assert_eq!(evaluate_quarters(&rects), oracle(&rects), "{rects:?}");
        }
    }
}
