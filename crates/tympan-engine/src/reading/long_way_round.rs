//! W029 (`long-way-round`): "A long way round" ([reading rules RFC]).
//!
//! Measures non-self-loop edges whose route length exceeds 1.5 times the Manhattan distance
//! between their ports AND exceeds that direct distance by more than 100 scene units:
//! `2 * length > 3 * direct && length - direct > 100 * 1024`.
//!
//! When changing or removing `lane` or `via` cures the detour (formerly `W004`), that tried fix
//! is attached; otherwise the message says "No cure was found."
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::{Code, Diagnostic, Fix, Units};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;
use tympan_model::placed::Placed;

use crate::detour::{self, EXCESS, distance, length};
use crate::findings::number;
use crate::pipeline::routes;
use crate::taste::Tries;

/// Rounds a non-negative sub-unit length up to whole scene units (rounding against the figure).
fn ceil_whole_units(subunits: i64) -> Units {
    let unit = i64::from(SUBUNITS_PER_UNIT);
    let rounded = subunits
        .max(0)
        .saturating_add(unit.saturating_sub(1))
        .checked_div(unit)
        .unwrap_or_default()
        .saturating_mul(unit);
    Units(i32::try_from(rounded).unwrap_or(i32::MAX))
}

/// Pure integer evaluation: returns `Some(excess_subunits)` when the route exceeds 1.5x direct
/// AND more than 100 units of excess.
fn evaluate_detour(route_len: i64, direct_len: i64) -> Option<i64> {
    let excess = route_len.saturating_sub(direct_len);
    (route_len.saturating_mul(2) > direct_len.saturating_mul(3) && excess > EXCESS)
        .then_some(excess)
}

/// W029: every non-self-loop edge that runs a long way round.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
        return Vec::new();
    }

    let mut found = Vec::new();
    for (edge_idx, points) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        if decl.from.value == decl.to.value {
            continue;
        }
        let was = length(&points);
        let direct = points
            .first()
            .zip(points.last())
            .map_or(was, |(a, b)| distance(a, b));
        let Some(excess) = evaluate_detour(was, direct) else {
            continue;
        };

        let item = ItemRef::Edge(edge_idx);
        let edge_id = figure.report_id(&item);
        let fmt_u = |v: i64| number(i32::try_from(v).unwrap_or(i32::MAX));
        let excess_rounded = ceil_whole_units(excess);
        let cure = detour::cure(figure, placed, edge_idx, &points, tries);
        let message = match &cure {
            Some((what, _, now, _)) => format!(
                "'{edge_id}' runs {} units for {} direct ({} units extra, limit 100): {what} \
                 draws it in {}.",
                fmt_u(was),
                fmt_u(direct),
                number(excess_rounded.0),
                fmt_u(*now),
            ),
            None => format!(
                "'{edge_id}' runs {} units for {} direct ({} units extra, over 1.5x and limit \
                 100). No cure was found.",
                fmt_u(was),
                fmt_u(direct),
                number(excess_rounded.0),
            ),
        };
        let mut diagnostic = Diagnostic::new(Code::W029, message);
        diagnostic.subjects.push(figure.subject(
            Some(&item),
            &figure.edge_path(edge_idx),
            decl.span,
        ));
        diagnostic.measurements.set("excess", excess_rounded);
        diagnostic
            .measurements
            .set("limit", Units(100 * SUBUNITS_PER_UNIT));
        diagnostic
            .measurements
            .set("length", Units(i32::try_from(was).unwrap_or(i32::MAX)));
        diagnostic
            .measurements
            .set("direct", Units(i32::try_from(direct).unwrap_or(i32::MAX)));
        if let Some((what, edits, _, canvas)) = cure {
            diagnostic
                .fixes
                .push(Fix::tried(what, edits, 0, Some(canvas)));
        }
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent i128 oracle checking exact rational threshold `len / direct > 3/2` and
    /// `len - direct > 100 * 1024`.
    fn oracle(route_len: i64, direct_len: i64) -> Option<i64> {
        let len = i128::from(route_len);
        let dir = i128::from(direct_len);
        let diff = len - dir;
        if len * 2 > dir * 3 && diff > 100 * 1024 {
            Some(i64::try_from(diff).unwrap_or(i64::MAX))
        } else {
            None
        }
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_lengths() {
        let mut seed: u64 = 0xde70_0029_1234_5678;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i64::try_from((seed >> 33) % 600_000).unwrap_or(0)
        };
        for _ in 0..2000 {
            let direct = next();
            let extra = next();
            let route = direct + extra;
            assert_eq!(
                evaluate_detour(route, direct),
                oracle(route, direct),
                "route={route}, direct={direct}"
            );
        }
    }

    #[test]
    fn exact_boundaries_round_against_the_figure() {
        let direct = 200 * 1024;
        // Exactly 1.5x (300 units, excess 100): clean.
        assert_eq!(evaluate_detour(300 * 1024, direct), None);
        // 1 sub-unit over 1.5x AND 1 sub-unit over 100 units excess: fires, rounded up to 101.
        let hit = evaluate_detour(300 * 1024 + 1, direct).expect("fires");
        assert_eq!(ceil_whole_units(hit), Units(101 * 1024));
        // Over 1.5x (e.g. 2x) but excess is exactly 100 units: clean.
        assert_eq!(evaluate_detour(200 * 1024, 100 * 1024), None);
        // Over 1.5x and excess 100 units + 1 sub-unit: fires.
        assert!(evaluate_detour(200 * 1024 + 1, 100 * 1024).is_some());
    }
}
