//! The frames of a figure with `reveal`.

use std::collections::BTreeMap;

use crate::figure::Figure;
use crate::id::{ItemRef, Name};

/// The frame each box and edge of a figure is first in ([`Frames::in_figure`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frames {
    /// Of every box.
    pub boxes: BTreeMap<Name, u8>,
    /// Of every edge, in the figure's order.
    pub edges: Vec<u8>,
}

impl Frames {
    /// The frame each box and edge is first in ([frames RFC]); `None` if the figure states no
    /// `reveal`, and so is one picture. What a box holds is no earlier than the box, and an edge
    /// no earlier than both its ends, whatever they state.
    ///
    /// [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md
    #[must_use]
    pub fn in_figure(figure: &Figure) -> Option<Frames> {
        let stated = figure.boxes.iter().any(|b| b.reveal.is_some())
            || figure.edges.iter().any(|e| e.reveal.is_some());
        if !stated {
            return None;
        }
        let own = |name: &Name| {
            let decl = figure.box_named(name);
            decl.and_then(|b| b.reveal.as_ref()).map_or(1, |r| r.value)
        };
        let mut boxes: BTreeMap<Name, u8> = figure
            .boxes
            .iter()
            .map(|decl| {
                let name = &decl.name.value;
                let holders =
                    std::iter::successors(figure.parent_of(name), |of| figure.parent_of(of));
                // Containers are never deeper than the boxes there are.
                let most = holders.take(figure.boxes.len()).map(own).max();
                (name.clone(), own(name).max(most.unwrap_or(1)))
            })
            .collect();
        let edges = figure
            .edges
            .iter()
            .map(|edge| {
                let of = |name: &Name| boxes.get(name).copied().unwrap_or(1);
                let own = edge.reveal.as_ref().map_or(1, |r| r.value);
                own.max(of(&edge.from.value)).max(of(&edge.to.value))
            })
            .collect();
        // A callout is there with the box it is about.
        for callout in &figure.decor.callouts {
            let with = boxes.get(&callout.to.value).copied().unwrap_or(1);
            boxes.entry(callout.name.value.clone()).or_insert(with);
        }
        Some(Frames { boxes, edges })
    }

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
            ItemRef::Figure(_) | ItemRef::Step(_) | ItemRef::Sequence | ItemRef::Key(..) => 1,
        }
    }
}
