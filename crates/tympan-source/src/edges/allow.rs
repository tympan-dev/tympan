//! `[[allow]]`: an exception, and the items and subjects it names.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::figure::{AllowDecl, AllowedRule, BoxDecl, EdgeDecl, WarningAllow};
use tympan_model::id::{EdgeId, FigurePart, ItemRef, Name, RowPart};
use tympan_model::span::{Located, Span};

use crate::chart::named_in_a_chart;
use crate::read::{Field, Least, Table};
use crate::sink::{Sink, quote};

const ITEM_FORMS: &str = "a box id (also <id>.label, <id>.note, and of a table <id>.<row>, \
                          <id>.<row>.type, <id>.<row>.keys, <id>.<row>.line), an edge by its id \
                          or its ends, as `desk>shelf` (also .label, .from_label, .to_label, \
                          .mark), figure.title or figure.subtitle";

/// The parts of an edge an exception may name after its id.
const EDGE_PARTS: [&str; 4] = [".label", ".from_label", ".to_label", ".mark"];

/// The item an `[[allow]]` names. A box that is not there is left for the check (A001).
fn item(text: &str, edges: &BTreeMap<String, usize>) -> Option<ItemRef> {
    if text == "figure.title" {
        return Some(ItemRef::Figure(FigurePart::Title));
    }
    if text == "figure.subtitle" {
        return Some(ItemRef::Figure(FigurePart::Subtitle));
    }
    if let Some(&n) = edges.get(text) {
        return Some(ItemRef::Edge(n));
    }
    let of_an_edge = EDGE_PARTS.iter().find_map(|&part| {
        let &n = edges.get(text.strip_suffix(part)?)?;
        Some(match part {
            ".label" => ItemRef::EdgeLabel(n),
            ".from_label" => ItemRef::EndLabel(n, false),
            ".to_label" => ItemRef::EndLabel(n, true),
            _ => ItemRef::EdgeMark(n),
        })
    });
    if of_an_edge.is_some() {
        return of_an_edge;
    }
    let (base, part) = match text.split_once('.') {
        Some((base, part)) => (base, Some(part)),
        None => (text, None),
    };
    let name = Name::new(base)?;
    match part {
        None => Some(ItemRef::Box(name)),
        Some("label") => Some(ItemRef::BoxLabel(name)),
        Some("note") => Some(ItemRef::BoxNote(name)),
        Some(_) => None,
    }
}

/// `edge[3]` or `edge[3].label`, which names an edge by its place in the file: the place, and the
/// part after it.
pub(crate) fn by_position(text: &str) -> Option<(usize, &str)> {
    let (number, part) = text.strip_prefix("edge[")?.split_once(']')?;
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    let part_of_an_edge = part.is_empty() || EDGE_PARTS.contains(&part);
    (digits && part_of_an_edge).then(|| (number.parse().unwrap_or(usize::MAX), part))
}

/// A word of a table, as a report names it.
fn word_of_a_table(text: &str, boxes: &[BoxDecl]) -> Option<ItemRef> {
    let (owner, _) = text.split_once('.')?;
    let decl = boxes.iter().find(|b| b.name.value.as_str() == owner)?;
    let lines = &decl.inside.table.as_ref()?.lines;
    lines
        .iter()
        .flat_map(|line| {
            [RowPart::Name, RowPart::Kind, RowPart::Keys]
                .map(|part| ItemRef::Row(decl.name.value.clone(), line.name().value.clone(), part))
        })
        .find(|item| item.to_string() == text)
}

/// The `[[edge]]` tables by their number in the file, each with its id where that is certain: the
/// table was read as one edge, and either states an id or had every table above it read, since a
/// table that was not read may be a twin of it. `numbers` are those of `edges`, the ones read,
/// and `ids` theirs.
pub(crate) fn by_number(
    tables: usize,
    numbers: &[usize],
    edges: &[&EdgeDecl],
    ids: &[EdgeId],
) -> Vec<Option<String>> {
    let mut counts = vec![0_usize; tables];
    for &n in numbers {
        if let Some(slot) = counts.get_mut(n) {
            *slot = slot.saturating_add(1);
        }
    }
    let mut all_above = vec![false; tables];
    let mut ok = true;
    for (slot, &c) in all_above.iter_mut().zip(&counts) {
        *slot = ok;
        ok &= c > 0;
    }
    let mut known = vec![None; tables];
    for ((&n, edge), id) in numbers.iter().zip(edges).zip(ids) {
        let single = counts.get(n).copied() == Some(1);
        let certain = all_above.get(n).copied().unwrap_or(false) || edge.id.is_some();
        if single
            && certain
            && let Some(slot) = known.get_mut(n)
        {
            *slot = Some(id.text.clone());
        }
    }
    known
}

/// The things a figure's exceptions can name.
#[derive(Clone, Copy)]
pub(crate) enum Named<'a> {
    /// A diagram's: its `[[edge]]` tables, as [`by_number`] gives them; the ids of its edges,
    /// with those that rows state, with their places; the boxes; and any embedded charts' ids.
    Diagram(
        &'a [Option<String>],
        &'a BTreeMap<String, usize>,
        &'a [BoxDecl],
        &'a [Name],
    ),
    /// A chart figure's, by the chart's id.
    Chart(&'a Name),
    /// A timeline's: only its warnings are accepted, and those name their subjects.
    Timeline,
}

fn allowed_items(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Named<'_>,
) -> Option<Vec<Located<ItemRef>>> {
    let field = table.require(sink, "items", "the one or two things the exception covers")?;
    let elements = field.array(sink, "an array of one or two strings")?;
    if !(1..=2).contains(&elements.len()) {
        field.error(sink, Code::S013, || {
            format!(
                "{} has {} entries; it names one or two things.",
                field.path,
                elements.len()
            )
        });
        return None;
    }
    let items: Vec<_> = elements
        .iter()
        .map(|element: &Field<'_, '_>| {
            let text = element.text(sink)?;
            if by_its_place(sink, element, named, text) {
                return None;
            }
            let found = match named {
                Named::Diagram(_, edges, boxes, charts) => item(text, edges)
                    .or_else(|| word_of_a_table(text, boxes))
                    .or_else(|| charts.iter().find_map(|c| named_in_a_chart(text, c))),
                Named::Chart(chart) => named_in_a_chart(text, chart),
                Named::Timeline => None,
            };
            if found.is_none() {
                element.error(sink, Code::S013, || {
                    format!(
                        "{} = {} names nothing that can be excused; write {}.",
                        element.path,
                        quote(text),
                        match named {
                            Named::Diagram(..) => ITEM_FORMS,
                            Named::Chart(_) => CHART_FORMS,
                            Named::Timeline => "the subjects of a warning",
                        }
                    )
                });
            }
            Some(Located::new(
                found?,
                element.node.span,
                element.path.clone(),
            ))
        })
        .collect();
    items.into_iter().collect()
}

/// S029 for an item that names an edge of a diagram by its place.
fn by_its_place(sink: &mut Sink, element: &Field<'_, '_>, named: Named<'_>, text: &str) -> bool {
    let Named::Diagram(tables, ..) = named else {
        return false;
    };
    let Some((n, part)) = by_position(text) else {
        return false;
    };
    let id = tables.get(n).and_then(|id| id.as_deref());
    let id = id.map(|id| format!("{id}{part}"));
    let is = match (&id, tables.get(n)) {
        (Some(id), _) => format!("; this edge is '{id}'"),
        (None, Some(_)) => ": name it by its id, or by its ends as `from>to`".to_owned(),
        (None, None) => "; there is no edge in that place".to_owned(),
    };
    let id = id.as_deref();
    sink.error(
        Code::S029,
        id,
        Some(&element.path),
        element.node.span,
        || {
            format!(
                "{} names an edge by its place in the file{is}.",
                quote(text)
            )
        },
    );
    true
}

/// How a chart figure's things are written in an exception.
const CHART_FORMS: &str = "a label as the report names it (`c.mark[0].label`, `c.y[2]`), a line \
                           (`c.series[0]`, `c.line[0]`, `c.band[0]`, `c.mark[0]`, or `c.y` for \
                           the gridlines), the chart's id or `figure.title`";

/// One `[[allow]]` as read: of a geometry finding, which names things, or of a warning, which
/// names the warning's subjects.
pub(crate) enum Allowed {
    Geometry(AllowDecl),
    Warning(WarningAllow),
}

/// The `code` of an exception.
#[derive(Clone, Copy)]
enum Excusable {
    Rule(AllowedRule),
    Warning(Code),
}

/// `[[allow]]` number `n`. `cannot` says why a warning of a code cannot be accepted in this
/// figure, when it cannot.
pub(crate) fn allow(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    n: usize,
    named: Named<'_>,
    cannot: &dyn Fn(Code) -> Option<&'static str>,
) -> Option<Allowed> {
    table.known_keys(sink, &["code", "items", "reason", "max"], |_, _| None);
    let codes = match named {
        Named::Diagram(_, _, _, charts) if !charts.is_empty() => {
            "one of the geometry codes G001 to G009 or G013, or the code of a warning"
        }
        Named::Diagram(..) => "one of the geometry codes G001 to G009, or the code of a warning",
        Named::Chart(_) => {
            "one of the geometry codes G001, G002, G004, G005 and G013, or the code of a warning"
        }
        Named::Timeline => "the code of a warning, since an error of a timeline is not excused",
    };
    let missing = |sink: &mut Sink, key: &str, what: &str| {
        let path = table.path_of(key);
        let span: Span = table.span;
        sink.error(Code::S015, table.id.as_deref(), Some(&path), span, || {
            format!("{} needs `{key}`: {what}.", table.path)
        });
    };
    // The items of a warning that is refused are a warning's all the same, and are not read as a
    // geometry exception's.
    let mut refused_warning = false;
    let code = match table.get("code") {
        None => {
            missing(sink, "code", codes);
            None
        }
        Some(field) => field.text(sink).and_then(|text| {
            let warning = Code::parse(text).filter(|c| c.warning_items().is_some());
            let excusable = match warning {
                Some(code) => Some(Excusable::Warning(code)),
                None if matches!(named, Named::Timeline) => None,
                None => Code::parse(text)
                    .and_then(AllowedRule::from_code)
                    .map(Excusable::Rule),
            };
            let why = warning.and_then(cannot);
            refused_warning = why.is_some();
            if excusable.is_none() || why.is_some() {
                field.error(sink, Code::S015, || {
                    let must = why.map_or_else(|| format!("it must be {codes}"), str::to_owned);
                    format!(
                        "{} = {} cannot be excused; {must}.",
                        field.path,
                        quote(text)
                    )
                });
                return None;
            }
            Some(Located::new(excusable?, field.node.span, field.path))
        }),
    };
    let why = "why the exception is right";
    let reason = table.string(sink, "reason");
    if table.get("reason").is_none() {
        missing(sink, "reason", why);
    }
    if let Some(reason) = &reason
        && reason.value.trim().is_empty()
        && let Some(field) = table.get("reason")
    {
        field.error(sink, Code::S015, || {
            format!("{} is empty; say {why}.", field.path)
        });
    }
    let max = table.optional_length(sink, "max", Least::Zero);
    if refused_warning {
        return None;
    }
    if let Some(Located {
        value: Excusable::Warning(warning),
        span,
        path,
    }) = code
    {
        if !warning.is_reading_rule()
            && let Some(field) = table.get("max")
        {
            field.error(sink, Code::S015, || {
                format!(
                    "{} is only for reading rules; {warning} does not take `max`.",
                    field.path
                )
            });
            return None;
        }
        let items = warning_subjects(sink, table, named, warning);
        let reason = reason?;
        // A named table's span is just its header. The migration of a retired exception or
        // inserting `max` may need the whole table's span.
        let mut whole = table.span;
        if matches!(warning, Code::W004 | Code::W005 | Code::W006) || warning.is_reading_rule() {
            let mut end = reason.span.end().max(span.end());
            if let Some(items_field) = table.get("items") {
                end = end.max(items_field.node.span.end());
            }
            if let Some(max_loc) = &max {
                end = end.max(max_loc.span.end());
            }
            whole = Span::new(whole.start(), whole.end().max(end));
        }
        return Some(Allowed::Warning(WarningAllow {
            index: n,
            span: whole,
            code: Located::new(warning, span, path),
            items: items?,
            reason,
            max,
        }));
    }
    if let Some(field) = table.get("max") {
        field.error(sink, Code::S015, || {
            format!(
                "{} is only for reading rules; geometry exceptions do not take `max`.",
                field.path
            )
        });
        return None;
    }
    // Which items a warning has is known by its code, and here there is none.
    if matches!(named, Named::Timeline) {
        table.require(sink, "items", "the subjects of the warning")?;
        return None;
    }
    let mut items = allowed_items(sink, table, named)?.into_iter();
    let rule = code.and_then(|c| match c.value {
        Excusable::Rule(rule) => Some(Located::new(rule, c.span, c.path)),
        Excusable::Warning(_) => None,
    });
    Some(Allowed::Geometry(AllowDecl {
        index: n,
        span: table.span,
        rule: rule?,
        first: items.next()?,
        second: items.next(),
        reason: reason?,
    }))
}

/// The `items` of an exception for a warning: all of the warning's subjects, as many as its code
/// has, each by the id or the path the report gives it.
fn warning_subjects(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    named: Named<'_>,
    code: Code,
) -> Option<Vec<Located<String>>> {
    let (count, what) = code.warning_items()?;
    let takes = match count {
        1 => "one",
        2 => "two",
        _ => "three",
    };
    let field = table.require(sink, "items", what)?;
    let elements = field.array(sink, "an array of strings")?;
    if elements.len() != count {
        field.error(sink, Code::S015, || {
            let had = elements.len();
            let entries = if had == 1 { "entry" } else { "entries" };
            format!(
                "{} has {had} {entries}; {code} takes {takes}: {what}.",
                field.path
            )
        });
        return None;
    }
    let items: Vec<_> = elements
        .iter()
        .map(|element: &Field<'_, '_>| {
            let text = element.text(sink)?;
            if by_its_place(sink, element, named, text) {
                return None;
            }
            Some(Located::new(
                text.to_owned(),
                element.node.span,
                element.path.clone(),
            ))
        })
        .collect();
    items.into_iter().collect()
}
