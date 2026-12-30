//! The tasks and milestones of the lanes, and what each comes after.

use super::dates::{Dates, when};
use super::{tables, words};
use crate::read::{Table, slug};
use crate::sink::{Sink, list, meant, quote};
use std::collections::{BTreeMap, BTreeSet};
use tympan_model::diag::Code;
use tympan_model::span::{Located, Span};
use tympan_model::timeline::{Extent, Item, Lane, MAX_ARROWS, MAX_ITEMS};

/// An item as written, before `after` is looked up.
pub(super) struct Asked {
    item: Item,
    after: Vec<Located<String>>,
}

/// `spans` and `points`, in the order the file writes them, with `after` looked up and checked.
pub(super) fn items(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    lanes: Option<&[Lane]>,
    dates: &mut Dates,
) -> Option<Vec<Item>> {
    let shared = ["id", "lane", "label", "color", "after"];
    let spans = tables(
        sink,
        table,
        "spans",
        &[&shared[..], &["from", "to"]].concat(),
    );
    let points = tables(sink, table, "points", &[&shared[..], &["at"]].concat());
    let (spans, points) = (spans?, points?);
    let count = spans.len().saturating_add(points.len());
    if count > MAX_ITEMS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{} has {count} spans and points; a timeline takes at most {MAX_ITEMS}.",
                    table.path
                )
            },
        );
        return None;
    }
    let mut written: Vec<(&Table<'_, '_>, bool)> = spans
        .iter()
        .map(|t| (t, true))
        .chain(points.iter().map(|t| (t, false)))
        .collect();
    written.sort_by_key(|(t, _)| t.span);
    let mut asked = Vec::new();
    let mut whole = true;
    for (inner, span) in written {
        match item(sink, inner, span, lanes, dates) {
            Some(read) => asked.push(read),
            None => whole = false,
        }
    }
    if !whole {
        return None;
    }
    named(sink, table, lanes?, &mut asked)?;
    let mut items = looked_up(sink, table, asked)?;
    if ringed(sink, table, &items) {
        return None;
    }
    after_but_earlier(sink, table, &items);
    for item in &mut items {
        item.after.sort_by_key(|&(n, _)| n);
    }
    Some(items)
}

/// One of `spans` or of `points`.
pub(super) fn item(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    span: bool,
    lanes: Option<&[Lane]>,
    dates: &mut Dates,
) -> Option<Asked> {
    let stated = table.optional_name(sink, "id");
    let color = table.color_key(sink, "color");
    let label = words(sink, table, "its words");
    let lane = table
        .require(sink, "lane", "the name of its lane")
        .and_then(|field| {
            let text = field.text(sink)?;
            let lanes = lanes?;
            let found = lanes.iter().position(|l| l.name.value == text);
            if found.is_none() {
                let names = || lanes.iter().map(|l| l.name.value.as_str());
                let near = meant(text, names());
                let after = if near.is_empty() {
                    format!("; the lanes are {}.", list(names()))
                } else {
                    near
                };
                field.error(sink, Code::S013, || {
                    format!(
                        "{} = {} is no lane of this timeline{after}",
                        field.path,
                        quote(text)
                    )
                });
            }
            found
        });
    let extent = if span {
        let mut end = |key: &str, what: &str| {
            let field = table.require(sink, key, what)?;
            when(sink, &field, dates)
        };
        let from = end("from", "its first date");
        let to = end("to", "its last date");
        let (from, to) = (from?, to?);
        if to.ends <= from.begins {
            let message = format!(
                "{}: it runs from {} to {}, which is no stretch of time. `to` is the last date \
                 it holds, or for numbers and times the end.",
                table.path, from.written.value, to.written.value
            );
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&to.written.path),
                to.written.span,
                || message,
            );
            return None;
        }
        Extent::Span { from, to }
    } else {
        let field = table.require(sink, "at", "its date")?;
        Extent::Point {
            at: when(sink, &field, dates)?,
        }
    };
    let after = after(sink, table);
    Some(Asked {
        item: Item {
            id: String::new(),
            stated,
            span: table.span,
            lane: lane?,
            label: label?,
            color,
            extent,
            after: Vec::new(),
        },
        after: after?,
    })
}

/// `after = "first"` or `after = ["first", "second"]`.
pub(super) fn after(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Located<String>>> {
    let Some(field) = table.get("after") else {
        return Some(Vec::new());
    };
    let elements = if field.node.value.as_str().is_some() {
        vec![field]
    } else {
        field.array(sink, "an id or an array of ids")?
    };
    let all: Vec<_> = elements
        .iter()
        .map(|element| {
            let text = element.text(sink)?;
            Some(Located::new(
                text.to_owned(),
                element.node.span,
                element.path.clone(),
            ))
        })
        .collect();
    all.into_iter().collect()
}

/// Gives each item its id: the one stated, each once, or one made of its lane and words.
pub(super) fn named(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    lanes: &[Lane],
    asked: &mut [Asked],
) -> Option<()> {
    let mut stated = BTreeSet::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut whole = true;
    for one in asked {
        let item = &mut one.item;
        if let Some(id) = &item.stated {
            if !stated.insert(id.value.clone()) {
                let message = format!("{}: two items have the id '{}'.", id.path, id.value);
                sink.error(
                    Code::S006,
                    table.id.as_deref(),
                    Some(&id.path),
                    id.span,
                    || message,
                );
                whole = false;
            }
            item.id = id.value.as_str().to_owned();
            continue;
        }
        let lane = lanes.get(item.lane).map_or("", |l| l.name.value.as_str());
        let name = format!("{}.{}", slug(lane), slug(&item.label.value));
        let n = seen.entry(name.clone()).or_default();
        *n = n.saturating_add(1);
        item.id = if *n == 1 { name } else { format!("{name}~{n}") };
    }
    whole.then_some(())
}

/// The items that each `after` names (S012), none of them itself or twice (S013).
fn looked_up(sink: &mut Sink, table: &Table<'_, '_>, asked: Vec<Asked>) -> Option<Vec<Item>> {
    let ids: BTreeMap<&str, usize> = asked
        .iter()
        .enumerate()
        .filter_map(|(n, one)| Some((one.item.stated.as_ref()?.value.as_str(), n)))
        .collect();
    let mut found = Vec::new();
    let mut arrows = 0_usize;
    let mut whole = true;
    for (n, one) in asked.iter().enumerate() {
        let mut before: Vec<(usize, Span)> = Vec::new();
        for name in &one.after {
            let wrong = match ids.get(name.value.as_str()) {
                None => {
                    let near = meant(&name.value, ids.keys().copied());
                    let after = if near.is_empty() {
                        "; give the earlier item an `id`, and name that.".to_owned()
                    } else {
                        near
                    };
                    let message = format!(
                        "{} = {} is the id of no item{after}",
                        name.path,
                        quote(&name.value)
                    );
                    Some((Code::S012, message))
                }
                Some(&at) if at == n => Some((
                    Code::S013,
                    format!("{}: '{}' cannot come after itself.", name.path, name.value),
                )),
                Some(&at) if before.iter().any(|&(had, _)| had == at) => Some((
                    Code::S013,
                    format!("{} names '{}' a second time.", name.path, name.value),
                )),
                Some(&at) => {
                    before.push((at, name.span));
                    None
                }
            };
            if let Some((code, message)) = wrong {
                sink.error(
                    code,
                    table.id.as_deref(),
                    Some(&name.path),
                    name.span,
                    || message,
                );
                whole = false;
            }
        }
        arrows = arrows.saturating_add(before.len());
        found.push(before);
    }
    if arrows > MAX_ARROWS {
        sink.error(
            Code::S016,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{} has {arrows} names in its `after`; a timeline draws at most {MAX_ARROWS} \
                     arrows.",
                    table.path
                )
            },
        );
        whole = false;
    }
    whole.then(|| {
        asked
            .into_iter()
            .zip(found)
            .map(|(one, after)| Item { after, ..one.item })
            .collect()
    })
}

/// Reports one ring of items each of which comes after the next (S013), if there is one.
fn ringed(sink: &mut Sink, table: &Table<'_, '_>, items: &[Item]) -> bool {
    // Takes away, again and again, the items that come after nothing left: what stays is on a
    // ring or behind one.
    let mut left: BTreeSet<usize> = (0..items.len()).collect();
    loop {
        let free: Vec<usize> = left
            .iter()
            .copied()
            .filter(|&n| {
                items
                    .get(n)
                    .is_none_or(|i| i.after.iter().all(|(b, _)| !left.contains(b)))
            })
            .collect();
        if free.is_empty() {
            break;
        }
        for n in free {
            left.remove(&n);
        }
    }
    // Going back from one of those comes round.
    let Some(&start) = left.first() else {
        return false;
    };
    let mut path = vec![start];
    let ring = loop {
        let last = path.last().and_then(|&n| items.get(n));
        let next = last.and_then(|i| i.after.iter().find(|(b, _)| left.contains(b)));
        let Some(&(next, span)) = next else {
            return false;
        };
        if let Some(at) = path.iter().position(|&n| n == next) {
            break (path.split_off(at), span);
        }
        path.push(next);
    };
    let (ring, span) = ring;
    let names = ring
        .iter()
        .rev()
        .filter_map(|&n| items.get(n))
        .map(|i| i.id.as_str());
    let message = format!(
        "These items each come after another of them, in a ring: {}. Take one `after` out.",
        list(names)
    );
    sink.error(
        Code::S013,
        table.id.as_deref(),
        Some(&table.path),
        span,
        || message,
    );
    true
}

/// S031: an item said to come after another whose dates, as written, deny it: all that its
/// first date names is over before the earlier item ends. Work to the twelfth and a milestone on
/// the twelfth deny nothing. Whether a figure is refused for its order is decided here and
/// nowhere else.
fn after_but_earlier(sink: &mut Sink, table: &Table<'_, '_>, items: &[Item]) {
    for later in items {
        for &(n, span) in &later.after {
            let Some(earlier) = items.get(n) else {
                continue;
            };
            let (starts, when) = match &later.extent {
                Extent::Span { from, .. } => ("begins", from),
                Extent::Point { at } => ("is", at),
            };
            // A span holds its last date, so a date that reaches as far is not before its end.
            // A milestone stands at the start of its date, so a date that reaches past that
            // start is not before it.
            let agrees = match &earlier.extent {
                Extent::Span { .. } => when.ends >= earlier.ends(),
                Extent::Point { .. } => when.begins >= earlier.ends() || when.ends > earlier.ends(),
            };
            if agrees {
                continue;
            }
            // A date is a day or longer; a time of day and a number are instants.
            let on = if when.ends > when.begins { "on" } else { "at" };
            let dated = &when.written.value;
            // A date holds all of its day, month or year; a time or a number is an instant.
            let ends = match &earlier.extent {
                Extent::Span { to, .. } if to.ends > to.begins => {
                    format!("runs to the end of {}", to.written.value)
                }
                Extent::Span { to, .. } => format!("runs to {}", to.written.value),
                Extent::Point { at } => format!("is on {}", at.written.value),
            };
            let message = format!(
                "'{}' is said to come after '{}', but it {starts} {on} {dated} and '{}' {ends}. \
                 Move a date, or take '{}' out of `after`.",
                later.id, earlier.id, earlier.id, earlier.id
            );
            sink.error(
                Code::S031,
                Some(&format!(
                    "{}.{}",
                    table.id.as_deref().unwrap_or_default(),
                    later.id
                )),
                Some(&table.path),
                span,
                || message,
            );
        }
    }
}
