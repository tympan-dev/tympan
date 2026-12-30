//! What a plan says was checked, and what an app must know to draw it.

use super::*;

/// Every word in the steps that a reader may not skip.
pub(super) fn must_know(steps: &[Step]) -> MustKnow {
    let mut all = MustKnow::default();
    for step in steps {
        all.draw.insert(step.kind());
        match step {
            Step::Container(frame) | Step::Box(frame) => {
                all.shape.insert(frame.shape);
            }
            Step::Line(line) => {
                let heads = [line.from.as_ref(), line.to.as_ref()];
                all.head.extend(
                    heads
                        .into_iter()
                        .flatten()
                        .filter_map(|e| e.head.as_ref())
                        .map(|h| h.kind),
                );
            }
            Step::Text(_) | Step::Table(_) | Step::Symbol(_) | Step::Chart(_) => {}
        }
    }
    all
}

pub(super) fn checked(
    figure: &Figure,
    placed: &Placed,
    steps: &[Step],
    lines: &BTreeMap<usize, usize>,
) -> Checked {
    let geometry = figure.allows.geometry.iter().map(|allow| {
        let second = allow.second.as_ref().map(|s| &s.value);
        let items = std::iter::once(&allow.first.value).chain(second);
        let allowed = Allowed {
            rule: Code::of_rule(allow.rule.value.rule()).to_string(),
            ids: items.map(|item| figure.report_id(item)).collect(),
            reason: allow.reason.value.clone(),
        };
        (allow.index, allowed)
    });
    let warnings = figure.allows.warnings.iter().map(|allow| {
        let allowed = Allowed {
            rule: allow.code.value.to_string(),
            ids: allow.items.iter().map(|item| item.value.clone()).collect(),
            reason: allow.reason.value.clone(),
        };
        (allow.index, allowed)
    });
    let mut allowed: Vec<(usize, Allowed)> = geometry.chain(warnings).collect();
    allowed.sort_by_key(|&(index, _)| index);
    let line = |number: usize| {
        let Step::Line(line) = steps.get(*lines.get(&number)?)? else {
            return None;
        };
        Some(line)
    };
    let crossings = crossed(placed).into_iter().filter_map(|(a, b)| {
        let (a, b) = (line(a)?, line(b)?);
        Some(Crossing {
            ids: [a.id.clone(), b.id.clone()],
            at: meetings(&a.points, &b.points),
        })
    });
    Checked {
        clearance: Units(placed.scene().clearance),
        line_gap: Units(INK_GAP),
        allowed: allowed.into_iter().map(|(_, a)| a).collect(),
        crossings: crossings.collect(),
    }
}

/// The points where a level leg of one line meets an upright leg of the other.
pub(super) fn meetings(a: &[At], b: &[At]) -> Vec<At> {
    fn legs(points: &[At]) -> impl Iterator<Item = (&At, &At)> {
        points.iter().zip(points.iter().skip(1))
    }
    let holds = |a: Units, b: Units, v: Units| a.0.min(b.0) <= v.0 && v.0 <= a.0.max(b.0);
    let mut found = Vec::new();
    for one in legs(a) {
        for two in legs(b) {
            let (level, upright) = if one.0[1] == one.1[1] {
                (one, two)
            } else {
                (two, one)
            };
            let (x, y) = (upright.0[0], level.0[1]);
            if level.0[1] == level.1[1]
                && upright.0[0] == upright.1[0]
                && holds(level.0[0], level.1[0], x)
                && holds(upright.0[1], upright.1[1], y)
                && !found.contains(&[x, y])
            {
                found.push([x, y]);
            }
        }
    }
    found
}
