//! W039 (`uneven-track-widths`): "Siblings in one track with widths over 2 to 1" ([reading rules RFC]).
//!
//! Two leaf non-`text` sibling boxes sharing a single column in one grid differ in width by more
//! than 2 to 1 (`w_max > 2 * w_min`).
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock; measured only.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Figure, Grid};
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::findings::number;

/// Maximum allowed width ratio percentage in one column (200% = 2 to 1).
const MAX_RATIO_PERCENT: i64 = 200;

/// Measured uneven column widths: `(narrow_idx, wide_idx, w_min, w_max, ratio_percent)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct UnevenColumn {
    narrow: usize,
    wide: usize,
    w_min: i64,
    w_max: i64,
    ratio_percent: i64,
}

/// Ceiling division `num / den` for non-negative `num` and positive `den` (rounds against the
/// figure).
fn ceil_div(num: i128, den: i128) -> i64 {
    if den <= 0 || num <= 0 {
        return 0;
    }
    let q = num
        .saturating_add(den.saturating_sub(1))
        .checked_div(den)
        .unwrap_or_default();
    i64::try_from(q).unwrap_or(i64::MAX)
}

/// Pure integer evaluation of one column's `(id, width)` pairs (already sorted deterministically).
fn evaluate_column(widths: &[(usize, i64)]) -> Option<UnevenColumn> {
    if widths.len() < 2 {
        return None;
    }
    let &(narrow, w_min) = widths.iter().min_by_key(|&&(id, w)| (w, id))?;
    let &(wide, w_max) = widths
        .iter()
        .max_by_key(|&&(id, w)| (w, std::cmp::Reverse(id)))?;
    if w_min <= 0 || w_max <= w_min.saturating_mul(2) {
        return None;
    }
    let ratio_percent = ceil_div(i128::from(w_max).saturating_mul(100), i128::from(w_min));
    Some(UnevenColumn {
        narrow,
        wide,
        w_min,
        w_max,
        ratio_percent,
    })
}

fn pct_units(pct: i64) -> Units {
    Units(
        i32::try_from(pct)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

fn check_grid(
    figure: &Figure,
    grid: &Grid,
    box_rects: &BTreeMap<&Name, Rect>,
    found: &mut Vec<Diagnostic>,
) {
    let mut by_col: BTreeMap<usize, Vec<(usize, &Name, i64)>> = BTreeMap::new();
    for area in grid.areas.value.areas() {
        if area.columns != 1 {
            continue;
        }
        let Some(decl) = figure.box_named(&area.name) else {
            continue;
        };
        if decl.inside.container.is_some()
            || decl.asks_words()
            || decl.is_key
            || decl.inside.kind == tympan_model::figure::BoxContentKind::Ellipsis
        {
            continue;
        }
        let Some(&r) = box_rects.get(&area.name) else {
            continue;
        };
        let w = i64::from(r.x1).saturating_sub(i64::from(r.x0));
        if w > 0 {
            by_col
                .entry(area.column)
                .or_default()
                .push((area.row, &area.name, w));
        }
    }

    for mut members in by_col.into_values() {
        if members.len() < 2 {
            continue;
        }
        members.sort_by_key(|&(row, name, _)| (row, name.as_str()));
        let indexed: Vec<(usize, i64)> = members
            .iter()
            .enumerate()
            .map(|(i, &(_, _, w))| (i, w))
            .collect();
        let Some(eval) = evaluate_column(&indexed) else {
            continue;
        };
        let (Some(&(_, narrow_name, _)), Some(&(_, wide_name, _))) =
            (members.get(eval.narrow), members.get(eval.wide))
        else {
            continue;
        };
        let fmt_u = |v: i64| number(i32::try_from(v).unwrap_or(i32::MAX));
        let mut diagnostic = Diagnostic::new(
            Code::W039,
            format!(
                "Siblings '{}' ({} units) and '{}' ({} units) share a column at over 2 to 1 \
                 ({}%, limit {MAX_RATIO_PERCENT}%). No cure was found.",
                narrow_name.as_str(),
                fmt_u(eval.w_min),
                wide_name.as_str(),
                fmt_u(eval.w_max),
                eval.ratio_percent,
            ),
        );
        for name in [narrow_name, wide_name] {
            if let Some(decl) = figure.box_named(name) {
                diagnostic.subjects.push(figure.subject(
                    Some(&ItemRef::Box(name.clone())),
                    &decl.name.path,
                    decl.name.span,
                ));
            }
        }
        diagnostic
            .measurements
            .set("ratio_percent", pct_units(eval.ratio_percent));
        diagnostic
            .measurements
            .set("limit", pct_units(MAX_RATIO_PERCENT));
        diagnostic.measurements.set(
            "widest",
            Units(i32::try_from(eval.w_max).unwrap_or(i32::MAX)),
        );
        diagnostic.measurements.set(
            "narrowest",
            Units(i32::try_from(eval.w_min).unwrap_or(i32::MAX)),
        );
        found.push(diagnostic);
    }
}

/// W039: columns whose single-column leaf siblings differ in width by more than 2 to 1.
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

    let mut found = Vec::new();
    check_grid(figure, &figure.grid, &box_rects, &mut found);
    for decl in &figure.boxes {
        if let Some(container) = &decl.inside.container {
            check_grid(figure, &container.grid, &box_rects, &mut found);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent pairwise oracle searching all pairs in a column.
    fn oracle(widths: &[(usize, i64)]) -> Option<UnevenColumn> {
        if widths.len() < 2 {
            return None;
        }
        let mut best_min = (i64::MAX, usize::MAX);
        let mut best_max = (i64::MIN, usize::MAX);
        for &(id, w) in widths {
            if (w, id) < best_min {
                best_min = (w, id);
            }
            if w > best_max.0 || (w == best_max.0 && id < best_max.1) {
                best_max = (w, id);
            }
        }
        if best_min.0 <= 0 || best_max.0 <= 2 * best_min.0 {
            return None;
        }
        let num = i128::from(best_max.0) * 100;
        let den = i128::from(best_min.0);
        let pct = i64::try_from((num + den - 1) / den).unwrap_or(i64::MAX);
        Some(UnevenColumn {
            narrow: best_min.1,
            wide: best_max.1,
            w_min: best_min.0,
            w_max: best_max.0,
            ratio_percent: pct,
        })
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_columns() {
        let mut seed: u64 = 0x72ac_0039_4242_4242;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i64::try_from((seed >> 33) % 250).unwrap_or(0)
        };
        for _ in 0..2000 {
            let count = usize::try_from(next() % 7).unwrap_or(0);
            let widths: Vec<(usize, i64)> = (0..count).map(|i| (i, (40 + next()) * 1024)).collect();
            assert_eq!(evaluate_column(&widths), oracle(&widths), "{widths:?}");
        }
    }

    #[test]
    fn exact_two_to_one_boundary() {
        // Exactly 2:1 (80 and 160 units): clean.
        assert_eq!(evaluate_column(&[(0, 80 * 1024), (1, 160 * 1024)]), None);
        // 1 sub-unit over 2:1: fires with ratio_percent = 201 > 200.
        let eval = evaluate_column(&[(0, 80 * 1024), (1, 160 * 1024 + 1)]).expect("fires");
        assert_eq!(eval.ratio_percent, 201);
    }
}
