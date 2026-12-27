//! What differs between two sources ([diagnostics RFC, "What changed since an earlier
//! version"]): values, not bytes. Layout of the TOML, comments and the alignment of `areas` are
//! not differences. A value is quoted as it is written.
//!
//! [diagnostics RFC, "What changed since an earlier version"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#what-changed-since-an-earlier-version

use std::collections::{BTreeMap, BTreeSet};

use toml::Spanned;
use toml::de::{DeTable, DeValue};
use tympan_model::diag::{ChangeOp, SourceChange};

/// A table of one source, with the text its values are quoted from.
#[derive(Clone, Copy)]
struct Version<'a, 'i> {
    text: &'i str,
    table: &'a DeTable<'i>,
}

type Value<'a, 'i> = &'a Spanned<DeValue<'i>>;

/// The differences between `old` and `new`, two sources that both parse. `edges` pairs the
/// `[[edge]]` tables of the two by index: both for one edge in both, one alone for an edge that
/// is new or gone. It is in the order of the later source, the removed last.
#[must_use]
pub fn differences(
    old: &str,
    new: &str,
    edges: &[(Option<usize>, Option<usize>)],
) -> Vec<SourceChange> {
    // Both parsed as figures before this is asked, so neither can fail here.
    let (Ok(before), Ok(after)) = (DeTable::parse(old), DeTable::parse(new)) else {
        return Vec::new();
    };
    let before = Version {
        text: old,
        table: before.get_ref(),
    };
    let after = Version {
        text: new,
        table: after.get_ref(),
    };
    let mut found = Vec::new();
    let figure = (table(before, "figure"), table(after, "figure"));
    if let (Some(a), Some(b)) = figure {
        keys("figure", a, b, &mut found);
    }
    boxes(before, after, &mut found);
    edge_tables(before, after, edges, &mut found);
    elements(
        "key",
        "key",
        tables(before, "key"),
        tables(after, "key"),
        &mut found,
    );
    allows(before, after, &mut found);
    charts(before, after, &mut found);
    sequence(before, after, &mut found);
    found
}

fn table<'a, 'i>(of: Version<'a, 'i>, key: &str) -> Option<Version<'a, 'i>> {
    let table = value(of, key)?.get_ref().as_table()?;
    Some(Version {
        text: of.text,
        table,
    })
}

fn value<'a, 'i>(of: Version<'a, 'i>, key: &str) -> Option<Value<'a, 'i>> {
    of.table
        .iter()
        .find(|(k, _)| k.get_ref() == key)
        .map(|(_, v)| v)
}

fn names(of: Option<Version<'_, '_>>) -> BTreeSet<String> {
    of.map_or_else(BTreeSet::new, |of| {
        of.table
            .iter()
            .map(|(k, _)| k.get_ref().to_string())
            .collect()
    })
}

fn quoted(of: Version<'_, '_>, value: Value<'_, '_>) -> String {
    of.text.get(value.span()).unwrap_or_default().to_owned()
}

/// The values under each key of two tables that stand for one thing.
fn keys(path: &str, old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let mut all = names(Some(old));
    all.extend(names(Some(new)));
    for key in all {
        let (a, b) = (value(old, &key), value(new, &key));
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
        found.push(SourceChange {
            op,
            path: format!("{path}.{key}"),
            old: a.map(|a| quoted(old, a)),
            new: b.map(|b| quoted(new, b)),
        });
    }
}

/// A value without how it was written.
fn meaning(key: &str, value: &DeValue<'_>) -> String {
    match value {
        // The cells of `areas`, however they are aligned.
        DeValue::String(s) if key == "areas" => s
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        DeValue::String(s) => format!("s{s}"),
        DeValue::Integer(n) => number(n.as_str()),
        DeValue::Float(n) => number(n.as_str()),
        DeValue::Boolean(b) => format!("b{b}"),
        DeValue::Datetime(d) => format!("d{d}"),
        DeValue::Array(items) => {
            let items: Vec<String> = items.iter().map(|v| meaning(key, v.get_ref())).collect();
            format!("[{}]", items.join(","))
        }
        DeValue::Table(table) => {
            let entries: BTreeMap<&str, String> = table
                .iter()
                .map(|(k, v)| (k.get_ref().as_ref(), meaning(k.get_ref(), v.get_ref())))
                .collect();
            format!("{entries:?}")
        }
    }
}

/// `12`, `+12`, `12.0` and `1_2` are one number.
fn number(written: &str) -> String {
    let plain: String = written.chars().filter(|&c| c != '_' && c != '+').collect();
    let plain = if plain.contains('.') {
        plain.trim_end_matches('0').trim_end_matches('.')
    } else {
        &plain
    };
    format!("n{plain}")
}

fn whole(op: ChangeOp, path: String, old: Option<String>, new: Option<String>) -> SourceChange {
    SourceChange { op, path, old, new }
}

fn boxes(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let (a, b) = (table(old, "box"), table(new, "box"));
    let mut all = names(a);
    all.extend(names(b));
    for name in all {
        let path = format!("box.{name}");
        let was = a.and_then(|a| table(a, &name));
        let is = b.and_then(|b| table(b, &name));
        match (was, is) {
            (Some(was), Some(is)) => keys(&path, was, is, found),
            (None, _) => found.push(whole(ChangeOp::Add, path, None, None)),
            (_, None) => found.push(whole(ChangeOp::Remove, path, None, None)),
        }
    }
}

/// The tables of an array such as `[[edge]]`.
fn tables<'a, 'i>(of: Version<'a, 'i>, key: &str) -> Vec<Version<'a, 'i>> {
    let Some(array) = value(of, key).and_then(|v| v.get_ref().as_array()) else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(|v| v.get_ref().as_table())
        .map(|table| Version {
            text: of.text,
            table,
        })
        .collect()
}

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
    fn path(self) -> String {
        match self.list_end {
            Some((key, idx)) => format!("edge[{}].{key}[{idx}]", self.table_index),
            None => format!("edge[{}]", self.table_index),
        }
    }

    fn table_path(self) -> String {
        format!("edge[{}]", self.table_index)
    }

    /// `from -> to`, to say which edge came or went.
    fn ends(self) -> String {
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

    fn value(self, key: &str) -> Option<Value<'a, 'i>> {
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
fn in_order(old: &[usize]) -> BTreeSet<usize> {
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

fn edge_tables(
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

/// The settings of each chart: its own keys, those of `y`, and its series, lines, bands and
/// marks. The rows of a data table are compared as data, not as source.
fn charts(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let (a, b) = (table(old, "chart"), table(new, "chart"));
    let mut all = names(a);
    all.extend(names(b));
    for name in all {
        let path = format!("chart.{name}");
        let was = a.and_then(|a| table(a, &name));
        let is = b.and_then(|b| table(b, &name));
        let (was, is) = match (was, is) {
            (Some(was), Some(is)) => (was, is),
            (None, _) => {
                found.push(whole(ChangeOp::Add, path, None, None));
                continue;
            }
            (_, None) => {
                found.push(whole(ChangeOp::Remove, path, None, None));
                continue;
            }
        };
        let mut keys_of = names(Some(was));
        keys_of.extend(names(Some(is)));
        for key in keys_of {
            let path = format!("{path}.{key}");
            match key.as_str() {
                "series" | "lines" | "bands" | "marks" => {
                    elements(&path, &key, tables(was, &key), tables(is, &key), found);
                }
                "spans" | "points" => {
                    timeline_items(&path, tables(was, &key), tables(is, &key), found);
                }
                _ => match (table(was, &key), table(is, &key)) {
                    (Some(_), Some(_)) if key == "data" => {}
                    (Some(x), Some(y)) => keys(&path, x, y, found),
                    _ => one_key(&path, &key, was, is, found),
                },
            }
        }
    }
}

/// One key of two tables that stand for one thing.
fn one_key(
    path: &str,
    key: &str,
    old: Version<'_, '_>,
    new: Version<'_, '_>,
    found: &mut Vec<SourceChange>,
) {
    let (a, b) = (value(old, key), value(new, key));
    let op = match (a, b) {
        (Some(a), Some(b)) if meaning(key, a.get_ref()) == meaning(key, b.get_ref()) => return,
        (Some(_), Some(_)) => ChangeOp::Set,
        (None, Some(_)) => ChangeOp::Add,
        (Some(_), None) => ChangeOp::Remove,
        (None, None) => return,
    };
    // A data table written out is data, whatever stood there before.
    let said = |of, v: Option<Value<'_, '_>>| {
        v.filter(|v| key != "data" || v.get_ref().as_str().is_some())
            .map(|v| quoted(of, v))
    };
    found.push(whole(op, path.to_owned(), said(old, a), said(new, b)));
}

/// What of a `series`, line, band or mark says which it is.
fn known_by<'a, 'i>(kind: &str, of: Version<'a, 'i>) -> Option<(&'static str, Value<'a, 'i>)> {
    let keys: &[&'static str] = match kind {
        "series" => &["column"],
        "lines" => &["label", "y", "x"],
        "bands" => &["label", "y", "x"],
        "key" => &["label", "color", "style", "border", "shape"],
        _ => &["label", "x"],
    };
    keys.iter()
        .find_map(|&key| value(of, key).map(|v| (key, v)))
}

/// The `spans` or `points` of a timeline: matched by stated `id`, else among unnamed items by
/// `(lane, label)` in order.
fn timeline_items(
    path: &str,
    old: Vec<Version<'_, '_>>,
    new: Vec<Version<'_, '_>>,
    found: &mut Vec<SourceChange>,
) {
    let stated_id = |of: Version<'_, '_>| value(of, "id").map(|v| meaning("id", v.get_ref()));
    let lane_label = |of: Version<'_, '_>| {
        if value(of, "id").is_some() {
            return None;
        }
        let lane = value(of, "lane").map(|v| meaning("lane", v.get_ref()))?;
        let label = value(of, "label").map(|v| meaning("label", v.get_ref()))?;
        Some((lane, label))
    };
    let mut pairs: Vec<Option<usize>> = vec![None; new.len()];
    let mut free: BTreeSet<usize> = (0..old.len()).collect();
    // Round 0: stated `id`.
    for (&is, pair) in new.iter().zip(&mut pairs) {
        let Some(id) = stated_id(is) else {
            continue;
        };
        if let Some(i) = free
            .iter()
            .copied()
            .find(|&i| old.get(i).and_then(|&was| stated_id(was)).as_deref() == Some(id.as_str()))
        {
            free.remove(&i);
            *pair = Some(i);
        }
    }
    // Round 1: unnamed items matched by `(lane, label)` in source order.
    for (&is, pair) in new.iter().zip(&mut pairs) {
        if pair.is_some() {
            continue;
        }
        let Some(key) = lane_label(is) else {
            continue;
        };
        if let Some(i) = free
            .iter()
            .copied()
            .find(|&i| old.get(i).and_then(|&was| lane_label(was)) == Some(key.clone()))
        {
            free.remove(&i);
            *pair = Some(i);
        }
    }
    let name = |of: Version<'_, '_>| {
        value(of, "id")
            .or_else(|| value(of, "label"))
            .map(|v| quoted(of, v))
    };
    for (j, (&is, pair)) in new.iter().zip(&pairs).enumerate() {
        let item_path = format!("{path}[{j}]");
        match pair.and_then(|i| old.get(i)) {
            Some(&was) => keys(&item_path, was, is, found),
            None => found.push(whole(ChangeOp::Add, item_path, None, name(is))),
        }
    }
    for i in free {
        if let Some(&was) = old.get(i) {
            found.push(whole(
                ChangeOp::Remove,
                format!("{path}[{i}]"),
                name(was),
                None,
            ));
        }
    }
}

fn said(of: Version<'_, '_>) -> String {
    let entries: BTreeMap<&str, String> = of
        .table
        .iter()
        .map(|(k, v)| (k.get_ref().as_ref(), meaning(k.get_ref(), v.get_ref())))
        .collect();
    format!("{entries:?}")
}

/// The elements of one of a chart's lists. A series is the one of the same column. A line,
/// band or mark is the one that says the same, else the one of the same label, else of the same
/// place in the list.
fn elements(
    path: &str,
    kind: &str,
    old: Vec<Version<'_, '_>>,
    new: Vec<Version<'_, '_>>,
    found: &mut Vec<SourceChange>,
) {
    let identity = |of: Version<'_, '_>| {
        known_by(kind, of).map(|(key, v)| format!("{key}={}", meaning(key, v.get_ref())))
    };
    let mut pairs: Vec<Option<usize>> = vec![None; new.len()];
    let mut free: BTreeSet<usize> = (0..old.len()).collect();
    for round in 0..3 {
        for (j, (&is, pair)) in new.iter().zip(&mut pairs).enumerate() {
            if pair.is_some() {
                continue;
            }
            let like = |&i: &usize| {
                old.get(i).is_some_and(|&was| match round {
                    0 => said(was) == said(is),
                    1 => identity(was) == identity(is),
                    _ => kind != "series" && i == j,
                })
            };
            if let Some(i) = free.iter().copied().find(like) {
                free.remove(&i);
                *pair = Some(i);
            }
        }
    }
    // An element that came or went is named by what says which it is.
    let name = |of: Version<'_, '_>| {
        known_by(kind, of).map(|(key, v)| match key {
            "column" | "label" => quoted(of, v),
            _ => format!("{key} = {}", quoted(of, v)),
        })
    };
    for (j, (&is, pair)) in new.iter().zip(&pairs).enumerate() {
        let path = format!("{path}[{j}]");
        match pair.and_then(|i| old.get(i)) {
            Some(&was) => keys(&path, was, is, found),
            None => found.push(whole(ChangeOp::Add, path, None, name(is))),
        }
    }
    for i in free {
        if let Some(&was) = old.get(i) {
            found.push(whole(
                ChangeOp::Remove,
                format!("{path}[{i}]"),
                name(was),
                None,
            ));
        }
    }
}

/// The lifelines of a sequence, and its steps line by line: a line that came, went or changed
/// places, each with its number among the steps.
fn sequence(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let (Some(a), Some(b)) = (table(old, "sequence"), table(new, "sequence")) else {
        return;
    };
    one_key("sequence", "lifelines", a, b, found);
    let lines = |of| {
        value(of, "steps")
            .and_then(|v| v.get_ref().as_str())
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (was, is) = (lines(a), lines(b));
    // For each later line, the earlier one that says the same, alike ones in their order.
    let mut free: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, line) in was.iter().enumerate().rev() {
        free.entry(line).or_default().push(i);
    }
    let pairs: Vec<Option<usize>> = is
        .iter()
        .map(|line| free.get_mut(line.as_str()).and_then(Vec::pop))
        .collect();
    let paired: Vec<usize> = pairs.iter().copied().flatten().collect();
    let kept = in_order(&paired);
    let path = |n: usize| format!("sequence.steps[{n}]");
    for (j, (line, pair)) in is.iter().zip(&pairs).enumerate() {
        match pair {
            None => found.push(whole(ChangeOp::Add, path(j), None, Some(line.clone()))),
            Some(i) if !kept.contains(i) => {
                let old = Some(path(*i));
                found.push(whole(ChangeOp::Move, path(j), old, Some(path(j))));
            }
            Some(_) => {}
        }
    }
    let mut gone: Vec<usize> = free.into_values().flatten().collect();
    gone.sort_unstable();
    for i in gone {
        found.push(whole(ChangeOp::Remove, path(i), was.get(i).cloned(), None));
    }
}

/// Exceptions have no identity but what they say: one that differs is one gone and one new.
fn allows(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let (a, b) = (tables(old, "allow"), tables(new, "allow"));
    let only = |mine: &[Version<'_, '_>], theirs: &[Version<'_, '_>]| {
        let mut theirs: Vec<String> = theirs.iter().map(|&t| said(t)).collect();
        let mut alone = Vec::new();
        for (i, &table) in mine.iter().enumerate() {
            let what = said(table);
            match theirs.iter().position(|t| *t == what) {
                Some(at) => drop(theirs.swap_remove(at)),
                None => alone.push(i),
            }
        }
        alone
    };
    for i in only(&a, &b) {
        found.push(whole(ChangeOp::Remove, format!("allow[{i}]"), None, None));
    }
    for i in only(&b, &a) {
        found.push(whole(ChangeOp::Add, format!("allow[{i}]"), None, None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_of_the_text_is_no_difference() {
        let old = "[figure]\nareas = \"\"\"\na    b\n\"\"\"\ngap = 12\n";
        let new = "# said again\n[figure]\ngap=12.0\nareas = \"a b\"\n";
        assert_eq!(differences(old, new, &[]), []);
    }

    #[test]
    fn edges_that_changed_places_are_told_from_edges_that_shifted() {
        assert_eq!(in_order(&[0, 1, 2]).len(), 3);
        assert_eq!(in_order(&[2, 0, 1]), BTreeSet::from([0, 1]));
        assert_eq!(in_order(&[1, 3, 4]).len(), 3);
    }

    #[test]
    fn timeline_spans_match_by_id_or_lane_and_label() {
        let old = r#"[figure]
title = "Plan"
[chart.move]
kind = "timeline"
lanes = ["Bakers", "Shop"]
spans = [
  { id = "first", lane = "Bakers", label = "First", from = "2027-01-01", to = "2027-01-10" },
  { lane = "Shop", label = "Stock", from = "2027-02-01", to = "2027-02-10" },
]
"#;
        let new = r#"[figure]
title = "Plan"
[chart.move]
kind = "timeline"
lanes = ["Bakers", "Shop"]
spans = [
  { id = "extra", lane = "Bakers", label = "Extra", from = "2027-01-01", to = "2027-01-05" },
  { id = "first", lane = "Bakers", label = "First", from = "2027-01-01", to = "2027-01-15" },
  { lane = "Shop", label = "Stock", from = "2027-02-01", to = "2027-02-20" },
]
"#;
        let found = differences(old, new, &[]);
        assert_eq!(found.len(), 3, "{found:?}");
        assert_eq!(found[0].op, ChangeOp::Add);
        assert_eq!(found[0].path, "chart.move.spans[0]");
        assert_eq!(found[1].op, ChangeOp::Set);
        assert_eq!(found[1].path, "chart.move.spans[1].to");
        assert_eq!(found[2].op, ChangeOp::Set);
        assert_eq!(found[2].path, "chart.move.spans[2].to");
    }
}
