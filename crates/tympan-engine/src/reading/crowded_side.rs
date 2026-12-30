//! W025 (`crowded-side`): "Crowded side" ([reading rules RFC]).
//!
//! A side of a box is crowded when any of three conditions holds on its distinct port ends
//! (shared stems at one coordinate count as one port):
//! - two neighbouring ends lie under 12 units apart (`gap < 12 * 1024` sub-units);
//! - an incoming end stands next to an outgoing end that is not its reciprocal pair (`a>b`, `b>a`)
//!   or the two ends of one self-loop;
//! - more than 3 ends meet the side.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, CompassSide, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::findings::number;
use crate::pipeline::{routes, stems};
use crate::route_facts;

/// Minimum allowed distance between neighbouring ends on one side: 12 scene units.
pub(crate) const MIN_GAP: i32 = 12 * SUBUNITS_PER_UNIT;

/// Maximum allowed distinct ends on one side before crowding.
pub(crate) const MAX_ENDS: usize = 3;

/// Direction of an edge end touching a box side.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum EndDir {
    In,
    Out,
}

/// One raw edge end touching a side of a box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct SideEnd {
    edge: usize,
    pos: i32,
    dir: EndDir,
    /// Index of the box at the opposite end of this edge (equals the owning box for a self-loop).
    other: usize,
    /// Shared stem identifier (first edge index of the trunk), when part of a shared stem.
    stem: Option<usize>,
}

/// Measured crowding facts on one side of a box.
#[derive(Clone, PartialEq, Eq, Debug)]
struct SideEval {
    ends: usize,
    close_pairs: usize,
    mixed_pairs: usize,
    excess_ends: usize,
    faults: usize,
    min_gap: Option<i32>,
    first_mixed: Option<(usize, usize)>,
}

/// Pure integer evaluation of one box side.
fn evaluate_side(raw: &[SideEnd]) -> SideEval {
    let mut sorted = raw.to_vec();
    sorted.sort_by_key(|e| (e.pos, e.edge, e.dir));

    // Shared stems at the same coordinate and direction are one physical line touching the side.
    let mut ports: Vec<SideEnd> = Vec::with_capacity(sorted.len());
    for end in sorted {
        let same_stem = end.stem.is_some()
            && ports
                .iter()
                .any(|p| p.stem == end.stem && p.pos == end.pos && p.dir == end.dir);
        if !same_stem {
            ports.push(end);
        }
    }

    let ends = ports.len();
    let excess_ends = ends.saturating_sub(MAX_ENDS);
    let mut close_pairs = 0_usize;
    let mut mixed_pairs = 0_usize;
    let mut min_gap: Option<i64> = None;
    let mut first_mixed: Option<(usize, usize)> = None;

    for pair in ports.windows(2) {
        let [a, b] = pair else {
            continue;
        };
        let gap = i64::from(b.pos).saturating_sub(i64::from(a.pos));
        min_gap = Some(match min_gap {
            Some(prev) => prev.min(gap),
            None => gap,
        });
        if gap < i64::from(MIN_GAP) {
            close_pairs = close_pairs.saturating_add(1);
        }
        if a.dir != b.dir && a.other != b.other {
            mixed_pairs = mixed_pairs.saturating_add(1);
            if first_mixed.is_none() {
                first_mixed = Some((a.edge, b.edge));
            }
        }
    }

    let faults = close_pairs
        .saturating_add(mixed_pairs)
        .saturating_add(excess_ends);
    SideEval {
        ends,
        close_pairs,
        mixed_pairs,
        excess_ends,
        faults,
        min_gap: min_gap.map(|g| i32::try_from(g).unwrap_or(i32::MAX)),
        first_mixed,
    }
}

fn side_letter(side: CompassSide) -> &'static str {
    match side {
        CompassSide::N => "n",
        CompassSide::E => "e",
        CompassSide::S => "s",
        CompassSide::W => "w",
    }
}

fn axis_coord(point: [Units; 2], side: CompassSide) -> i32 {
    match side {
        CompassSide::N | CompassSide::S => point[0].0,
        CompassSide::E | CompassSide::W => point[1].0,
    }
}

/// W025: every crowded side in a placed diagram of boxes.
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
        .map(|(idx, decl)| (&decl.name.value, idx))
        .collect();

    let stem_map = stems(placed);
    let mut by_side: BTreeMap<(usize, CompassSide), Vec<SideEnd>> = BTreeMap::new();

    for (edge_idx, points) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        let (Some(&from_rect), Some(&to_rect)) = (
            box_rects.get(&decl.from.value),
            box_rects.get(&decl.to.value),
        ) else {
            continue;
        };
        let (Some(&from_idx), Some(&to_idx)) = (
            box_index.get(&decl.from.value),
            box_index.get(&decl.to.value),
        ) else {
            continue;
        };
        let corners = route_facts::collapse_legs(&points);
        let (Some(&start_pt), Some(&end_pt)) = (corners.first(), corners.last()) else {
            continue;
        };
        let leaves = match corners.get(1) {
            Some(&next) => route_facts::side_of(start_pt, next, from_rect),
            None => route_facts::nearest_side(start_pt, from_rect),
        };
        let enters = match corners.len().checked_sub(2).and_then(|i| corners.get(i)) {
            Some(&prev) => route_facts::side_of(end_pt, prev, to_rect),
            None => route_facts::nearest_side(end_pt, to_rect),
        };
        let stem = stem_map.get(&edge_idx).copied();

        by_side
            .entry((from_idx, leaves))
            .or_default()
            .push(SideEnd {
                edge: edge_idx,
                pos: axis_coord(start_pt, leaves),
                dir: EndDir::Out,
                other: to_idx,
                stem,
            });
        by_side.entry((to_idx, enters)).or_default().push(SideEnd {
            edge: edge_idx,
            pos: axis_coord(end_pt, enters),
            dir: EndDir::In,
            other: from_idx,
            stem,
        });
    }

    let mut found = Vec::new();
    for ((idx, side), raw) in by_side {
        let eval = evaluate_side(&raw);
        if eval.faults == 0 {
            continue;
        }
        let Some(decl) = figure.boxes.get(idx) else {
            continue;
        };
        let side_id = format!("{}.{}", decl.name.value.as_str(), side_letter(side));
        let mut reasons = Vec::new();
        if eval.close_pairs > 0 {
            let pair_word = if eval.close_pairs == 1 {
                "pair"
            } else {
                "pairs"
            };
            let closest = eval
                .min_gap
                .map_or_else(String::new, |g| format!(" (closest {} units)", number(g)));
            reasons.push(format!(
                "{} {pair_word} of ends under 12 units apart{closest}",
                eval.close_pairs
            ));
        }
        if eval.mixed_pairs > 0 {
            let pair_word = if eval.mixed_pairs == 1 {
                "pair"
            } else {
                "pairs"
            };
            let example = eval.first_mixed.map_or_else(String::new, |(a, b)| {
                format!(
                    " ('{}' beside '{}')",
                    figure.report_id(&ItemRef::Edge(a)),
                    figure.report_id(&ItemRef::Edge(b))
                )
            });
            reasons.push(format!(
                "{} un-paired incoming/outgoing neighbour {pair_word}{example}",
                eval.mixed_pairs
            ));
        }
        if eval.excess_ends > 0 {
            reasons.push(format!("{} ends on one side (limit {MAX_ENDS})", eval.ends));
        }
        let fault_word = if eval.faults == 1 { "fault" } else { "faults" };
        let mut diagnostic = Diagnostic::new(
            Code::W025,
            format!(
                "'{side_id}' is crowded ({} {fault_word}, limit 0): {}. No cure was found.",
                eval.faults,
                reasons.join("; ")
            ),
        );
        let mut subject = figure.subject(None, &decl.name.path, decl.name.span);
        subject.id = Some(side_id);
        diagnostic.subjects.push(subject);

        let to_units = |count: usize| {
            Units(
                i32::try_from(count)
                    .unwrap_or(i32::MAX)
                    .saturating_mul(SUBUNITS_PER_UNIT),
            )
        };
        diagnostic.measurements.set("faults", to_units(eval.faults));
        diagnostic.measurements.set("limit", Units(0));
        diagnostic.measurements.set("ends", to_units(eval.ends));
        diagnostic
            .measurements
            .set("close_pairs", to_units(eval.close_pairs));
        diagnostic
            .measurements
            .set("mixed_pairs", to_units(eval.mixed_pairs));
        if let Some(gap) = eval.min_gap {
            diagnostic.measurements.set("min_gap", Units(gap));
        }
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Independently written oracle for a side's crowding counts.
    fn oracle(raw: &[SideEnd]) -> (usize, usize, usize, usize, usize, Option<i32>) {
        // Deduplicate shared stems independently using a BTreeSet key.
        let mut ordered = raw.to_vec();
        ordered.sort_by_key(|a| (a.pos, a.edge, a.dir));
        let mut seen_stems: BTreeSet<(usize, i32, EndDir)> = BTreeSet::new();
        let mut ports = Vec::new();
        for e in ordered {
            if let Some(s) = e.stem
                && !seen_stems.insert((s, e.pos, e.dir))
            {
                continue;
            }
            ports.push(e);
        }

        let ends = ports.len();
        let excess_ends = ends.saturating_sub(3);
        let mut close_pairs = 0_usize;
        let mut mixed_pairs = 0_usize;
        let mut min_gap: Option<i32> = None;

        for i in 0..ports.len().saturating_sub(1) {
            let a = ports[i];
            let b = ports[i + 1];
            let gap = i64::from(b.pos) - i64::from(a.pos);
            let gap_i32 = i32::try_from(gap).unwrap_or(i32::MAX);
            min_gap = Some(min_gap.map_or(gap_i32, |m| m.min(gap_i32)));
            if gap < 12 * 1024 {
                close_pairs += 1;
            }
            if a.dir != b.dir && a.other != b.other {
                mixed_pairs += 1;
            }
        }
        let faults = close_pairs + mixed_pairs + excess_ends;
        (ends, close_pairs, mixed_pairs, excess_ends, faults, min_gap)
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_sides() {
        let mut seed: u64 = 0xc0de_51de_0025_cafe;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        // Small grid positions in sub-units, including exact 12-unit boundaries and sub-unit offsets.
        let grid = [
            0,
            6 * 1024,
            11 * 1024 + 1023,
            12 * 1024,
            12 * 1024 + 1,
            24 * 1024,
            30 * 1024,
            40 * 1024,
        ];
        for _ in 0..2000 {
            let count = next() % 7;
            let mut raw = Vec::with_capacity(count);
            for edge in 0..count {
                let pos = grid[next() % grid.len()];
                let dir = if next() % 2 == 0 {
                    EndDir::In
                } else {
                    EndDir::Out
                };
                let other = next() % 4;
                let stem = match next() % 4 {
                    0 => Some(0),
                    1 => Some(1),
                    _ => None,
                };
                raw.push(SideEnd {
                    edge,
                    pos,
                    dir,
                    other,
                    stem,
                });
            }
            let got = evaluate_side(&raw);
            let exp = oracle(&raw);
            assert_eq!(
                (
                    got.ends,
                    got.close_pairs,
                    got.mixed_pairs,
                    got.excess_ends,
                    got.faults,
                    got.min_gap
                ),
                exp,
                "{raw:?}"
            );
        }
    }

    #[test]
    fn boundary_of_12_units_rounds_against_the_figure() {
        let make = |gap: i32| {
            vec![
                SideEnd {
                    edge: 0,
                    pos: 0,
                    dir: EndDir::Out,
                    other: 1,
                    stem: None,
                },
                SideEnd {
                    edge: 1,
                    pos: gap,
                    dir: EndDir::Out,
                    other: 2,
                    stem: None,
                },
            ]
        };
        // 11.999... units (12*1024 - 1) is crowded.
        assert_eq!(evaluate_side(&make(MIN_GAP - 1)).close_pairs, 1);
        assert_eq!(evaluate_side(&make(MIN_GAP - 1)).faults, 1);
        // Exactly 12.000 units is clean.
        assert_eq!(evaluate_side(&make(MIN_GAP)).close_pairs, 0);
        assert_eq!(evaluate_side(&make(MIN_GAP)).faults, 0);
    }

    #[test]
    fn reciprocal_pair_and_self_loop_are_not_mixed() {
        let pair = vec![
            SideEnd {
                edge: 0,
                pos: 0,
                dir: EndDir::Out,
                other: 1,
                stem: None,
            },
            SideEnd {
                edge: 1,
                pos: 20 * 1024,
                dir: EndDir::In,
                other: 1,
                stem: None,
            },
        ];
        assert_eq!(evaluate_side(&pair).faults, 0);

        let unrelated = vec![
            SideEnd {
                edge: 0,
                pos: 0,
                dir: EndDir::Out,
                other: 1,
                stem: None,
            },
            SideEnd {
                edge: 1,
                pos: 20 * 1024,
                dir: EndDir::In,
                other: 2,
                stem: None,
            },
        ];
        assert_eq!(evaluate_side(&unrelated).mixed_pairs, 1);
        assert_eq!(evaluate_side(&unrelated).faults, 1);
    }
}
