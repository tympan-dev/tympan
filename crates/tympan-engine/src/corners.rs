//! A figure that paints across the round corner of a box is not drawn (K009): the checker takes
//! the inside of a border to be a rectangle.
//!
//! K009 is about what a box holds. What a neighbour paints over a corner is the fault of where
//! the two stand, which the checker sees and says better; K009 is said of it only where the
//! checker lets the figure pass, as where an exception covers the overlap, so that such ink is
//! never drawn across a border.

use std::collections::BTreeMap;

use tympan_kernel::Scene;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;

use crate::meets;

/// The boxes whose corner is crossed, one diagnostic each.
pub(crate) struct Crossed {
    /// By what the box holds itself.
    pub own: Vec<Diagnostic>,
    /// Only by what another paints over it.
    pub foreign: Vec<Diagnostic>,
}

/// Whether the item is the box `frame` or in it, at whatever depth.
fn holds(scene: &Scene, frame: usize, item: usize) -> bool {
    let mut at = Some(item);
    // No chain of parents is longer than there are items.
    for _ in 0..=scene.items.len() {
        match at {
            Some(n) if n == frame => return true,
            Some(n) => at = scene.items.get(n).and_then(|i| i.parent),
            None => return false,
        }
    }
    false
}

/// Every box whose corner is crossed. Where the box is a container with a padding of its own,
/// that padding is what is pointed at and what the message would have.
pub(crate) fn crossed(figure: &Figure, kit: &Kit, placed: &Placed) -> Crossed {
    let scene = placed.scene();
    let (own, others): (Vec<_>, Vec<_>) = meets::corners(scene, placed.drawing())
        .into_iter()
        .partition(|&(what, frame)| holds(scene, frame, what));
    // Each box once: by the first thing found across its corner.
    let by_frame = |crossings: Vec<(usize, usize)>| {
        let mut boxes = BTreeMap::new();
        for (what, frame) in crossings {
            boxes.entry(frame).or_insert(what);
        }
        boxes
    };
    let own = by_frame(own);
    let mut foreign = by_frame(others);
    foreign.retain(|frame, _| !own.contains_key(frame));
    Crossed {
        own: said(figure, kit, placed, own, true),
        foreign: said(figure, kit, placed, foreign, false),
    }
}

fn said(
    figure: &Figure,
    kit: &Kit,
    placed: &Placed,
    boxes: BTreeMap<usize, usize>,
    own_content: bool,
) -> Vec<Diagnostic> {
    boxes
        .into_iter()
        .filter_map(|(n, what)| match placed.items().get(n) {
            Some(ItemRef::Box(name)) => Some((name, placed.items().get(what)?)),
            _ => None,
        })
        .map(|(name, what)| {
            let decl = figure.box_named(name);
            let own = decl
                .filter(|_| own_content)
                .and_then(|b| b.inside.container.as_ref())
                .and_then(|c| c.grid.padding.as_ref());
            let style = decl.and_then(|b| match &b.look.style {
                Some(name) => kit.box_style(name.value.as_str()),
                None => Some(&kit.boxes.container),
            });
            let border = decl.and_then(|b| kit.border(b.look.border.as_ref()?.value.as_str()));
            let least = own.zip(style).and_then(|(padding, style)| {
                let stroke = border.and_then(|b| b.stroke).unwrap_or(style.stroke);
                padding.value.past_corner(style.radius, stroke)
            });
            let mut message = if own_content {
                format!("What '{name}' holds is drawn across the round corner of its border")
            } else {
                let other = figure.report_id(what);
                format!("'{other}' is drawn across the round corner of the border of '{name}'")
            };
            match least {
                Some(least) => {
                    message.push_str("; write `");
                    message.push_str(&least.written());
                    message.push_str("` or more.");
                }
                None if own_content => {
                    message.push_str(". Give it more padding, or a smaller radius.");
                }
                None => message.push_str(". Move the two apart."),
            }
            let mut diagnostic = Diagnostic::new(Code::K009, message);
            let item = ItemRef::Box(name.clone());
            let subject = match (own, decl) {
                (Some(padding), _) => {
                    Some(figure.subject(Some(&item), &padding.path, padding.span))
                }
                (None, Some(decl)) => {
                    Some(figure.subject(Some(&item), &decl.name.path, decl.name.span))
                }
                (None, None) => None,
            };
            diagnostic.subjects.extend(subject);
            diagnostic
        })
        .collect()
}
