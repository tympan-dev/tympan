//! `[[edge]]` and `[[allow]]`.

mod allow;
mod repair;
mod values;

use std::num::NonZeroUsize;

use tympan_model::diag::Code;
use tympan_model::figure::{EdgeDecl, JoinStyle, Lane, Port, PortAt, RouteStyle, Side};
use tympan_model::id::Name;
use tympan_model::span::Located;

pub(crate) use self::allow::{Allowed, Named, allow, by_number, by_position};
pub(crate) use self::repair::label_repair;
pub(crate) use self::values::{head, heads, parse_lane, parse_port};

use self::values::{lane, parsed, port, via};
use crate::MAX_ITEMS;
use crate::boxes::located_point;
use crate::read::{Field, Table};
use crate::sink::{Sink, quote};

const EDGE_KEYS: [&str; 22] = [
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
    "wrap",
    "route",
    "join",
];

/// A line meets a row at its left or right side, at the middle: S014 for a port that says
/// anything else.
fn port_at_row(sink: &mut Sink, row: &str, port: Port, field: &Field<'_, '_>) {
    if port.at == PortAt::Auto && matches!(port.side, Side::E | Side::W) {
        return;
    }
    field.error(sink, Code::S014, || {
        format!(
            "{} is of the row {}, which a line meets at the middle of its left or right side: \
             write `w` or `e`.",
            field.path,
            quote(row)
        )
    });
}

/// One end of an edge: a box id, optionally with a row of its table.
type End = (Located<Name>, Option<Located<String>>);

/// What `from` or `to` read as: a single box (or row), or an array of box ids.
enum Ends {
    One(End),
    Many(Vec<Located<Name>>),
}

fn read_end(
    sink: &mut Sink,
    field: &Field<'_, '_>,
    bad: &std::collections::BTreeSet<String>,
    edge_budget: &mut usize,
) -> Option<Ends> {
    if let Some(text) = field.node.value.as_str() {
        // A box whose id is not a name has been reported at its table.
        if bad.contains(text) {
            return None;
        }
        // `box.row`: whether the row is there is known once every box is read.
        if let Some((owner, row)) = text.split_once('.')
            && let Some(owner) = Name::new(owner)
        {
            if bad.contains(owner.as_str()) {
                return None;
            }
            let row = Located::new(row.to_owned(), field.node.span, field.path.clone());
            return Some(Ends::One((
                Located::new(owner, field.node.span, field.path.clone()),
                Some(row),
            )));
        }
        return field.name(sink).map(|name| Ends::One((name, None)));
    }
    if field.node.value.as_array().is_some() {
        let elements = field.array(sink, "an array of box ids")?;
        if elements.is_empty() {
            field.error(sink, Code::S013, || {
                format!("{} is empty; give at least one box id.", field.path)
            });
            return None;
        }
        if elements.len() > *edge_budget {
            field.error(sink, Code::S016, || {
                format!(
                    "The figure has more than {MAX_ITEMS} boxes, edges and exceptions together."
                )
            });
            *edge_budget = 0;
            return None;
        }
        *edge_budget = edge_budget.saturating_sub(elements.len());
        let mut names = Vec::with_capacity(elements.len());
        for element in &elements {
            let Some(text) = element.text(sink) else {
                continue;
            };
            if bad.contains(text) {
                continue;
            }
            if let Some((owner, _)) = text.split_once('.')
                && Name::new(owner).is_some()
            {
                element.error(sink, Code::S013, || {
                    format!(
                        "{} = {} names a row of a table; a list of ends takes box ids only. \
                         Write a separate [[edge]] for a row.",
                        element.path,
                        quote(text)
                    )
                });
                continue;
            }
            if let Some(name) = element.name(sink) {
                names.push(name);
            }
        }
        return (!names.is_empty()).then_some(Ends::Many(names));
    }
    field.wrong_type(sink, "a box id, a row `box.row`, or an array of box ids");
    None
}

/// One `[[edge]]`, which expands to one [`EdgeDecl`] per entry when `from` or `to` is an array.
/// Empty when an end is missing or cannot be read.
pub(crate) fn edge(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    bad: &std::collections::BTreeSet<String>,
    via_budget: &mut usize,
    edge_budget: &mut usize,
) -> Vec<EdgeDecl> {
    table.known_keys(sink, &EDGE_KEYS, |key, value| {
        crate::foreign::Place::Edge.hint(key, value)
    });
    let from_field = table.require(
        sink,
        "from",
        "the box the edge leaves, a row of it as `box.row`, or an array of box ids",
    );
    let to_field = table.require(
        sink,
        "to",
        "the box the edge enters, a row of it as `box.row`, or an array of box ids",
    );
    let from_is_array = from_field
        .as_ref()
        .is_some_and(|f| f.node.value.as_array().is_some());
    let to_is_array = to_field
        .as_ref()
        .is_some_and(|f| f.node.value.as_array().is_some());
    let both_arrays = from_is_array && to_is_array;
    if both_arrays && let Some(field) = &to_field {
        field.error(sink, Code::S013, || {
            format!(
                "{}.from and {}.to cannot both be arrays; one end of an [[edge]] must be a \
                 single box.",
                table.path, table.path
            )
        });
    }
    let is_list = from_is_array || to_is_array;
    let from = (!both_arrays)
        .then_some(from_field.as_ref())
        .flatten()
        .and_then(|field| read_end(sink, field, bad, edge_budget));
    let to = (!both_arrays)
        .then_some(to_field.as_ref())
        .flatten()
        .and_then(|field| read_end(sink, field, bad, edge_budget));
    let id = if is_list {
        if let Some(field) = table.get("id") {
            field.error(sink, Code::S013, || {
                format!(
                    "{} cannot be set on an edge with a list of ends; each edge is named by its \
                     ends, or write separate [[edge]] tables.",
                    field.path
                )
            });
        }
        None
    } else {
        table.optional_name(sink, "id")
    };
    let label = table.string(sink, "label");
    if is_list
        && label.is_some()
        && let Some(field) = table.get("label")
    {
        field.error(sink, Code::S013, || {
            format!(
                "{} cannot be set on an edge with a list of ends; write separate [[edge]] tables.",
                field.path
            )
        });
    }
    let from_label = table.string(sink, "from_label");
    let to_label = table.string(sink, "to_label");
    let color = table.color_key(sink, "color");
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
    let via = via(sink, table, via_budget);
    let label_at = table.get("label_at").and_then(|field| {
        let leg = field.node.value.as_integer().and_then(|n| {
            usize::from_str_radix(n.as_str(), n.radix())
                .ok()
                .and_then(NonZeroUsize::new)
        });
        if leg.is_none() {
            field.error(sink, Code::S013, || {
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
    let reveal = table.get("reveal").and_then(|field| field.frame(sink));
    let wrap = table.boolean(sink, "wrap");
    let route = table.get("route").and_then(|field| {
        let words = [
            ("ortho", RouteStyle::Ortho),
            ("curve", RouteStyle::Curve),
            ("direct", RouteStyle::Direct),
        ];
        let v = field.word(sink, &words)?;
        Some(Located::new(v, field.node.span, field.path))
    });
    let join = table.get("join").and_then(|field| {
        let words = [
            ("separate", JoinStyle::Separate),
            ("trunk", JoinStyle::Trunk),
            ("whisker", JoinStyle::Whisker),
        ];
        let v = field.word(sink, &words)?;
        Some(Located::new(v, field.node.span, field.path))
    });
    if table.get("label").is_none() {
        for key in ["label_at", "label_offset"] {
            if let Some(field) = table.get(key) {
                field.error(sink, Code::S013, || {
                    format!("{} has no effect: the edge has no `label`.", field.path)
                });
            }
        }
    }
    let (Some(from), Some(to)) = (from, to) else {
        return Vec::new();
    };
    let build = |span, from, from_row, to, to_row| {
        let mut decl = EdgeDecl::new(span, from, to);
        decl.from_end.row = from_row;
        decl.to_end.row = to_row;
        decl.id = id.clone();
        decl.labels.main = (!is_list).then(|| label.clone()).flatten();
        decl.labels.from = from_label.clone();
        decl.labels.to = to_label.clone();
        decl.look.color = color.clone();
        decl.look.style = style.clone();
        decl.labels.role = text.clone();
        decl.from_end.port = from_port.clone();
        decl.to_end.port = to_port.clone();
        decl.from_end.head = from_head.clone();
        decl.to_end.head = to_head.clone();
        decl.routing.lane = lane.clone();
        decl.routing.trunk = trunk.clone();
        decl.routing.via = via.clone();
        decl.labels.at = (!is_list).then(|| label_at.clone()).flatten();
        decl.labels.offset = (!is_list).then(|| label_offset.clone()).flatten();
        decl.reveal = reveal.clone();
        decl.labels.wrap = wrap.clone();
        decl.routing.style = route.clone();
        decl.routing.join = join.clone();
        decl
    };
    let check_loop_lane = |sink: &mut Sink, any_loop: bool| {
        if any_loop
            && let Some(lane) = &lane
            && matches!(lane.value, Lane::Row(_) | Lane::Column(_))
            && let Some(field) = table.get("lane")
        {
            field.error(sink, Code::S014, || {
                format!(
                    "{} is the side of a self-loop, which must be above, below, left or right.",
                    field.path
                )
            });
        }
    };
    match (from, to) {
        (Ends::One((from, from_row)), Ends::One((to, to_row))) => {
            *edge_budget = edge_budget.saturating_sub(1);
            check_loop_lane(sink, from.value == to.value);
            for (row, port, key) in [
                (&from_row, &from_port, "from_port"),
                (&to_row, &to_port, "to_port"),
            ] {
                if let (Some(row), Some(port), Some(field)) = (row, port, table.get(key)) {
                    port_at_row(sink, &row.value, port.value, &field);
                }
            }
            if from.value == to.value
                && from_row.is_some()
                && let Some(lane) = &lane
                && matches!(lane.value, Lane::Above | Lane::Below)
                && let Some(field) = table.get("lane")
            {
                field.error(sink, Code::S014, || {
                    format!(
                        "{} is the side of a line between two rows of one box, which must be left \
                         or right.",
                        field.path
                    )
                });
            }
            vec![build(table.span, from, from_row, to, to_row)]
        }
        (Ends::One((from, from_row)), Ends::Many(tos)) => {
            check_loop_lane(sink, tos.iter().any(|to| to.value == from.value));
            if let (Some(row), Some(port), Some(field)) =
                (&from_row, &from_port, table.get("from_port"))
            {
                port_at_row(sink, &row.value, port.value, &field);
            }
            tos.into_iter()
                .map(|to| build(to.span, from.clone(), from_row.clone(), to, None))
                .collect()
        }
        (Ends::Many(froms), Ends::One((to, to_row))) => {
            check_loop_lane(sink, froms.iter().any(|from| from.value == to.value));
            if let (Some(row), Some(port), Some(field)) = (&to_row, &to_port, table.get("to_port"))
            {
                port_at_row(sink, &row.value, port.value, &field);
            }
            froms
                .into_iter()
                .map(|from| build(from.span, from, None, to.clone(), to_row.clone()))
                .collect()
        }
        (Ends::Many(_), Ends::Many(_)) => Vec::new(),
    }
}
