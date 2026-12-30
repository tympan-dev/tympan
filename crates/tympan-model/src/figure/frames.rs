//! The frames of a figure with `reveal`.

use std::collections::BTreeMap;

use crate::id::{ItemRef, Name};

/// The frame each box and edge of a figure is first in ([`Figure::frames`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frames {
    /// Of every box.
    pub boxes: BTreeMap<Name, u8>,
    /// Of every edge, in the figure's order.
    pub edges: Vec<u8>,
}

impl Frames {
    /// How many frames there are: the last number.
    #[must_use]
    pub fn count(&self) -> u8 {
        let all = self.boxes.values().chain(&self.edges);
        all.copied().max().unwrap_or(1)
    }

    /// The first frame an item is in. The title, and what is not of a diagram, is in every one.
    #[must_use]
    pub fn of(&self, item: &ItemRef) -> u8 {
        match item {
            ItemRef::Box(name)
            | ItemRef::BoxLabel(name)
            | ItemRef::BoxNote(name)
            | ItemRef::Row(name, ..)
            | ItemRef::Chart(name, _) => self.boxes.get(name).copied().unwrap_or(1),
            ItemRef::Edge(n)
            | ItemRef::EdgeLabel(n)
            | ItemRef::EndLabel(n, _)
            | ItemRef::EdgeMark(n) => self.edges.get(*n).copied().unwrap_or(1),
            ItemRef::Figure | ItemRef::Step(_) | ItemRef::Sequence | ItemRef::Key(..) => 1,
        }
    }
}
