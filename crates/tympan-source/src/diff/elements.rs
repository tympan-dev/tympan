//! How the elements known by an id or a name differ: of charts, timelines and sequences.

use super::edges::in_order;
use super::{Value, Version, keys, meaning, names, quoted, table, tables, value, whole};
use std::collections::{BTreeMap, BTreeSet};
use tympan_model::diag::{ChangeOp, SourceChange};

/// The settings of each chart: its own keys, those of `y`, and its series, lines, bands and
/// marks. The rows of a data table are compared as data, not as source.
pub(super) fn charts(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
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

/// Whether two elements are the same one, by the test of the round.
fn alike(
    kind: &str,
    round: i32,
    (was, is): (Version<'_, '_>, Version<'_, '_>),
    place: bool,
) -> bool {
    let identity = |of: Version<'_, '_>| {
        known_by(kind, of).map(|(key, v)| format!("{key}={}", meaning(key, v.get_ref())))
    };
    match round {
        0 => said(was) == said(is),
        1 => identity(was) == identity(is),
        _ => kind != "series" && place,
    }
}

/// The elements of one of a chart's lists. A series is the one of the same column. A line,
/// band or mark is the one that says the same, else the one of the same label, else of the same
/// place in the list.
pub(super) fn elements(
    path: &str,
    kind: &str,
    old: Vec<Version<'_, '_>>,
    new: Vec<Version<'_, '_>>,
    found: &mut Vec<SourceChange>,
) {
    let mut pairs: Vec<Option<usize>> = vec![None; new.len()];
    let mut free: BTreeSet<usize> = (0..old.len()).collect();
    // By what they say, then by what they are known by, then by their place.
    for round in 0..3 {
        for (j, (&is, pair)) in new.iter().zip(&mut pairs).enumerate() {
            if pair.is_some() {
                continue;
            }
            let like = |&i: &usize| {
                old.get(i)
                    .is_some_and(|&was| alike(kind, round, (was, is), i == j))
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
pub(super) fn sequence(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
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
pub(super) fn allows(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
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
