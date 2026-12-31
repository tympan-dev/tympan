//! Frames ([frames RFC]): the figure is laid out once, and each earlier frame is that scene
//! without the items of later frames, checked like any other. The layout never learns of them.
//!
//! [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md

use tympan_kernel::{Curve, Curved, Finding, Rule, Scene, Shape};
use tympan_model::diag::FrameSummary;
use tympan_model::drawing::Drawing;
use tympan_model::figure::{Figure, Frames};
use tympan_model::id::ItemRef;

/// A frame's scene, and what in the whole each of its items and exceptions is.
struct Part {
    scene: Scene,
    items: Vec<usize>,
    allows: Vec<usize>,
}

/// The whole scene without the items of frames after `frame`; `of` is the frame of each item. An
/// exception stays if all it is about is there.
fn part(whole: &Scene, of: &[u8], frame: u8) -> Part {
    let items: Vec<usize> = (0..whole.items.len())
        .filter(|&n| of.get(n).is_none_or(|&first| first <= frame))
        .collect();
    let mut place = vec![None; whole.items.len()];
    for (new, &old) in items.iter().enumerate() {
        if let Some(slot) = place.get_mut(old) {
            *slot = Some(new);
        }
    }
    let at = |old: usize| place.get(old).copied().flatten();
    // An edge is there with its segments, which share its frame.
    let mut edge_place = Vec::with_capacity(whole.edges.len());
    let mut edges = Vec::new();
    for edge in &whole.edges {
        let ends = (at(edge.from), at(edge.to), at(edge.first));
        edge_place.push(match ends {
            (Some(from), Some(to), Some(first)) => {
                let mut kept = *edge;
                (kept.from, kept.to, kept.first) = (from, to, first);
                edges.push(kept);
                Some(edges.len().saturating_sub(1))
            }
            _ => None,
        });
    }
    let kept = items
        .iter()
        .filter_map(|&old| whole.items.get(old))
        .map(|item| {
            let mut item = *item;
            item.parent = item.parent.and_then(at);
            item.edge = item.edge.and_then(|e| edge_place.get(e).copied().flatten());
            item
        })
        .collect();
    let mut allows = Vec::new();
    let mut excepted = Vec::new();
    for (n, allow) in whole.allows.iter().enumerate() {
        let (a, b) = (at(allow.a), allow.b.map(at));
        if let (Some(a), None | Some(Some(_))) = (a, b) {
            let mut allow = *allow;
            (allow.a, allow.b) = (a, b.flatten());
            excepted.push(allow);
            allows.push(n);
        }
    }
    let strokes = whole
        .strokes
        .iter()
        .filter_map(|stroke| {
            let mut stroke = *stroke;
            if let Some(parent) = stroke.parent {
                stroke.parent = Some(at(parent)?);
            }
            Some(stroke)
        })
        .collect();
    Part {
        scene: Scene {
            canvas: whole.canvas,
            clearance: whole.clearance,
            items: kept,
            edges,
            allows: excepted,
            strokes,
            groups: whole.groups.clone(),
            curved: curved(&whole.curved, at),
        },
        items,
        allows,
    }
}

/// The curves and outlines whose items are all there, with those items at their places.
fn curved(whole: &Curved, at: impl Fn(usize) -> Option<usize>) -> Curved {
    let mut kept = whole.clone();
    kept.curves = whole
        .curves
        .iter()
        .filter_map(|line| {
            Some(Curve {
                item: at(line.item)?,
                from: at(line.from)?,
                to: at(line.to)?,
                ..*line
            })
        })
        .collect();
    kept.shapes = whole
        .shapes
        .iter()
        .filter_map(|shape| {
            Some(Shape {
                item: at(shape.item)?,
                ..*shape
            })
        })
        .collect();
    kept
}

/// Runs `check` on the scene of each frame before the last, which is the whole scene, and gives
/// what the frames find that `found` of the whole does not, in the whole's numbering, each with
/// the first frame it is found in. `None` if a frame's scene is not one the checker admits.
pub(crate) fn earlier(
    whole: &Scene,
    of: &[u8],
    count: u8,
    found: &[Finding],
    check: &mut dyn FnMut(Scene) -> Option<Vec<Finding>>,
) -> Option<Vec<(u8, Finding)>> {
    let mut more: Vec<(u8, Finding)> = Vec::new();
    for frame in 1..count {
        let part = part(whole, of, frame);
        let findings = check(part.scene)?;
        for mut finding in findings {
            let of_whole = |list: &[usize], n: usize| list.get(n).copied().unwrap_or(n);
            finding.a = if finding.rule == Rule::UnusedAllow {
                of_whole(&part.allows, finding.a)
            } else {
                of_whole(&part.items, finding.a)
            };
            finding.b = finding.b.map(|b| of_whole(&part.items, b));
            if !found.contains(&finding) && !more.iter().any(|(_, had)| *had == finding) {
                more.push((frame, finding));
            }
        }
    }
    Some(more)
}

/// What of a drawing has appeared by `frame`; `of` is the frame of each item. An entry is there
/// with the first of its items, which all share a frame.
pub(crate) fn drawing_of(whole: &Drawing, of: &[u8], frame: u8) -> Drawing {
    let mut part = whole.clone();
    part.ops.retain(|op| {
        let first = of.get(op.items().start);
        first.is_none_or(|&first| first <= frame)
    });
    part
}

/// For each frame the ids that first appear in it, the boxes' and then the edges', in the order
/// written; `None` for a figure that states no `reveal`.
pub(crate) fn summary(figure: &Figure) -> Option<Vec<FrameSummary>> {
    let frames = Frames::in_figure(figure)?;
    let summary = |frame: u8| {
        let boxes = figure.boxes.iter().map(|b| &b.name.value);
        let boxes = boxes
            .filter(|name| frames.boxes.get(*name) == Some(&frame))
            .map(|name| name.as_str().to_owned());
        let edges = (0..figure.edges.len())
            .filter(|&n| frames.edges.get(n) == Some(&frame))
            .map(|n| figure.report_id(&ItemRef::Edge(n)));
        FrameSummary {
            frame,
            new: boxes.chain(edges).collect(),
        }
    };
    Some((1..=frames.count()).map(summary).collect())
}

#[cfg(test)]
mod tests;
