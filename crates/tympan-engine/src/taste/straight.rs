//! Lines that step aside or miss a box's middle, and the `align_with` that cures them.

use super::*;

/// Whether an edge steps aside and goes on: two bends, leaving and arriving the same way.
pub(super) fn steps_aside(points: &[[Units; 2]]) -> bool {
    let way = |from: &[Units; 2], to: &[Units; 2]| {
        let [x0, y0] = from.map(|u| u.0);
        let [x1, y1] = to.map(|u| u.0);
        (
            x1.saturating_sub(x0).signum(),
            y1.saturating_sub(y0).signum(),
        )
    };
    let [a, b, c, d] = points else {
        return false;
    };
    way(a, b) == way(c, d)
}

pub(super) fn word(align: Align) -> &'static str {
    match align {
        Align::Center => "center",
        Align::Start => "start",
        Align::End => "end",
        Align::Stretch => "stretch",
    }
}

/// Whether `after` has the edge straight, no edge bent more than it was, and nothing larger.
pub(super) fn straighter(before: &Placed, after: &Placed, edge: usize) -> bool {
    let (was, is) = (bends(before), bends(after));
    let kept = is.len() == was.len()
        && is
            .iter()
            .zip(&was)
            .all(|(&(n, now), &(m, had))| n == m && now <= had && (n != edge || now == 0));
    let (old, new): (Size, Size) = (canvas_of(before), canvas_of(after));
    kept && new.width.0 <= old.width.0
        && new.height.0 <= old.height.0
        && crossed(after).len() <= crossed(before).len()
}

/// Builds the TOML value and edits to set `align_with` on `decl` for `axis` (`"x"` or `"y"`),
/// removing any conflicting `offset` or conflicting `align` on that axis.
pub(super) fn align_with_edits(
    source: &str,
    decl: &tympan_model::figure::BoxDecl,
    x_target: Option<&Name>,
    y_target: Option<&Name>,
) -> Option<(String, Vec<Edit>)> {
    let existing = decl.geometry.align_with.as_ref();
    let final_x = x_target.or_else(|| existing.and_then(|a| a.x.as_ref()).map(|l| &l.value));
    let final_y = y_target.or_else(|| existing.and_then(|a| a.y.as_ref()).map(|l| &l.value));
    let mut parts = Vec::new();
    if let Some(x) = final_x {
        parts.push(format!("x = \"{}\"", x.as_str()));
    }
    if let Some(y) = final_y {
        parts.push(format!("y = \"{}\"", y.as_str()));
    }
    if parts.is_empty() {
        return None;
    }
    let value = format!("{{ {} }}", parts.join(", "));
    let name = decl.name.value.as_str();
    let mut edits = Vec::new();
    if let Some(off) = &decl.geometry.offset {
        edits.push(unassign(source, &off.path, off.span)?);
    }
    if let Some(al) = &decl.geometry.align {
        let written = source.get(al.span.start()..al.span.end()).unwrap_or("");
        let scalar = !written.trim_start().starts_with('[');
        let both_center = al.value.x == Align::Center && al.value.y == Align::Center;
        let x_conflicts =
            final_x.is_some() && (scalar || both_center || al.value.x != Align::Center);
        let y_conflicts =
            final_y.is_some() && (scalar || both_center || al.value.y != Align::Center);
        if x_conflicts || y_conflicts {
            let keep_x = if x_conflicts {
                Align::Center
            } else {
                al.value.x
            };
            let keep_y = if y_conflicts {
                Align::Center
            } else {
                al.value.y
            };
            if keep_x == Align::Center && keep_y == Align::Center {
                edits.push(unassign(source, &al.path, al.span)?);
            } else {
                let replacement = format!("[\"{}\", \"{}\"]", word(keep_x), word(keep_y));
                edits.push(assign(
                    source,
                    &al.path,
                    Some(al.span),
                    decl.label.span.end(),
                    replacement,
                )?);
            }
        }
    }
    let after = decl.label.span.end();
    edits.push(assign(
        source,
        &format!("box.{name}.align_with"),
        existing.map(|a| a.span),
        after,
        value.clone(),
    )?);
    Some((format!("align_with = {value}"), edits))
}

/// Tried `align_with` cure for a Z-stepped edge (`W028`, formerly `W006`): aligns one of its
/// boxes so the edge runs straight while leaving everything else no worse. Never emits a pixel
/// `offset`.
pub(crate) fn align_with_cure(
    figure: &Figure,
    placed: &Placed,
    edge_idx: usize,
    points: &[[Units; 2]],
    tries: &mut Tries<'_>,
) -> Option<(Name, String, Vec<Edit>, Size)> {
    let edge = figure.edges.get(edge_idx)?;
    // What the author placed by hand is as meant.
    let by_hand = edge.routing.lane.is_some()
        || edge.routing.via.is_some()
        || edge.from_end.port.is_some()
        || edge.to_end.port.is_some();
    if by_hand || !steps_aside(points) {
        return None;
    }
    let all = routes(placed);
    let ends_of = |n: usize, pts: &[[Units; 2]]| {
        let e = figure.edges.get(n)?;
        let side = |from: &[Units; 2], to: &[Units; 2]| {
            let [x0, y0] = from.map(|u| u.0);
            let [x1, y1] = to.map(|u| u.0);
            (
                x1.saturating_sub(x0).signum(),
                y1.saturating_sub(y0).signum(),
            )
        };
        let (first, second) = (pts.first()?, pts.get(1)?);
        let (last, before) = (pts.last()?, pts.iter().rev().nth(1)?);
        Some([
            (&e.from.value, side(first, second)),
            (&e.to.value, side(last, before)),
        ])
    };
    let sides: Vec<_> = all.iter().filter_map(|(n, p)| ends_of(*n, p)).collect();
    // A side that several edges share spreads them: a step there is how they are told apart.
    let shared = |of: (&Name, (i32, i32))| sides.iter().flatten().filter(|&&s| s == of).count() > 1;
    let crowded = ends_of(edge_idx, points).is_none_or(|ends| ends.into_iter().any(shared));
    if crowded {
        return None;
    }
    // The edge leaves sideways or downwards; the boxes move across it.
    let level = points
        .first()
        .zip(points.get(1))
        .is_some_and(|(a, b)| a.get(1) == b.get(1));
    let ends: [(&Name, &Name); 2] = [
        (&edge.to.value, &edge.from.value),
        (&edge.from.value, &edge.to.value),
    ];
    ends.into_iter().find_map(|(name, other)| {
        let decl = figure.box_named(name)?;
        let (x_target, y_target) = if level {
            (None, Some(other))
        } else {
            (Some(other), None)
        };
        let (what, edits) = align_with_edits(tries.source, decl, x_target, y_target)?;
        let after = tries.run(&edits)?;
        straighter(placed, &after, edge_idx).then(|| (name.clone(), what, edits, canvas_of(&after)))
    })
}

/// The least two centres are apart for a line between them to be seen to miss one.
pub(super) const SEEN: i64 = 2 * 1024;

/// A straight edge between boxes whose centres are a little apart: how far the centre of `to`
/// is from that of `from`, across the line, and whether the line is level.
pub(super) struct Off {
    pub(super) edge: usize,
    pub(super) apart: i64,
    pub(super) level: bool,
}

/// Where the line of each straight edge misses the middle of one of its boxes by enough to be
/// seen and by less than a quarter of the narrower box: further off is another arrangement.
pub(super) fn off_middle(figure: &Figure, placed: &Placed) -> Vec<Off> {
    let boxes: BTreeMap<&Name, Rect> = (placed.scene().items.iter().zip(placed.items().iter()))
        .filter_map(|(item, what)| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            Some((name, item.rect))
        })
        .collect();
    let shapes: BTreeMap<&Name, BoxShape> = placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
            (OpKind::Outline { shape, .. }, Some(ItemRef::Box(name))) => Some((name, *shape)),
            _ => None,
        })
        .collect();
    let off = |(edge, points): &(usize, Vec<[Units; 2]>)| {
        let decl = figure.edges.get(*edge)?;
        let [[x0, y0], [_, y1]] = points.as_slice() else {
            return None;
        };
        let level = y0 == y1;
        let line = i64::from(if level { y0.0 } else { x0.0 });
        let across = |name: &Name| {
            let r = *boxes.get(name)?;
            let shape = shapes.get(name).copied().unwrap_or(BoxShape::Rectangle);
            let side = if level { Edge::Right } else { Edge::Top };
            let (low, high) = if level { (r.y0, r.y1) } else { (r.x0, r.x1) };
            let extent = i64::from(high).saturating_sub(i64::from(low));
            let middle = match shape.span(r, side) {
                OutlineSpan::All(a, b) => i64::from(a).saturating_add(i64::from(b)) >> 1,
                OutlineSpan::Point(at) => i64::from(at),
                OutlineSpan::Nothing => i64::from(low).saturating_add(i64::from(high)) >> 1,
            };
            Some((middle, extent))
        };
        let (from, one) = across(&decl.from.value)?;
        let (to, other) = across(&decl.to.value)?;
        let apart = to.saturating_sub(from);
        let missed = |middle: i64| middle.saturating_sub(line).saturating_abs() >= SEEN;
        // A row is met at its middle, wherever in its box it is.
        let at_row = decl.from_end.row.is_some() || decl.to_end.row.is_some();
        (decl.from.value != decl.to.value
            && !at_row
            && (missed(from) || missed(to))
            && apart.saturating_abs() >= SEEN
            && apart.saturating_abs() <= one.min(other) >> 2)
            .then_some(Off {
                edge: *edge,
                apart,
                level,
            })
    };
    routes(placed).iter().filter_map(off).collect()
}

/// W017: a straight line that meets one box in the middle and the other off it, though
/// `align_with` brings both middles into line and leaves everything else no worse. Never emits a
/// pixel `offset`.
pub(super) fn off_centre(
    figure: &Figure,
    placed: &Placed,
    tries: &mut Tries<'_>,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let off = off_middle(figure, placed);
    for &Off {
        edge: n,
        apart,
        level,
    } in &off
    {
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        // What the author placed by hand is as meant.
        if edge.routing.lane.is_some()
            || edge.routing.via.is_some()
            || edge.from_end.port.is_some()
            || edge.to_end.port.is_some()
        {
            continue;
        }
        let ends = [
            (&edge.to.value, &edge.from.value),
            (&edge.from.value, &edge.to.value),
        ];
        let fix = ends.into_iter().find_map(|(name, other)| {
            let decl = figure.box_named(name)?;
            let (x_target, y_target) = if level {
                (None, Some(other))
            } else {
                (Some(other), None)
            };
            let (what, edits) = align_with_edits(tries.source, decl, x_target, y_target)?;
            let after = tries.run(&edits)?;
            let still = off_middle(figure, &after);
            let better = still.iter().all(|o| o.edge != n)
                && still.len() < off.len()
                && no_worse(placed, &after);
            better.then(|| (name.clone(), what, edits, canvas_of(&after)))
        });
        let Some((name, what, edits, canvas)) = fix else {
            continue;
        };
        let item = ItemRef::Edge(n);
        let mut diagnostic = Diagnostic::new(
            Code::W017,
            format!(
                "'{}' runs straight between boxes whose middles are {} units apart, so it meets \
                 one off its middle: {what} on box '{}' brings them into line.",
                figure.report_id(&item),
                number(i32::try_from(apart.saturating_abs()).unwrap_or(i32::MAX)),
                name.as_str()
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &figure.edge_path(n), edge.span));
        diagnostic.fixes.push(Fix::tried(
            format!("Set {what} on box '{}'", name.as_str()),
            edits,
            0,
            Some(canvas),
        ));
        found.push(diagnostic);
    }
    found
}
