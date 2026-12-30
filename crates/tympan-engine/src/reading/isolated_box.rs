//! W024 (`isolated-box`): "A box alone" ([reading rules RFC]).
//!
//! A leaf box in a diagram with edges that has no edge touching it or any enclosing container.
//! Pure function of [`Figure`]; measured only (never promoted).
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeSet;

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{BoxContentKind, Figure};
use tympan_model::id::{ItemRef, Name};

/// Finds indices of leaf boxes in a connected diagram with no edge on themselves or any ancestor.
fn isolated_indices(
    is_leaf_box: &[bool],
    parents: &[Option<usize>],
    edges: &[(usize, usize)],
) -> Vec<usize> {
    if edges.is_empty() {
        return Vec::new();
    }
    let mut connected = BTreeSet::new();
    for &(from, to) in edges {
        connected.insert(from);
        connected.insert(to);
    }
    let mut isolated = Vec::new();
    for (idx, &leaf) in is_leaf_box.iter().enumerate() {
        if !leaf {
            continue;
        }
        let mut reaches = false;
        let mut cursor = Some(idx);
        let mut steps = 0_usize;
        while let Some(at) = cursor {
            if connected.contains(&at) {
                reaches = true;
                break;
            }
            steps = steps.saturating_add(1);
            if steps > is_leaf_box.len() {
                break;
            }
            cursor = parents.get(at).copied().flatten();
        }
        if !reaches {
            isolated.push(idx);
        }
    }
    isolated
}

/// W024: leaf boxes with no incident edge (on themselves or any ancestor) in a diagram with edges.
pub(crate) fn findings(figure: &Figure) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
        || figure.edges.is_empty()
    {
        return Vec::new();
    }
    let index_of = |name: &Name| figure.boxes.iter().position(|b| b.name.value == *name);
    let is_leaf_box: Vec<bool> = figure
        .boxes
        .iter()
        .map(|decl| {
            decl.inside.container.is_none()
                && !decl.asks_words()
                && !decl.is_chart
                && !decl.is_key
                && decl.inside.kind != BoxContentKind::Ellipsis
        })
        .collect();
    let parents: Vec<Option<usize>> = figure
        .boxes
        .iter()
        .map(|decl| figure.parent_of(&decl.name.value).and_then(index_of))
        .collect();
    let edges: Vec<(usize, usize)> = figure
        .edges
        .iter()
        .filter_map(|edge| Some((index_of(&edge.from.value)?, index_of(&edge.to.value)?)))
        .collect();
    let isolated = isolated_indices(&is_leaf_box, &parents, &edges);
    let total = isolated.len();
    if total == 0 {
        return Vec::new();
    }
    let total_units = i32::try_from(total)
        .unwrap_or(i32::MAX)
        .saturating_mul(SUBUNITS_PER_UNIT);
    let mut found = Vec::with_capacity(total);
    for idx in isolated {
        let Some(decl) = figure.boxes.get(idx) else {
            continue;
        };
        let id = decl.name.value.as_str();
        let noun = if total == 1 { "box" } else { "boxes" };
        let mut diagnostic = Diagnostic::new(
            Code::W024,
            format!(
                "'{id}' has no edge joining it or any container around it ({total} isolated \
                 {noun}, limit 0). No cure was found."
            ),
        );
        diagnostic.subjects.push(figure.subject(
            Some(&ItemRef::Box(decl.name.value.clone())),
            &decl.name.path,
            decl.name.span,
        ));
        diagnostic.measurements.set("isolated", Units(total_units));
        diagnostic.measurements.set("limit", Units(0));
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent recursive oracle for isolated leaf boxes.
    fn oracle(
        is_leaf_box: &[bool],
        parents: &[Option<usize>],
        edges: &[(usize, usize)],
    ) -> Vec<usize> {
        if edges.is_empty() {
            return Vec::new();
        }
        fn has_edge(node: usize, parents: &[Option<usize>], edges: &[(usize, usize)]) -> bool {
            if edges.iter().any(|&(a, b)| a == node || b == node) {
                return true;
            }
            match parents[node] {
                Some(parent) => has_edge(parent, parents, edges),
                None => false,
            }
        }
        (0..is_leaf_box.len())
            .filter(|&i| is_leaf_box[i] && !has_edge(i, parents, edges))
            .collect()
    }

    #[test]
    fn agrees_with_independent_oracle_on_generated_trees() {
        let mut seed: u64 = 0x1501_a7ed_b0ce_0001;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        for _ in 0..500 {
            let n = 1 + (next() % 8);
            // Acyclic parents: parent of i is None or < i.
            let mut parents = vec![None; n];
            let mut has_child = vec![false; n];
            for (i, slot) in parents.iter_mut().enumerate().skip(1) {
                if next() % 3 == 0 {
                    let p = next() % i;
                    *slot = Some(p);
                    has_child[p] = true;
                }
            }
            let is_leaf: Vec<bool> = (0..n).map(|i| !has_child[i] && (next() % 5 != 0)).collect();
            let edge_count = next() % 6;
            let edges: Vec<(usize, usize)> =
                (0..edge_count).map(|_| (next() % n, next() % n)).collect();
            assert_eq!(
                isolated_indices(&is_leaf, &parents, &edges),
                oracle(&is_leaf, &parents, &edges)
            );
        }
    }
}
