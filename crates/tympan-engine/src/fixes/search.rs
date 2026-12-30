//! The search of one knob: the edits it allows and the runs that try them.

use super::*;

/// The edit that makes `knob`'s default apply.
pub(super) fn removal(trial: &Trial<'_>, knob: &Knob) -> Option<Edit> {
    if knob.path.ends_with(']') && matches!(knob.kind, Kind::Track(_) | Kind::Gap(_)) {
        return Some(trial.set(&knob.path, knob.span, "\"fit\"".to_owned()));
    }
    trial.remove(&knob.path, knob.span)
}

/// A fix as it is put together: the edits and what they did.
pub(super) type Found = (Vec<Edit>, Outcome);

/// Whole units, rounded towards zero.
pub(super) fn whole(subunits: i64) -> i64 {
    // The divisor is a positive constant.
    subunits.checked_div(1024).unwrap_or_default()
}

/// Whole units, rounded up.
pub(super) fn ceiling(subunits: i32) -> i64 {
    i64::from(subunits).saturating_add(1023).div_euclid(1024)
}

/// The value nearest `from`, which does not work, on the way to `to`, which does: each value
/// run is a whole number, and the last that worked is returned.
pub(super) fn nearest(
    from: i64,
    mut good: (i64, Found),
    mut test: impl FnMut(i64) -> Option<Option<Found>>,
) -> (i64, Found) {
    let mut bad = from;
    while good.0.abs_diff(bad) > 1 {
        let middle = bad.saturating_add(good.0.saturating_sub(bad).div_euclid(2));
        match test(middle) {
            Some(Some(found)) => good = (middle, found),
            Some(None) => bad = middle,
            None => break,
        }
    }
    good
}

/// Fixes that give a size, a gap, a track or a padding another value.
pub(super) fn resized(
    trial: &mut Trial<'_>,
    knob: &Knob,
    target: &[Key],
    group: &[&Diagnostic],
    natural: Option<i64>,
) -> Option<Found> {
    let old = match knob.kind {
        Kind::Size { value, .. } | Kind::Track(value) | Kind::Gap(value) => whole(i64::from(value)),
        Kind::Padding => trial
            .source
            .get(knob.span.start()..knob.span.end())?
            .parse()
            .ok()?,
        Kind::Nudge(_)
        | Kind::Port(_)
        | Kind::Lane(_)
        | Kind::Via(_)
        | Kind::LabelAt(_)
        | Kind::Place => return None,
    };
    let mut test = |value: i64| -> Option<Option<Found>> {
        let edit = trial.set(&knob.path, knob.span, value.to_string());
        let (outcome, _) = trial.run(std::slice::from_ref(&edit))?;
        Some(outcome.solves(target).then(|| (vec![edit], outcome)))
    };
    let measured = |names: &[&str]| {
        group
            .iter()
            .flat_map(|d| d.measurements.iter())
            .filter(|(name, _)| names.contains(name))
            .map(|(_, v)| ceiling(v.0))
            .max()
    };
    if matches!(knob.kind, Kind::Padding) {
        let good = test(0)??;
        return Some(nearest(old, (0, good), test).1);
    }
    // A misfit says what is needed.
    let needed = group
        .iter()
        .filter(|d| d.code() == Code::G010)
        .filter(|d| {
            d.subjects
                .iter()
                .any(|s| s.location.is_some_and(|l| l.span() == knob.span))
        })
        .filter_map(|d| d.measurements.get("content"))
        .map(|v| ceiling(v.0))
        .max();
    if let Some(needed) = needed
        && let Some(found) = test(needed)?
    {
        return Some(found);
    }
    if let Some(natural) = natural
        && natural != old
        && let Some(found) = test(natural)?
    {
        return Some(nearest(old, (natural, found), test).1);
    }
    // Otherwise step outwards until something works, then come back.
    let step = measured(&[
        "overflow_x",
        "overflow_y",
        "missing_x",
        "missing_y",
        "shortfall",
    ])
    .unwrap_or(16)
    .max(16);
    let mut bad = old;
    for factor in [1, 2, 4, 16] {
        let value = old.saturating_add(step.saturating_mul(factor)).min(FAR);
        if let Some(found) = test(value)? {
            return Some(nearest(bad, (value, found), test).1);
        }
        bad = value;
    }
    None
}

pub(super) fn pair(x: i64, y: i64) -> String {
    let of = |v: i64| number(i32::try_from(v).unwrap_or(i32::MAX));
    format!("[{}, {}]", of(x), of(y))
}

/// Fixes that shorten a nudge: across alone, down alone, or both in proportion. Each is the
/// largest that works, so it stays as near what was asked as it can.
pub(super) fn nudged(trial: &mut Trial<'_>, knob: &Knob, at: Point, target: &[Key]) -> Vec<Found> {
    let (x, y) = (i64::from(at.x), i64::from(at.y));
    let mut test = |x: i64, y: i64| -> Option<Option<Found>> {
        let edit = trial.set(&knob.path, knob.span, pair(x, y));
        let (outcome, _) = trial.run(std::slice::from_ref(&edit))?;
        Some(outcome.solves(target).then(|| (vec![edit], outcome)))
    };
    let mut found: Vec<(u64, Found)> = Vec::new();
    // Whole units along one axis or along the line from nothing to what was asked.
    let longest = whole(x.saturating_abs().max(y.saturating_abs()));
    for (length, way) in [
        (whole(x.saturating_abs()), 0),
        (whole(y.saturating_abs()), 1),
        (longest, 2),
    ] {
        if length == 0 || (way == 2 && (x == 0 || y == 0)) {
            continue;
        }
        let along = |k: i64| {
            let part = |v: i64| match way {
                2 => {
                    let share = v.saturating_mul(k).checked_div(longest);
                    whole(share.unwrap_or_default()).saturating_mul(1024)
                }
                _ => k.saturating_mul(v.signum()).saturating_mul(1024),
            };
            match way {
                0 => (part(x), y),
                1 => (x, part(y)),
                _ => (part(x), part(y)),
            }
        };
        let zero = along(0);
        // A nudge of nothing is a removal, offered as one.
        let Some(Some(start)) = test(zero.0, zero.1) else {
            continue;
        };
        let (k, fix) = nearest(length.saturating_add(1), (0, start), |k| {
            let (x, y) = along(k);
            test(x, y)
        });
        let (nx, ny) = along(k);
        if (nx, ny) != (0, 0) {
            found.push((x.abs_diff(nx).saturating_add(y.abs_diff(ny)), fix));
        }
    }
    found.sort_by_key(|(change, _)| *change);
    found.into_iter().map(|(_, fix)| fix).collect()
}

pub(super) fn lane_text(lane: Lane) -> String {
    let name = match lane {
        Lane::Above => "above".to_owned(),
        Lane::Below => "below".to_owned(),
        Lane::Left => "left".to_owned(),
        Lane::Right => "right".to_owned(),
        Lane::Row(n) => format!("row:{n}"),
        Lane::Column(n) => format!("column:{n}"),
    };
    format!("\"{name}\"")
}

/// The lanes an edge could name: the four ways round, then each gap of the figure's grid.
pub(super) fn lanes(figure: &Figure) -> Vec<String> {
    let areas = &figure.grid.areas.value;
    let outer = [Lane::Above, Lane::Below, Lane::Left, Lane::Right]
        .into_iter()
        .map(lane_text);
    let rows = (1..areas.rows()).map(|n| format!("\"row:{n}\""));
    let columns = (1..areas.columns()).map(|n| format!("\"column:{n}\""));
    outer.chain(rows.take(3)).chain(columns.take(3)).collect()
}

/// Every candidate that works, the smallest canvas first.
pub(super) fn best_of(trial: &mut Trial<'_>, candidates: Vec<Edit>, target: &[Key]) -> Vec<Found> {
    let mut found = Vec::new();
    for edit in candidates {
        if let Some(outcome) = trial.solved(std::slice::from_ref(&edit), target) {
            found.push((vec![edit], outcome));
        }
    }
    found.sort_by_key(|(_, o)| {
        o.canvas
            .map(|c| i64::from(c.width.0).saturating_mul(i64::from(c.height.0)))
    });
    found
}

/// The waypoints of `via` as written, the one numbered `moved` displaced by `(dx, dy)`.
fn shifted(via: &[Point], moved: usize, (dx, dy): (i64, i64)) -> Vec<String> {
    let written = |(n, p): (usize, &Point)| {
        let (dx, dy) = if n == moved { (dx, dy) } else { (0, 0) };
        pair(
            i64::from(p.x).saturating_add(dx),
            i64::from(p.y).saturating_add(dy),
        )
    };
    via.iter().enumerate().map(written).collect()
}

/// Waypoints moved by the distance a message gives, one coordinate of one point at a time.
pub(super) fn moved_waypoints(
    trial: &Trial<'_>,
    knob: &Knob,
    via: &[Point],
    group: &[&Diagnostic],
) -> Vec<Edit> {
    let by: BTreeSet<i64> = group
        .iter()
        .flat_map(|d| d.measurements.iter())
        .filter(|(name, _)| ["off", "beyond", "shortfall"].contains(name))
        .map(|(_, v)| ceiling(v.0).saturating_mul(1024))
        .collect();
    let mut out = Vec::new();
    for moved in 0..via.len() {
        for &distance in &by {
            let back = distance.saturating_neg();
            for (dx, dy) in [(distance, 0), (back, 0), (0, distance), (0, back)] {
                let points = shifted(via, moved, (dx, dy));
                let value = format!("[{}]", points.join(", "));
                out.push(trial.set(&knob.path, knob.span, value));
            }
        }
    }
    out
}

/// The fixes that correct the value of one override, smallest change first.
pub(super) fn corrected(
    trial: &mut Trial<'_>,
    figure: &Figure,
    knob: &Knob,
    target: &[Key],
    group: &[&Diagnostic],
    natural: Option<i64>,
) -> Vec<Found> {
    let set = |trial: &Trial<'_>, value: String| trial.set(&knob.path, knob.span, value);
    match &knob.kind {
        Kind::Size { .. } | Kind::Track(_) | Kind::Gap(_) | Kind::Padding => {
            resized(trial, knob, target, group, natural)
                .into_iter()
                .collect()
        }
        Kind::Nudge(at) => nudged(trial, knob, *at, target),
        Kind::Port(port) => {
            let side = |side: Side| match side {
                Side::N => "n",
                Side::E => "e",
                Side::S => "s",
                Side::W => "w",
            };
            if port.at != PortAt::Auto {
                let edit = set(trial, format!("\"{}\"", side(port.side)));
                let found = best_of(trial, vec![edit], target);
                if !found.is_empty() {
                    return found;
                }
            }
            let others = [Side::N, Side::E, Side::S, Side::W]
                .into_iter()
                .filter(|&s| s != port.side)
                .map(|s| set(trial, format!("\"{}\"", side(s))))
                .collect();
            best_of(trial, others, target)
        }
        Kind::Lane(now) => {
            let now = lane_text(*now);
            let others = lanes(figure)
                .into_iter()
                .filter(|l| *l != now)
                .map(|l| set(trial, l))
                .collect();
            best_of(trial, others, target)
        }
        Kind::Via(via) => {
            let moved = moved_waypoints(trial, knob, via, group);
            best_of(trial, moved, target)
        }
        Kind::LabelAt(now) => {
            let others = (1..=4)
                .filter(|n| n != now)
                .map(|n: usize| set(trial, n.to_string()))
                .collect();
            best_of(trial, others, target)
        }
        Kind::Place => Vec::new(),
    }
}

/// Edits that add what may clear an edge that no override explains.
pub(super) fn additions(
    trial: &Trial<'_>,
    figure: &Figure,
    group: &[&Diagnostic],
) -> Vec<Vec<Edit>> {
    let routed = [Code::G005, Code::G006, Code::G007, Code::G008, Code::G012];
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for diagnostic in group.iter().filter(|d| routed.contains(&d.code())) {
        let (_, edges) = about(figure, diagnostic);
        for n in edges {
            let Some(edge) = figure.edges.get(n).filter(|edge| !edge.by_row) else {
                continue;
            };
            let table = edge
                .table_path()
                .map_or_else(|| format!("edge[{n}]"), str::to_owned);
            if !seen.insert(table.clone()) {
                continue;
            }
            let last = edge_end(trial.source, edge);
            let add = |key: &str, value: String| trial.add(&format!("{table}.{key}"), last, value);
            let labelled = edge.labels.main.is_some() && edge.labels.at.is_none();
            if labelled && matches!(diagnostic.code(), Code::G005 | Code::G008) {
                out.extend(
                    (1..=3)
                        .filter_map(|leg: u8| add("label_at", leg.to_string()))
                        .map(|e| vec![e]),
                );
            }
            if edge.routing.lane.is_none() && edge.routing.via.is_none() {
                out.extend(
                    lanes(figure)
                        .into_iter()
                        .filter_map(|l| add("lane", l))
                        .map(|e| vec![e]),
                );
            }
        }
    }
    out
}

pub(super) fn title(edits: &[Edit]) -> String {
    let parts: Vec<String> = edits
        .iter()
        .map(|edit| {
            let (path, old) = (&edit.path, edit.old.as_deref().unwrap_or_default());
            let new = edit.value.as_deref().unwrap_or_default();
            match edit.op {
                EditOp::Set if path.rsplit('.').next() == Some(old) => {
                    format!("Rename {path} to {new}")
                }
                EditOp::Set => format!("Set {path} from {old} to {new}"),
                EditOp::Add => format!("Add {path} = {new}"),
                EditOp::Remove => format!("Remove {path} = {old}"),
            }
        })
        .collect();
    parts.join(" and ")
}

pub(super) fn offered(found: Vec<Found>) -> Vec<Fix> {
    let mut fixes: Vec<Fix> = Vec::new();
    for (edits, outcome) in found {
        if fixes.len() < MAX_OFFERED && fixes.iter().all(|f| f.edits() != edits) {
            let name = title(&edits);
            fixes.push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
    fixes
}
