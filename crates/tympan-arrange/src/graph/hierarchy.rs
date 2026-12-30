//! Which boxes each container arranges, and the edges between them.

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::figure::{Areas, FigureParts, RankHint, UnarrangedFigure};
use tympan_model::id::Name;

use super::ContainerProblem;
use crate::score::SiblingEdge;

struct LiftedEdge {
    from: Name,
    to: Name,
    directed: bool,
    from_slot: Option<usize>,
    to_slot: Option<usize>,
}

/// Extracts all containers (innermost-first post-order, figure last) from `unarranged`.
#[must_use]
pub(crate) fn extract_hierarchy(unarranged: &UnarrangedFigure) -> Vec<ContainerProblem> {
    let parts = &unarranged.parts;
    let hierarchy = Hierarchy::of(parts);
    let rank_of: BTreeMap<Name, RankHint> = parts
        .boxes
        .iter()
        .filter_map(|b| {
            b.arranging
                .rank
                .as_ref()
                .map(|r| (b.name.value.clone(), r.value))
        })
        .collect();

    let lifted = lift(parts, &hierarchy.parent_of);
    let order = hierarchy.post_order();

    let mut problems = Vec::with_capacity(order.len());
    for owner in order {
        let children = hierarchy.children(owner.as_ref()).to_vec();
        let ranks = children
            .iter()
            .map(|c| rank_of.get(c).copied())
            .collect::<Vec<_>>();
        let raw_edges = lifted.get(&owner).map_or(&[][..], Vec::as_slice);
        let edges = sibling_edges(&children, raw_edges);
        let zone_groups = zone_groups(parts, &children);
        let prior = match &owner {
            None if unarranged.has_figure_areas => Some(parts.grid.areas.value.clone()),
            None => None,
            Some(c) => hierarchy.prior_of.get(c).cloned(),
        };
        problems.push(ContainerProblem {
            owner,
            children,
            ranks,
            edges,
            zone_groups,
            prior,
        });
    }
    problems
}

/// Who is inside whom, from `container.grid.areas` and `holds`.
struct Hierarchy {
    parent_of: BTreeMap<Name, Name>,
    container_children: BTreeMap<Name, Vec<Name>>,
    prior_of: BTreeMap<Name, Areas>,
    /// Every box with no container parent.
    top_children: Vec<Name>,
}

impl Hierarchy {
    fn of(parts: &FigureParts) -> Hierarchy {
        let mut parent_of: BTreeMap<Name, Name> = BTreeMap::new();
        let mut container_children: BTreeMap<Name, Vec<Name>> = BTreeMap::new();
        let mut prior_of: BTreeMap<Name, Areas> = BTreeMap::new();

        // Collect declared container memberships from both existing `container.grid.areas` and `holds`.
        for decl in &parts.boxes {
            let mut kids = Vec::new();
            let mut seen = BTreeSet::new();
            if let Some(container) = &decl.inside.container {
                prior_of.insert(decl.name.value.clone(), container.grid.areas.value.clone());
                for area in container.grid.areas.value.areas() {
                    if seen.insert(area.name.clone()) {
                        kids.push(area.name.clone());
                    }
                }
            }
            for held in &decl.arranging.holds {
                if seen.insert(held.value.clone()) {
                    kids.push(held.value.clone());
                }
            }
            if !kids.is_empty() {
                for kid in &kids {
                    parent_of
                        .entry(kid.clone())
                        .or_insert_with(|| decl.name.value.clone());
                }
                container_children.insert(decl.name.value.clone(), kids);
            }
        }

        // Top-level children: every box with no container parent.
        let mut top_children = Vec::new();
        for decl in &parts.boxes {
            if !parent_of.contains_key(&decl.name.value) {
                top_children.push(decl.name.value.clone());
            }
        }

        Hierarchy {
            parent_of,
            container_children,
            prior_of,
            top_children,
        }
    }

    fn children<'a>(&'a self, owner: Option<&Name>) -> &'a [Name] {
        match owner {
            None => &self.top_children,
            Some(c) => self
                .container_children
                .get(c)
                .map_or(&[][..], Vec::as_slice),
        }
    }

    /// Post-order traversal: innermost containers first, figure last.
    fn post_order(&self) -> Vec<Option<Name>> {
        let mut order: Vec<Option<Name>> = Vec::new();
        let mut visited: BTreeSet<Option<Name>> = BTreeSet::new();
        let mut stack: Vec<(Option<Name>, bool)> = vec![(None, false)];
        while let Some((node, expanded)) = stack.pop() {
            if expanded {
                order.push(node);
                continue;
            }
            if !visited.insert(node.clone()) {
                continue;
            }
            stack.push((node.clone(), true));
            for kid in self.children(node.as_ref()).iter().rev() {
                if self.container_children.contains_key(kid) {
                    stack.push((Some(kid.clone()), false));
                }
            }
        }
        order
    }
}

/// Map `(box_name, slot_id) -> 0-based row index` so lifted edges know vertical port order.
fn slot_index(parts: &FigureParts) -> BTreeMap<(Name, String), usize> {
    let mut slot_index: BTreeMap<(Name, String), usize> = BTreeMap::new();
    for decl in &parts.boxes {
        if let Some(slots) = &decl.inside.slots {
            for (r, row) in slots.rows.iter().enumerate() {
                if let tympan_model::figure::SlotRow::Item { id: Some(id), .. } = &row.value {
                    slot_index.insert((decl.name.value.clone(), id.as_str().to_owned()), r);
                }
            }
        }
        if let Some(table) = &decl.inside.table {
            for (r, row) in table.rows().enumerate() {
                slot_index.insert((decl.name.value.clone(), row.name.value.clone()), r);
            }
        }
    }
    slot_index
}

/// Lifts every edge to its lowest common ancestor container.
fn lift(
    parts: &FigureParts,
    parent_of: &BTreeMap<Name, Name>,
) -> BTreeMap<Option<Name>, Vec<LiftedEdge>> {
    let slot_index = slot_index(parts);
    let mut lifted: BTreeMap<Option<Name>, Vec<LiftedEdge>> = BTreeMap::new();
    for edge in &parts.edges {
        if edge.from.value == edge.to.value {
            continue;
        }
        let chain_a = ancestor_chain(&edge.from.value, parent_of);
        let chain_b = ancestor_chain(&edge.to.value, parent_of);
        if let Some((owner, child_a, child_b)) = lowest_common_pair(&chain_a, &chain_b) {
            let directed = !edge.look.quiet;
            let from_slot = edge.from_end.row.as_ref().and_then(|r| {
                slot_index
                    .get(&(edge.from.value.clone(), r.value.clone()))
                    .copied()
            });
            let to_slot = edge.to_end.row.as_ref().and_then(|r| {
                slot_index
                    .get(&(edge.to.value.clone(), r.value.clone()))
                    .copied()
            });
            lifted.entry(owner).or_default().push(LiftedEdge {
                from: child_a,
                to: child_b,
                directed,
                from_slot,
                to_slot,
            });
        }
    }
    lifted
}

/// The lifted edges of one container as pairs of its children, none twice.
fn sibling_edges(children: &[Name], lifted: &[LiftedEdge]) -> Vec<SiblingEdge> {
    let mut edges = Vec::new();
    for le in lifted {
        if let (Some(from), Some(to)) = (
            children.iter().position(|c| c == &le.from),
            children.iter().position(|c| c == &le.to),
        ) && from != to
        {
            let e = SiblingEdge {
                from,
                to,
                directed: le.directed,
                from_slot: le.from_slot,
                to_slot: le.to_slot,
            };
            if !edges.contains(&e) {
                edges.push(e);
            }
        }
    }
    edges
}

/// The `[zone.*]`s with two or more members among `children`.
fn zone_groups(parts: &FigureParts, children: &[Name]) -> Vec<Vec<usize>> {
    let mut zone_groups = Vec::new();
    for zone in &parts.decor.zones {
        let members: Vec<usize> = zone
            .over
            .iter()
            .filter_map(|m| children.iter().position(|c| c == &m.value))
            .collect();
        if members.len() >= 2 {
            zone_groups.push(members);
        }
    }
    zone_groups
}

/// Returns `[root_child, ..., node]` from outermost container downward.
fn ancestor_chain(node: &Name, parent_of: &BTreeMap<Name, Name>) -> Vec<Name> {
    let mut chain = vec![node.clone()];
    let mut cur = node;
    let mut seen = BTreeSet::new();
    seen.insert(cur.clone());
    while let Some(p) = parent_of.get(cur) {
        if !seen.insert(p.clone()) {
            break;
        }
        chain.push(p.clone());
        cur = p;
    }
    chain.reverse();
    chain
}

/// Finds the lowest common container and its two distinct child ancestors for `a` and `b`.
fn lowest_common_pair(a: &[Name], b: &[Name]) -> Option<(Option<Name>, Name, Name)> {
    let mut i = 0usize;
    while i < a.len() && i < b.len() && a.get(i) == b.get(i) {
        i = i.saturating_add(1);
    }
    let child_a = a.get(i)?.clone();
    let child_b = b.get(i)?.clone();
    let owner = if i == 0 {
        None
    } else {
        a.get(i.saturating_sub(1)).cloned()
    };
    Some((owner, child_a, child_b))
}
