//! `[[edge]]` and `[[allow]]`.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use tympan_model::diag::Code;
use tympan_model::figure::{
    AllowDecl, AllowedRule, BoxDecl, EdgeDecl, Fraction, Lane, Port, PortAt, Side, WarningAllow,
};
use tympan_model::geom::Point;
use tympan_model::head::HeadKind;
use tympan_model::id::{EdgeId, ItemRef, Name, RowPart};
use tympan_model::span::{Located, Span};

use crate::MAX_ITEMS;
use crate::boxes::{located_point, point};
use crate::chart::named_in_a_chart;
use crate::number;
use crate::read::{Field, Table};
use crate::sink::{Sink, quote};

const EDGE_KEYS: [&str; 19] = [
    "id",
    "from",
    "to",
    "label",
    "from_label",
    "to_label",
    "color",
    "style",
    "text",
    "from_port",
    "to_port",
    "from_head",
    "to_head",
    "lane",
    "trunk",
    "via",
    "label_at",
    "label_offset",
    "reveal",
];

/// `"e"`, `"e:1/3"`, `"n:+12"`.
fn port(text: &str) -> Option<Port> {
    let (side, at) = match text.split_once(':') {
        Some((side, at)) => (side, Some(at)),
        None => (text, None),
    };
    let side = match side {
        "n" => Side::N,
        "e" => Side::E,
        "s" => Side::S,
        "w" => Side::W,
        _ => return None,
    };
    let at = match at {
        None => PortAt::Auto,
        Some(offset) if offset.starts_with(['+', '-']) => {
            let digits = offset.get(1..)?;
            // Only digits and one point: no second sign, exponent or underscore.
            if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                return None;
            }
            PortAt::Offset(number::decimal(offset).ok()?)
        }
        Some(share) => {
            let (n, d) = share.split_once('/')?;
            let part = |s: &str| {
                let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                digits.then(|| s.parse::<u16>().ok()).flatten()
            };
            PortAt::Fraction(Fraction::new(part(n)?, part(d)?)?)
        }
    };
    Some(Port { side, at })
}

/// `above`, `below`, `left`, `right`, `row:n`, `column:n`.
fn lane(text: &str) -> Option<Lane> {
    let count = |s: &str| {
        let digits = s.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| s.parse::<NonZeroUsize>().ok()).flatten()
    };
    match text.split_once(':') {
        Some(("row", n)) => count(n).map(Lane::Row),
        Some(("column", n)) => count(n).map(Lane::Column),
        Some(_) => None,
        None => match text {
            "above" => Some(Lane::Above),
            "below" => Some(Lane::Below),
            "left" => Some(Lane::Left),
            "right" => Some(Lane::Right),
            _ => None,
        },
    }
}

fn parsed<T>(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    read: impl Fn(&str) -> Option<T>,
    valid: &str,
) -> Option<Located<T>> {
    let field = table.get(key)?;
    let text = table.text(sink, &field)?;
    let value = read(text);
    if value.is_none() {
        table.error(sink, Code::S014, &field, || {
            format!(
                "{} = {} is not valid; write {valid}.",
                field.path,
                quote(text)
            )
        });
    }
    Some(Located::new(value?, field.node.span, field.path))
}

/// Waypoints; consecutive ones must differ in exactly one coordinate.
fn via(sink: &mut Sink, table: &Table<'_, '_>, budget: &mut usize) -> Option<Located<Vec<Point>>> {
    let field = table.get("via")?;
    let elements = table.array(sink, &field, "an array of points [[x, y], ...]")?;
    if elements.is_empty() {
        table.error(sink, Code::S013, &field, || {
            format!(
                "{} is empty; give at least one [x, y] or remove it.",
                field.path
            )
        });
        return None;
    }
    if elements.len() > *budget {
        table.error(sink, Code::S016, &field, || {
            format!("The figure has more than {MAX_ITEMS} waypoints in all.")
        });
        *budget = 0;
        return None;
    }
    *budget = budget.saturating_sub(elements.len());
    let points: Vec<Option<Point>> = elements
        .iter()
        .map(|element| point(sink, table, element))
        .collect();
    let points: Vec<Point> = points.into_iter().collect::<Option<_>>()?;
    for (element, pair) in elements.iter().skip(1).zip(points.windows(2)) {
        let [a, b] = pair else { continue };
        if (a.x == b.x) == (a.y == b.y) {
            let how = if a == b {
                "repeats the point before it"
            } else {
                "differs from the point before it in both x and y"
            };
            table.error(sink, Code::S017, element, || {
                format!(
                    "{} {how}; a route runs only across or down, so consecutive points share \
                     exactly one coordinate.",
                    element.path
                )
            });
        }
    }
    Some(Located::new(points, field.node.span, field.path))
}

/// A line meets a row at its left or right side, at the middle: S014 for a port that says
/// anything else.
fn port_at_row(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    row: &str,
    port: Port,
    field: &Field<'_, '_>,
) {
    if port.at == PortAt::Auto && matches!(port.side, Side::E | Side::W) {
        return;
    }
    table.error(sink, Code::S014, field, || {
        format!(
            "{} is of the row {}, which a line meets at the middle of its left or right side: \
             write `w` or `e`.",
            field.path,
            quote(row)
        )
    });
}

pub(crate) fn heads() -> String {
    let names: Vec<&str> = HeadKind::names().collect();
    format!("none, {}", names.join(", "))
}

pub(crate) fn head(text: &str) -> Option<Option<HeadKind>> {
    match text {
        "none" => Some(None),
        _ => HeadKind::from_name(text).map(Some),
    }
}

/// One `[[edge]]`. `None` when an end is missing or is not a name.
pub(crate) fn edge(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    bad: &std::collections::BTreeSet<String>,
    budget: &mut usize,
) -> Option<EdgeDecl> {
    table.known_keys(sink, &EDGE_KEYS, |key, value| {
        crate::foreign::Place::Edge.hint(key, value)
    });
    let mut end = |key: &str, what: &str| {
        let field = table.require(sink, key, what)?;
        // A box whose id is not a name has been reported at its table.
        if field.node.value.as_str().is_some_and(|t| bad.contains(t)) {
            return None;
        }
        // `box.row`: whether the row is there is known once every box is read.
        if let Some((owner, row)) = field.node.value.as_str().and_then(|t| t.split_once('.'))
            && let Some(owner) = Name::new(owner)
        {
            if bad.contains(owner.as_str()) {
                return None;
            }
            let row = Located::new(row.to_owned(), field.node.span, field.path.clone());
            return Some((Located::new(owner, field.node.span, field.path), Some(row)));
        }
        table.name(sink, &field).map(|name| (name, None))
    };
    let from = end(
        "from",
        "the box the edge leaves, or a row of it as `box.row`",
    );
    let to = end("to", "the box the edge enters, or a row of it as `box.row`");
    let id = table.optional_name(sink, "id");
    let label = table.string(sink, "label");
    let from_label = table.string(sink, "from_label");
    let to_label = table.string(sink, "to_label");
    let color = table.color(sink);
    let style = table.optional_name(sink, "style");
    let text = table.optional_name(sink, "text");
    let ports = "a side n, e, s or w, optionally with a share (\"e:1/3\") or a signed offset \
                 from the middle in multiples of 0.125 (\"n:+12\")";
    let from_port = parsed(sink, table, "from_port", port, ports);
    let to_port = parsed(sink, table, "to_port", port, ports);
    let from_head = parsed(sink, table, "from_head", head, &heads());
    let to_head = parsed(sink, table, "to_head", head, &heads());
    let lanes = "above, below, left, right, row:<n> or column:<n> (n from 1)";
    let lane = parsed(sink, table, "lane", lane, lanes);
    let trunk = table.optional_name(sink, "trunk");
    let via = via(sink, table, budget);
    let label_at = table.get("label_at").and_then(|field| {
        let leg = field.node.value.as_integer().and_then(|n| {
            usize::from_str_radix(n.as_str(), n.radix())
                .ok()
                .and_then(NonZeroUsize::new)
        });
        if leg.is_none() {
            table.error(sink, Code::S013, &field, || {
                format!(
                    "{} must be a whole number from 1: the leg of the route, counted from \
                     `from`.",
                    field.path
                )
            });
        }
        Some(Located::new(leg?, field.node.span, field.path))
    });
    let label_offset = located_point(sink, table, "label_offset");
    if table.get("label").is_none() {
        for key in ["label_at", "label_offset"] {
            if let Some(field) = table.get(key) {
                table.error(sink, Code::S013, &field, || {
                    format!("{} has no effect: the edge has no `label`.", field.path)
                });
            }
        }
    }
    if let (Some((from, _)), Some((to, _)), Some(lane)) = (&from, &to, &lane)
        && from.value == to.value
        && matches!(lane.value, Lane::Row(_) | Lane::Column(_))
        && let Some(field) = table.get("lane")
    {
        table.error(sink, Code::S014, &field, || {
            format!(
                "{} is the side of a self-loop, which must be above, below, left or right.",
                field.path
            )
        });
    }
    let (from, from_row) = from?;
    let (to, to_row) = to?;
    for (row, port, key) in [
        (&from_row, &from_port, "from_port"),
        (&to_row, &to_port, "to_port"),
    ] {
        if let (Some(row), Some(port), Some(field)) = (row, port, table.get(key)) {
            port_at_row(sink, table, &row.value, port.value, &field);
        }
    }
    if from.value == to.value
        && from_row.is_some()
        && let Some(lane) = &lane
        && matches!(lane.value, Lane::Above | Lane::Below)
        && let Some(field) = table.get("lane")
    {
        table.error(sink, Code::S014, &field, || {
            format!(
                "{} is the side of a line between two rows of one box, which must be left or \
                 right.",
                field.path
            )
        });
    }
    let mut decl = EdgeDecl::new(table.span, from, to);
    decl.from_row = from_row;
    decl.to_row = to_row;
    decl.id = id;
    decl.label = label;
    decl.from_label = from_label;
    decl.to_label = to_label;
    decl.color = color;
    decl.style = style;
    decl.text = text;
    decl.from_port = from_port;
    decl.to_port = to_port;
    decl.from_head = from_head;
    decl.to_head = to_head;
    decl.lane = lane;
    decl.trunk = trunk;
    decl.via = via;
    decl.label_at = label_at;
    decl.label_offset = label_offset;
    decl.reveal = table.reveal(sink);
    Some(decl)
}

const ITEM_FORMS: &str = "a box id (also <id>.label, <id>.note, and of a table <id>.<row>, \
                          <id>.<row>.type, <id>.<row>.keys, <id>.<row>.line), an edge by its id \
                          or its ends, as `desk>shelf` (also .label, .from_label, .to_label, \
                          .mark), or figure.title";

/// The parts of an edge an exception may name after its id.
const EDGE_PARTS: [&str; 4] = [".label", ".from_label", ".to_label", ".mark"];

/// The item an `[[allow]]` names. A box that is not there is left for the check (A001).
fn item(text: &str, edges: &BTreeMap<String, usize>) -> Option<ItemRef> {
    if text == "figure.title" {
        return Some(ItemRef::Figure);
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
    let lines = &decl.table.as_ref()?.lines;
    lines
        .iter()
        .flat_map(|line| {
            [RowPart::Name, RowPart::Kind, RowPart::Keys]
                .map(|part| ItemRef::Row(decl.name.value.clone(), line.name().value.clone(), part))
        })
        .find(|item| item.to_string() == text)
}

/// The `[[edge]]` tables by their number in the file, each with its id where that is certain: the
/// table was read, and either states an id or had every table above it read, since a table that was
/// not read may be a twin of it. `numbers` are those of `edges`, the ones read, and `ids` theirs.
pub(crate) fn by_number(
    tables: usize,
    numbers: &[usize],
    edges: &[&EdgeDecl],
    ids: &[EdgeId],
) -> Vec<Option<String>> {
    let mut known = vec![None; tables];
    for (at, ((&n, edge), id)) in numbers.iter().zip(edges).zip(ids).enumerate() {
        if let Some(slot) = known.get_mut(n)
            && (at == n || edge.id.is_some())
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
    /// with those that rows state, with their places; and the boxes.
    Diagram(
        &'a [Option<String>],
        &'a BTreeMap<String, usize>,
        &'a [BoxDecl],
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
    let elements = table.array(sink, &field, "an array of one or two strings")?;
    if !(1..=2).contains(&elements.len()) {
        table.error(sink, Code::S013, &field, || {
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
            let text = table.text(sink, element)?;
            if by_its_place(sink, element, named, text) {
                return None;
            }
            let found = match named {
                Named::Diagram(_, edges, boxes) => {
                    item(text, edges).or_else(|| word_of_a_table(text, boxes))
                }
                Named::Chart(chart) => named_in_a_chart(text, chart),
                Named::Timeline => None,
            };
            if found.is_none() {
                table.error(sink, Code::S013, element, || {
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
    table.known_keys(sink, &["code", "items", "reason"], |_, _| None);
    let codes = match named {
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
        Some(field) => table.text(sink, &field).and_then(|text| {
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
                table.error(sink, Code::S015, &field, || {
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
        table.error(sink, Code::S015, &field, || {
            format!("{} is empty; say {why}.", field.path)
        });
    }
    if refused_warning {
        return None;
    }
    if let Some(Located {
        value: Excusable::Warning(warning),
        span,
        path,
    }) = code
    {
        let items = warning_subjects(sink, table, named, warning);
        let reason = reason?;
        // A named table's span is just its header. The migration of a retired exception
        // may need to remove the whole table, including an array written on several lines.
        let mut whole = table.span;
        if warning == Code::W005 {
            let end = table
                .get("items")?
                .node
                .span
                .end()
                .max(reason.span.end())
                .max(span.end());
            whole = Span::new(whole.start(), whole.end().max(end));
        }
        return Some(Allowed::Warning(WarningAllow {
            index: n,
            span: whole,
            code: Located::new(warning, span, path),
            items: items?,
            reason,
        }));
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
    let elements = table.array(sink, &field, "an array of strings")?;
    if elements.len() != count {
        table.error(sink, Code::S015, &field, || {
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
            let text = table.text(sink, element)?;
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
