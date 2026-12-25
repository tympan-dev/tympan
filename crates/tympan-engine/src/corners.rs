//! A figure that paints across the round corner of a box is not drawn (K009): the checker takes
//! the inside of a border to be a rectangle.

use std::collections::BTreeSet;

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;

use crate::meets;

/// One diagnostic for each box whose corner is crossed. Where the box is a container with a
/// padding of its own, that padding is what is pointed at and what the message would have.
pub(crate) fn crossed(figure: &Figure, kit: &Kit, placed: &Placed) -> Vec<Diagnostic> {
    let boxes: BTreeSet<usize> = meets::corners(placed.scene(), placed.drawing())
        .into_iter()
        .map(|(_, frame)| frame)
        .collect();
    boxes
        .into_iter()
        .filter_map(|n| match placed.items().get(n) {
            Some(ItemRef::Box(name)) => Some(name),
            _ => None,
        })
        .map(|name| {
            let decl = figure.box_named(name);
            let own = decl
                .and_then(|b| b.container.as_ref())
                .and_then(|c| c.grid.padding.as_ref());
            let style = decl.and_then(|b| match &b.style {
                Some(name) => kit.box_style(name.value.as_str()),
                None => Some(&kit.container),
            });
            let border = decl.and_then(|b| kit.border(b.border.as_ref()?.value.as_str()));
            let least = own.zip(style).and_then(|(padding, style)| {
                let stroke = border.and_then(|b| b.stroke).unwrap_or(style.stroke);
                padding.value.past_corner(style.radius, stroke)
            });
            let mut message =
                format!("What '{name}' holds is drawn across the round corner of its border");
            match least {
                Some(least) => {
                    message.push_str("; write `");
                    message.push_str(&least.written());
                    message.push_str("` or more.");
                }
                None => message.push_str(". Give it more padding, or a smaller radius."),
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
