//! The snapped drawing as a scene, to be checked again.

use std::collections::BTreeMap;

use tympan_kernel::geom::intersects;
use tympan_kernel::{Item, Role, Scene};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::geom::Rect;

use super::heads::plan;
use super::ink::{clipped, grown, symbol_ink, text_ink, union};
use super::route::strips;
use super::scale::Scale;
use super::{ExportError, HALF, PIXEL};

/// What the text and the box of each item paint, on the grid.
struct Painted {
    /// The ink of each symbol, by its item.
    symbols: BTreeMap<usize, Rect>,
    /// The ink of each label, by item.
    ink: BTreeMap<usize, Rect>,
    /// The inside of the border of each box, by item.
    inside: BTreeMap<usize, Rect>,
}

fn painted(scene: &Scene, drawing_px: &Drawing) -> Painted {
    let mut inside = BTreeMap::new();
    let mut symbols = BTreeMap::new();
    for op in &drawing_px.ops {
        if let OpKind::Rect { rect, stroke, .. } | OpKind::Outline { rect, stroke, .. } = &op.kind {
            let border = stroke.map_or(0, |s| s.width);
            // The first is the box's frame.
            inside
                .entry(op.item)
                .or_insert_with(|| grown(*rect, border.saturating_neg()));
        } else if let Some(ink) = symbol_ink(op) {
            // Only interior icons (container icons on a `Role::Label` item, or leaf icons painted
            // after their box's frame) count as symbols inside a box; custom shape outlines and
            // z-layer -1 zone backdrops enclose their contents and are audited via `K011`.
            let is_label_icon = scene
                .items
                .get(op.item)
                .is_some_and(|it| it.role == Role::Label);
            if is_label_icon || inside.contains_key(&op.item) {
                symbols.insert(op.item, ink);
            }
        }
    }
    Painted {
        ink: text_ink(&drawing_px.ops),
        symbols,
        inside,
    }
}

/// The scene of the snapped drawing, to be checked again. `scene` and `drawing` are the figure's
/// own; `drawing_px` is [`super::snapped_figure`] of that drawing for the same size.
///
/// - A box is its snapped rectangle, and every segment, bend and arrowhead what the snapped
///   drawing paints; a container's symbol is its rectangle and whatever it paints past it.
/// - A label's `rect` is the ink of its moved and scaled text, rounded outward. Its room is its
///   snapped slot, widened by what can part ink and slot: up to one pixel of the two
///   roundings, and above and below up to a half more, by which the letters are fitted to the
///   grid (`fit_near` of the kernel). It is never past the inside of its box's border, so text
///   pushed onto a border is G004.
/// - The clearance is rounded down to whole pixels: two boxes that kept it keep that much.
///
/// # Errors
///
/// As [`snapped`].
pub fn snapped_scene(
    scene: &Scene,
    drawing: &Drawing,
    drawing_px: &Drawing,
    pixels: i32,
) -> Result<Scene, ExportError> {
    let scale = Scale::new(drawing.width, drawing.height, pixels)?;
    let plan = plan(drawing, &scale)?;
    let painted = painted(scene, drawing_px);
    let mut items: Vec<Item> = scene
        .items
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let rect = scale.rect(item.rect);
            if item.role != Role::Label {
                // A box keeps the inside of the border it is painted with.
                let slot = match painted.inside.get(&n) {
                    Some(&inner) if item.role == Role::Box => clipped(rect, inner),
                    _ => rect,
                };
                return Item {
                    rect,
                    slot,
                    ..*item
                };
            }
            // A symbol's strokes are snapped to whole pixels and its origin moved to one, so
            // it may paint past its rectangle scaled.
            let ink = match (painted.ink.get(&n), painted.symbols.get(&n)) {
                (Some(&text), _) => text,
                (None, Some(&symbol)) => union(rect, symbol),
                (None, None) => rect,
            };
            let slot = scale.rect(item.slot);
            let mut near = grown(slot, PIXEL);
            near.y0 = near.y0.saturating_sub(HALF);
            near.y1 = near.y1.saturating_add(HALF);
            let mut room = union(slot, clipped(ink, near));
            if let Some(inner) = item.parent.and_then(|p| painted.inside.get(&p)) {
                room = clipped(room, *inner);
            }
            Item {
                rect: ink,
                slot: room,
                ..*item
            }
        })
        .collect();
    part_rooms(scene, &mut items);
    for (n, op) in drawing.ops.iter().enumerate() {
        if let (OpKind::Route { .. }, Some(line)) = (&op.kind, plan.lines.get(&n)) {
            for (i, rect) in strips(line, op) {
                put(&mut items, i, rect);
            }
        }
        if let Some(head) = plan.heads.get(&n) {
            let bounds = head.points.iter().map(|p| Rect {
                x0: p.x,
                y0: p.y,
                x1: p.x,
                y1: p.y,
            });
            if let Some(rect) = bounds.reduce(union) {
                put(&mut items, op.item, rect);
            }
        }
    }
    let curved = super::curved::curved(scene, drawing_px, &mut items, &scale);
    let clearance = Scale::scaled(
        scene.clearance,
        i128::from(pixels),
        i128::from(drawing.width),
    );
    Ok(Scene {
        canvas: scale.rect(scene.canvas),
        clearance: clearance.saturating_mul(PIXEL),
        items,
        edges: scene.edges.clone(),
        allows: scene.allows.clone(),
        // Charts and sequences fill strokes from their snapped drawing; group kinds carry over.
        strokes: Vec::new(),
        groups: scene.groups.clone(),
        curved,
    })
}

/// Two labels' rooms that were one above the other and apart, a label's and a note's, can come
/// to overlap by a fraction of a pixel though their inks stay apart: the boundary between them
/// is then drawn between the two inks. Inks that meet are left to meet, which is G005.
fn part_rooms(scene: &Scene, items: &mut [Item]) {
    let labels: Vec<usize> = (0..items.len())
        .filter(|&n| scene.items.get(n).is_some_and(|i| i.role == Role::Label))
        .collect();
    for &i in &labels {
        for &j in &labels {
            let (Some(a), Some(b)) = (scene.items.get(i), scene.items.get(j)) else {
                continue;
            };
            let (upper, lower) = (union(a.rect, a.slot), union(b.rect, b.slot));
            if i == j || upper.y1 > lower.y0 {
                continue;
            }
            let (Some(&above), Some(&below)) = (items.get(i), items.get(j)) else {
                continue;
            };
            let room = |item: Item| union(item.rect, item.slot);
            if above.rect.y1 > below.rect.y0 || !intersects(room(above), room(below)) {
                continue;
            }
            let boundary = below.slot.y0.max(above.rect.y1).min(below.rect.y0);
            if let Some(item) = items.get_mut(i) {
                item.slot.y1 = boundary.max(item.slot.y0);
            }
            if let Some(item) = items.get_mut(j) {
                item.slot.y0 = boundary.min(item.slot.y1);
            }
        }
    }
}

/// Gives a line's or a head's item its snapped rectangle. Lines a stage states as strokes, not
/// items, name the box that holds them, which keeps its own.
fn put(items: &mut [Item], n: usize, rect: Rect) {
    if let Some(item) = items
        .get_mut(n)
        .filter(|item| matches!(item.role, Role::Segment | Role::Mark))
    {
        item.rect = rect;
        item.slot = rect;
    }
}
