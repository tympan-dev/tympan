//! How the edges of two versions differ.

use super::{Value, Version, meaning, names, quoted, tables, value, whole};
use std::collections::BTreeSet;
use tympan_model::diag::{ChangeOp, SourceChange};

/// One written edge, expanded from an `[[edge]]` table whose `from` or `to` may be an array.
#[derive(Clone, Copy)]
struct ExpandedEdge<'a, 'i> {
    table_index: usize,
    table: Version<'a, 'i>,
    list_end: Option<(&'static str, usize)>,
    from: Option<Value<'a, 'i>>,
    to: Option<Value<'a, 'i>>,
}

impl<'a, 'i> ExpandedEdge<'a, 'i> {
    pub(super) fn path(self) -> String {
        match self.list_end {
            Some((key, idx)) => format!("edge[{}].{key}[{idx}]", self.table_index),
            None => format!("edge[{}]", self.table_index),
        }
    }

    pub(super) fn table_path(self) -> String {
        format!("edge[{}]", self.table_index)
    }

    /// `from -> to`, to say which edge came or went.
    pub(super) fn ends(self) -> String {
        let from = self
            .from
            .and_then(|v| v.get_ref().as_str())
            .unwrap_or_default();
        let to = self
            .to
            .and_then(|v| v.get_ref().as_str())
            .unwrap_or_default();
        format!("{from} -> {to}")
    }

    pub(super) fn value(self, key: &str) -> Option<Value<'a, 'i>> {
        match key {
            "from" => self.from,
            "to" => self.to,
            _ => value(self.table, key),
        }
    }
}

fn expanded_edges<'a, 'i>(of: Version<'a, 'i>) -> Vec<ExpandedEdge<'a, 'i>> {
    let mut out = Vec::new();
    for (table_index, table) in tables(of, "edge").into_iter().enumerate() {
        let from = value(table, "from");
        let to = value(table, "to");
        if let Some(items) = to.and_then(|v| v.get_ref().as_array()) {
            for (idx, item) in items.iter().enumerate() {
                out.push(ExpandedEdge {
                    table_index,
                    table,
                    list_end: Some(("to", idx)),
                    from,
                    to: Some(item),
                });
            }
        } else if let Some(items) = from.and_then(|v| v.get_ref().as_array()) {
            for (idx, item) in items.iter().enumerate() {
                out.push(ExpandedEdge {
                    table_index,
                    table,
                    list_end: Some(("from", idx)),
                    from: Some(item),
                    to,
                });
            }
        } else {
            out.push(ExpandedEdge {
                table_index,
                table,
                list_end: None,
                from,
                to,
            });
        }
    }
    out
}

fn edge_keys(old: ExpandedEdge<'_, '_>, new: ExpandedEdge<'_, '_>, found: &mut Vec<SourceChange>) {
    let mut all = names(Some(old.table));
    all.extend(names(Some(new.table)));
    let table_path = new.table_path();
    for key in all {
        let (a, b) = (old.value(&key), new.value(&key));
        let same = match (a, b) {
            (Some(a), Some(b)) => meaning(&key, a.get_ref()) == meaning(&key, b.get_ref()),
            _ => false,
        };
        if same {
            continue;
        }
        let op = match (a, b) {
            (None, _) => ChangeOp::Add,
            (_, None) => ChangeOp::Remove,
            _ => ChangeOp::Set,
        };
        let path = match (new.list_end, key.as_str()) {
            (Some((list_key, _)), k) if k == list_key => new.path(),
            _ => format!("{table_path}.{key}"),
        };
        let change = SourceChange {
            op,
            path,
            old: a.map(|a| quoted(old.table, a)),
            new: b.map(|b| quoted(new.table, b)),
        };
        if !found.contains(&change) {
            found.push(change);
        }
    }
}

/// The positions, among `old`, of the longest run that kept its order; the rest moved.
pub(super) fn in_order(old: &[usize]) -> BTreeSet<usize> {
    // The best run ending at each position: its length and the position before it.
    let mut best: Vec<(usize, Option<usize>)> = Vec::with_capacity(old.len());
    // For each length less one, the position of the smallest value a run of it ends on.
    let mut tails: Vec<usize> = Vec::new();
    for (i, v) in old.iter().enumerate() {
        let at = tails.partition_point(|&t| old.get(t).is_some_and(|w| w < v));
        let before = at.checked_sub(1).and_then(|p| tails.get(p)).copied();
        best.push((at.saturating_add(1), before));
        match tails.get_mut(at) {
            Some(tail) => *tail = i,
            None => tails.push(i),
        }
    }
    let mut kept = BTreeSet::new();
    let mut next = tails.last().copied();
    while let Some(i) = next {
        kept.extend(old.get(i).copied());
        next = best.get(i).and_then(|b| b.1);
    }
    kept
}

pub(super) fn edge_tables(
    old: Version<'_, '_>,
    new: Version<'_, '_>,
    edges: &[(Option<usize>, Option<usize>)],
    found: &mut Vec<SourceChange>,
) {
    let (a, b) = (expanded_edges(old), expanded_edges(new));
    let paired: Vec<usize> = edges.iter().filter_map(|&(was, is)| is.and(was)).collect();
    let kept = in_order(&paired);
    for &(was, is) in edges {
        let old_edge = was.and_then(|i| a.get(i).copied());
        let new_edge = is.and_then(|j| b.get(j).copied());
        match (old_edge, new_edge, was) {
            (Some(x), Some(y), Some(i)) => {
                let path = y.path();
                if !kept.contains(&i) {
                    let old_path = Some(x.path());
                    found.push(whole(ChangeOp::Move, path.clone(), old_path, Some(path)));
                }
                edge_keys(x, y, found);
            }
            (_, Some(y), _) => {
                found.push(whole(ChangeOp::Add, y.path(), None, Some(y.ends())));
            }
            (Some(x), _, _) => {
                found.push(whole(ChangeOp::Remove, x.path(), Some(x.ends()), None));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::in_order;

    #[test]
    fn edges_that_changed_places_are_told_from_edges_that_shifted() {
        assert_eq!(in_order(&[0, 1, 2]).len(), 3);
        assert_eq!(in_order(&[2, 0, 1]), BTreeSet::from([0, 1]));
        assert_eq!(in_order(&[1, 3, 4]).len(), 3);
    }
}
