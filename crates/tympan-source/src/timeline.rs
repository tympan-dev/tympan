//! `[chart.<id>]` with `kind = "timeline"` ([timelines RFC]).
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md#source

use std::collections::{BTreeMap, BTreeSet};

use toml::de::DeValue;
use tympan_model::chart::{Number, TimeForm, days_from_civil};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};
use tympan_model::timeline::{
    Axis, Day, Extent, Item, Lane, MAX_ARROWS, MAX_ITEMS, MAX_LANES, Period, Timeline, When,
};

use crate::boxes::located_point;
use crate::chart::{DAY, date, why_no_date};
use crate::read::{Field, Table, slug};
use crate::sink::{Sink, list, meant, quote};

/// The most reference lines or bands.
const MOST_OF_A_KIND: usize = 16;

/// The keys of a timeline.
const KEYS: [&str; 9] = [
    "kind", "subtitle", "lanes", "spans", "points", "x", "lines", "bands", "size",
];

/// Whether a chart's table says it is a timeline.
pub(crate) fn is_one(table: &Table<'_, '_>) -> bool {
    table
        .get("kind")
        .is_some_and(|kind| kind.node.value.as_str() == Some("timeline"))
}

/// What has been read of the dates of one timeline: all are dates or all numbers, and the times
/// of day have one offset or none.
#[derive(Default)]
struct Dates {
    /// Whether the first was a date, and as what it was written.
    first: Option<(bool, String)>,
    offset: Option<(Option<i16>, String)>,
    finest: Option<TimeForm>,
}

/// Reads a timeline. `None` when it cannot be read; the reasons are in the sink.
pub(crate) fn timeline(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    name: Located<Name>,
) -> Option<Timeline> {
    table.known_keys(sink, &KEYS, |key, _| {
        matches!(
            key,
            "series" | "data" | "y" | "marks" | "stack" | "panels" | "horizontal" | "names"
        )
        .then(|| ": a timeline takes none; take this out.".to_owned())
    });
    let mut dates = Dates::default();
    let subtitle = table.string(sink, "subtitle");
    let size = crate::chart::size(sink, table);
    let lanes = lanes(sink, table);
    let axis = axis(sink, table, &mut dates);
    let items = items(sink, table, lanes.as_deref(), &mut dates);
    let lines = lines(sink, table, &mut dates);
    let bands = bands(sink, table, &mut dates);
    let (lanes, axis, items, lines, bands) = (lanes?, axis?, items?, lines?, bands?);
    if items.is_empty() {
        sink.error(
            Code::S004,
            table.id.as_deref(),
            Some(&table.path),
            table.span,
            || {
                format!(
                    "{} needs `spans` or `points`: what stands in its lanes.",
                    table.path
                )
            },
        );
        return None;
    }
    inside(sink, table, &axis, &items, &lines, &bands);
    Some(Timeline {
        name,
        span: table.span,
        subtitle,
        lanes,
        items,
        dated: dates.first.is_some_and(|(dated, _)| dated),
        finest: dates.finest,
        axis,
        lines,
        bands,
        size,
    })
}

/// `lanes = ["Bakers", { name = "Shop", color = "iris" }]`.
fn lanes(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Lane>> {
    let field = table.require(sink, "lanes", "their names, top to bottom")?;
    let elements = table.array(sink, &field, "an array of names or of { name, color }")?;
    if elements.is_empty() || elements.len() > MAX_LANES {
        let code = if elements.is_empty() {
            Code::S013
        } else {
            Code::S016
        };
        table.error(sink, code, &field, || {
            format!(
                "{} has {} lanes; a timeline takes 1 to {MAX_LANES}.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut all = Vec::new();
    let mut whole = true;
    for element in elements {
        let lane = match element.node.value {
            DeValue::String(text) => Some(Lane {
                name: Located::new(text.to_string(), element.node.span, element.path.clone()),
                color: None,
            }),
            DeValue::Table(inner) => {
                let inner = Table::new(
                    inner,
                    element.path.clone(),
                    table.id.clone(),
                    element.node.span,
                );
                inner.known_keys(sink, &["name", "color"], |_, _| None);
                let color = inner.color(sink);
                inner
                    .require(sink, "name", "the words of the lane")
                    .and_then(|_| inner.string(sink, "name"))
                    .map(|name| Lane { name, color })
            }
            DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)
            | DeValue::Array(_) => {
                table.wrong_type(sink, &element, "a name or { name, color }");
                None
            }
        };
        let Some(lane) = lane else {
            whole = false;
            continue;
        };
        let (name, at) = (&lane.name.value, &lane.name);
        let refused = if name.trim().is_empty() {
            Some((Code::S013, format!("{} is empty.", at.path)))
        } else if seen.insert(name.clone()) {
            None
        } else {
            Some((
                Code::S006,
                format!("{}: the lane {} is named twice.", at.path, quote(name)),
            ))
        };
        if let Some((code, message)) = refused {
            sink.error(code, table.id.as_deref(), Some(&at.path), at.span, || {
                message
            });
            whole = false;
        }
        all.push(lane);
    }
    whole.then_some(all)
}

/// One date or number, under `field`.
fn when(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
    dates: &mut Dates,
) -> Option<When> {
    let written = |text: String| Located::new(text, field.node.span, field.path.clone());
    let text = match field.node.value {
        DeValue::String(text) => text.to_string(),
        DeValue::Datetime(at) => at.to_string(),
        DeValue::Integer(_) | DeValue::Float(_) => {
            let number: Number = crate::chart::number(sink, table, field)?.value;
            same_kind(
                sink,
                table,
                field,
                dates,
                false,
                &number.written(number.places()),
            )?;
            return Some(When {
                begins: number.parts(),
                ends: number.parts(),
                written: written(number.written(number.places())),
            });
        }
        DeValue::Boolean(_) | DeValue::Array(_) | DeValue::Table(_) => {
            table.wrong_type(sink, field, "a date or a number");
            return None;
        }
    };
    let Some(stamp) = date(&text).filter(|stamp| !stamp.finer) else {
        let why = why_no_date(&text).map_or_else(
            || "is not a date: write 2027, 2027-03, 2027-03-01 or 2027-03-01T14:00".to_owned(),
            str::to_owned,
        );
        table.error(sink, Code::S013, field, || {
            format!("{} = {} {why}.", field.path, quote(&text))
        });
        return None;
    };
    same_kind(sink, table, field, dates, true, &text)?;
    if stamp.form == TimeForm::Clock {
        let (offset, first) = dates
            .offset
            .get_or_insert_with(|| (stamp.offset, text.clone()));
        if *offset != stamp.offset {
            let message = format!(
                "{} = {} and {} give different UTC offsets. A timeline shows the clock time as \
                 written, so every time has the same offset or none.",
                field.path,
                quote(&text),
                quote(first)
            );
            table.error(sink, Code::S013, field, || message);
            return None;
        }
    }
    let finer = |form: TimeForm| match form {
        TimeForm::Year => 0,
        TimeForm::Month => 1,
        TimeForm::Day => 2,
        TimeForm::Clock => 3,
    };
    if dates
        .finest
        .is_none_or(|had| finer(had) < finer(stamp.form))
    {
        dates.finest = Some(stamp.form);
    }
    let (begins, ends) = stretch(stamp.form, stamp.point);
    Some(When {
        begins,
        ends,
        written: written(text),
    })
}

/// All of a timeline's `from`, `to`, `at` and `x` are dates, or all are numbers.
fn same_kind(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
    dates: &mut Dates,
    dated: bool,
    text: &str,
) -> Option<()> {
    let (first, was) = dates.first.get_or_insert_with(|| (dated, text.to_owned()));
    if *first == dated {
        return Some(());
    }
    let kind = |dated: bool| if dated { "a date" } else { "a number" };
    let message = format!(
        "{} is {}, and {} before it is {}: one timeline is all dates or all numbers.",
        field.path,
        kind(dated),
        quote(was),
        kind(*first)
    );
    table.error(sink, Code::S013, field, || message);
    None
}

/// The beginning and the end, in microseconds, of what a point of `form` names.
fn stretch(form: TimeForm, point: i64) -> (i128, i128) {
    let day = |year: i64, month: i64| i128::from(days_from_civil(year, month, 1));
    let micro = |days: i128| days.saturating_mul(i128::from(DAY));
    match form {
        TimeForm::Year => (micro(day(point, 1)), micro(day(point.saturating_add(1), 1))),
        TimeForm::Month => {
            let first = |months: i64| {
                day(
                    months.div_euclid(12),
                    months.rem_euclid(12).saturating_add(1),
                )
            };
            (micro(first(point)), micro(first(point.saturating_add(1))))
        }
        TimeForm::Day => (
            micro(i128::from(point)),
            micro(i128::from(point.saturating_add(1))),
        ),
        TimeForm::Clock => (i128::from(point), i128::from(point)),
    }
}

/// Words of an item or a line: not empty.
fn words(sink: &mut Sink, table: &Table<'_, '_>, what: &str) -> Option<Located<String>> {
    let field = table.require(sink, "label", what)?;
    let text = table.text(sink, &field)?;
    if text.trim().is_empty() {
        table.error(sink, Code::S013, &field, || {
            format!("{} is empty.", field.path)
        });
        return None;
    }
    Some(Located::new(text.to_owned(), field.node.span, field.path))
}

/// The tables of the array under `key`, none when it is absent.
fn tables<'a, 'i>(
    sink: &mut Sink,
    table: &Table<'a, 'i>,
    key: &str,
    keys: &[&str],
) -> Option<Vec<Table<'a, 'i>>> {
    let Some(field) = table.get(key) else {
        return Some(Vec::new());
    };
    let elements = table.array(sink, &field, "an array of tables")?;
    let mut all = Vec::new();
    let mut whole = true;
    for element in elements {
        match element.node.value.as_table() {
            Some(inner) => {
                let inner = Table::new(inner, element.path, table.id.clone(), element.node.span);
                inner.known_keys(sink, keys, |_, _| None);
                all.push(inner);
            }
            None => {
                table.wrong_type(sink, &element, "a table");
                whole = false;
            }
        }
    }
    whole.then_some(all)
}

/// An item as written, before `after` is looked up.
struct Asked {
    item: Item,
    after: Vec<Located<String>>,
}

/// `spans` and `points`, in the order the file writes them, with `after` looked up and checked.
fn items(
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
fn item(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    span: bool,
    lanes: Option<&[Lane]>,
    dates: &mut Dates,
) -> Option<Asked> {
    let stated = table.optional_name(sink, "id");
    let color = table.color(sink);
    let label = words(sink, table, "its words");
    let lane = table
        .require(sink, "lane", "the name of its lane")
        .and_then(|field| {
            let text = table.text(sink, &field)?;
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
                table.error(sink, Code::S013, &field, || {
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
            when(sink, table, &field, dates)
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
            at: when(sink, table, &field, dates)?,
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
fn after(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Located<String>>> {
    let Some(field) = table.get("after") else {
        return Some(Vec::new());
    };
    let elements = if field.node.value.as_str().is_some() {
        vec![field]
    } else {
        table.array(sink, &field, "an id or an array of ids")?
    };
    let all: Vec<_> = elements
        .iter()
        .map(|element| {
            let text = table.text(sink, element)?;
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
fn named(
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

/// `x = { from, to, title }`.
fn axis(sink: &mut Sink, table: &Table<'_, '_>, dates: &mut Dates) -> Option<Axis> {
    let Some(field) = table.get("x") else {
        return Some(Axis::default());
    };
    let Some(inner) = field.node.value.as_table() else {
        table.wrong_type(sink, &field, "a table { from, to, title }");
        return None;
    };
    let inner = Table::new(inner, field.path, table.id.clone(), field.node.span);
    inner.known_keys(sink, &["from", "to", "title"], |_, _| None);
    let title = inner.string(sink, "title");
    let mut end = |key: &str| match inner.get(key) {
        Some(field) => when(sink, &inner, &field, dates).map(Some),
        None => Some(None),
    };
    let (from, to) = (end("from"), end("to"));
    let (from, to) = (from?, to?);
    if let (Some(from), Some(to)) = (&from, &to)
        && to.ends <= from.begins
    {
        let message = format!(
            "{}: the axis runs from {} to {}, which is no stretch of time.",
            to.written.path, from.written.value, to.written.value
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
    Some(Axis { from, to, title })
}

/// `lines = [{ x, label, color, label_offset }]`.
fn lines(sink: &mut Sink, table: &Table<'_, '_>, dates: &mut Dates) -> Option<Vec<Day>> {
    let inner = tables(
        sink,
        table,
        "lines",
        &["x", "label", "color", "label_offset"],
    )?;
    let few = few(sink, table, "lines", inner.len());
    let all: Vec<_> = inner
        .iter()
        .map(|inner| {
            let color = inner.color(sink);
            let label = inner.string(sink, "label");
            let offset = located_point(sink, inner, "label_offset");
            let field = inner.require(sink, "x", "its date")?;
            let x = when(sink, inner, &field, dates)?;
            Some(Day {
                x,
                label,
                color,
                offset,
            })
        })
        .collect();
    few?;
    all.into_iter().collect()
}

/// `bands = [{ x = [from, to], label, color }]`.
fn bands(sink: &mut Sink, table: &Table<'_, '_>, dates: &mut Dates) -> Option<Vec<Period>> {
    let inner = tables(sink, table, "bands", &["x", "label", "color"])?;
    let few = few(sink, table, "bands", inner.len());
    let all: Vec<_> = inner
        .iter()
        .map(|inner| {
            let color = inner.color(sink);
            let label = inner.string(sink, "label");
            let field = inner.require(sink, "x", "[from, to], the stretch it covers")?;
            let elements = inner.array(sink, &field, "[from, to]")?;
            let [from, to] = elements.as_slice() else {
                inner.error(sink, Code::S013, &field, || {
                    format!("{} must be [from, to].", field.path)
                });
                return None;
            };
            let from = when(sink, inner, from, dates);
            let to = when(sink, inner, to, dates);
            let (from, to) = (from?, to?);
            if to.ends <= from.begins {
                inner.error(sink, Code::S013, &field, || {
                    format!(
                        "{} runs from {} to {}, which is no stretch of time.",
                        field.path, from.written.value, to.written.value
                    )
                });
                return None;
            }
            Some(Period {
                from,
                to,
                label,
                color,
            })
        })
        .collect();
    few?;
    all.into_iter().collect()
}

/// No more than [`MOST_OF_A_KIND`] lines or bands.
fn few(sink: &mut Sink, table: &Table<'_, '_>, key: &str, count: usize) -> Option<()> {
    if count <= MOST_OF_A_KIND {
        return Some(());
    }
    let field = table.get(key)?;
    table.error(sink, Code::S013, &field, || {
        format!(
            "{} has {count} entries; a chart takes at most {MOST_OF_A_KIND}.",
            field.path
        )
    });
    None
}

/// Nothing is cut off: what a stated axis does not hold is S013.
fn inside(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    axis: &Axis,
    items: &[Item],
    lines: &[Day],
    bands: &[Period],
) {
    let mut check = |name: String, begins: Option<&When>, ends: Option<(&When, i128)>| {
        let before = begins
            .zip(axis.from.as_ref())
            .filter(|(one, from)| one.begins < from.begins)
            .map(|(one, from)| (one, "begins before", from, "from"));
        let past = ends
            .zip(axis.to.as_ref())
            .filter(|((_, end), to)| *end > to.ends)
            .map(|((one, _), to)| (one, "ends after", to, "to"));
        for (one, how, stated, key) in [before, past].into_iter().flatten() {
            let message = format!(
                "{name} {how} the axis: {} against x.{key} = {}. Nothing is cut off: change \
                 the date, or x.{key}.",
                one.written.value, stated.written.value
            );
            sink.error(
                Code::S013,
                table.id.as_deref(),
                Some(&one.written.path),
                one.written.span,
                || message,
            );
        }
    };
    for item in items {
        let name = format!("'{}'", item.id);
        match &item.extent {
            Extent::Span { from, to } => check(name, Some(from), Some((to, to.ends))),
            Extent::Point { at } => check(name, Some(at), Some((at, at.begins))),
        }
    }
    for line in lines {
        let x = &line.x;
        check("A line".to_owned(), Some(x), Some((x, x.begins)));
    }
    for band in bands {
        let (from, to) = (&band.from, &band.to);
        check("A band".to_owned(), Some(from), Some((to, to.ends)));
    }
}
