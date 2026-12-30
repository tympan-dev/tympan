//! W041 (`against-flow`): "Edges against the flow" ([reading rules RFC]).
//!
//! Counts edges whose overall box-to-box direction runs against the dominant flow of the diagram
//! (right/down vs left/up, using the same direction definition as [`crate::words`] and
//! [`crate::route_facts`]). Fires only when a strict majority establishes a dominant flow
//! (`with > against && against > 0`). Never blocks.
//!
//! Pure integer function of [`Figure`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, FlowDirection, Units};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;
use tympan_model::span::Span;

use crate::pipeline::routes;
use crate::route_facts;

/// Measured dominant flow and opposing count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct FlowEval {
    dominant: FlowDirection,
    with: usize,
    against: usize,
}

/// Pure integer evaluation of edge directions. Returns `Some` when there is a strict dominant
/// flow (`with > against`) and at least one edge runs against it (`against > 0`).
fn evaluate_flow(directions: &[Option<FlowDirection>]) -> Option<FlowEval> {
    let (mut right, mut down, mut left, mut up) = (0_usize, 0_usize, 0_usize, 0_usize);
    for dir in directions {
        match dir {
            Some(FlowDirection::Right) => right = right.saturating_add(1),
            Some(FlowDirection::Down) => down = down.saturating_add(1),
            Some(FlowDirection::Left) => left = left.saturating_add(1),
            Some(FlowDirection::Up) => up = up.saturating_add(1),
            None => {}
        }
    }
    let forward = right.saturating_add(down);
    let backward = left.saturating_add(up);
    if forward > backward && backward > 0 {
        let dominant = if right >= down {
            FlowDirection::Right
        } else {
            FlowDirection::Down
        };
        Some(FlowEval {
            dominant,
            with: forward,
            against: backward,
        })
    } else if backward > forward && forward > 0 {
        let dominant = if left >= up {
            FlowDirection::Left
        } else {
            FlowDirection::Up
        };
        Some(FlowEval {
            dominant,
            with: backward,
            against: forward,
        })
    } else {
        None
    }
}

fn dir_word(dir: FlowDirection) -> &'static str {
    match dir {
        FlowDirection::Right => "right",
        FlowDirection::Down => "down",
        FlowDirection::Left => "left",
        FlowDirection::Up => "up",
    }
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W041: edges running against the dominant flow direction of the diagram.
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

    let mut directions = Vec::new();
    for (edge_idx, _) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        let (Some(&from_rect), Some(&to_rect)) = (
            box_rects.get(&decl.from.value),
            box_rects.get(&decl.to.value),
        ) else {
            continue;
        };
        let same_box = decl.from.value == decl.to.value;
        directions.push(route_facts::direction_of(from_rect, to_rect, same_box));
    }

    let Some(eval) = evaluate_flow(&directions) else {
        return Vec::new();
    };
    let edge_word = if eval.against == 1 {
        "edge runs"
    } else {
        "edges run"
    };
    let mut diagnostic = Diagnostic::new(
        Code::W041,
        format!(
            "{} {edge_word} against the dominant {} flow ({} with flow, limit 0 against). No \
             cure was found.",
            eval.against,
            dir_word(eval.dominant),
            eval.with,
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, "figure", Span::default()));
    diagnostic
        .measurements
        .set("against", to_units(eval.against));
    diagnostic.measurements.set("limit", Units(0));
    diagnostic.measurements.set("with", to_units(eval.with));
    vec![diagnostic]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent filter-counting oracle for dominant flow.
    fn oracle(directions: &[Option<FlowDirection>]) -> Option<FlowEval> {
        let count = |d: FlowDirection| directions.iter().filter(|&&x| x == Some(d)).count();
        let r = count(FlowDirection::Right);
        let d = count(FlowDirection::Down);
        let l = count(FlowDirection::Left);
        let u = count(FlowDirection::Up);
        let fwd = r + d;
        let bwd = l + u;
        if fwd == bwd || fwd == 0 || bwd == 0 {
            return None;
        }
        if fwd > bwd {
            Some(FlowEval {
                dominant: if r >= d {
                    FlowDirection::Right
                } else {
                    FlowDirection::Down
                },
                with: fwd,
                against: bwd,
            })
        } else {
            Some(FlowEval {
                dominant: if l >= u {
                    FlowDirection::Left
                } else {
                    FlowDirection::Up
                },
                with: bwd,
                against: fwd,
            })
        }
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_flows() {
        let choices = [
            None,
            Some(FlowDirection::Right),
            Some(FlowDirection::Down),
            Some(FlowDirection::Left),
            Some(FlowDirection::Up),
        ];
        let mut seed: u64 = 0xf100_0041_5678_9abc;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        for _ in 0..2000 {
            let n = next() % 12;
            let dirs: Vec<Option<FlowDirection>> = (0..n).map(|_| choices[next() % 5]).collect();
            assert_eq!(evaluate_flow(&dirs), oracle(&dirs), "{dirs:?}");
        }
    }
}
