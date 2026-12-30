//! From the tree to the figure: the top level, the checks of `Figure::new` in words, and the
//! one check that needs the checked figure.

mod checked;
mod colors;
mod declare;
mod figure_table;
mod key;
mod names;
mod overlays;
mod plain;
mod repairs;
mod wiring;

use std::collections::{BTreeMap, BTreeSet};

use toml::Spanned;
use toml::de::{DeTable, DeValue};
use tympan_model::chart::DataFiles;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Figure, UnarrangedFigure};
use tympan_model::id::Name;
use tympan_model::pack::PackFiles;
use tympan_model::span::Span;

pub(crate) use self::colors::colors;
pub use self::colors::{Written, stated_colors};
pub(crate) use self::plain::plain_figure;
pub(crate) use self::repairs::repairs;

use self::names::Declared;
use crate::MAX_ITEMS;
use crate::areas::Picture;
use crate::boxes::Grids;
use crate::inside::Repair;
use crate::read::{Node, Table, entries, kind, span_of};
use crate::sequence;
use crate::sink::{Sink, list, meant};

/// Where each name stands in the grids, for the messages about structure.
#[derive(Default)]
struct Places {
    /// The grid's owner (`None` for the figure) and the cell.
    of: BTreeMap<Name, Vec<(Option<Name>, Span)>>,
}

impl Places {
    fn add(&mut self, owner: Option<&Name>, picture: &Picture) {
        let mut here = BTreeSet::new();
        for (name, span) in &picture.cells {
            if here.insert(name) {
                self.of
                    .entry(name.clone())
                    .or_default()
                    .push((owner.cloned(), *span));
            }
        }
    }

    /// Whether following the containers of `name` comes back to one already seen.
    fn in_cycle(&self, name: &Name) -> bool {
        let mut seen = BTreeSet::new();
        let mut at = name;
        while seen.insert(at) {
            match self.of.get(at).and_then(|p| p.first()) {
                Some((Some(owner), _)) => at = owner,
                Some((None, _)) | None => return false,
            }
        }
        true
    }
}

fn grid_name(owner: Option<&Name>) -> String {
    owner.map_or_else(
        || "figure.areas".to_owned(),
        |name| format!("box.{name}.areas"),
    )
}

/// The tables of an array of tables, or a report that it is something else.
fn tables<'a, 'i>(
    sink: &mut Sink,
    key: &str,
    node: Node<'a, 'i>,
) -> Vec<(usize, &'a DeTable<'i>, Span)> {
    let wrong = |sink: &mut Sink, path: &str, value: &DeValue<'_>, span: Span| {
        sink.error(Code::S004, None, Some(path), span, || {
            format!(
                "{path} must be a table: write each as [[{key}]], not {}.",
                kind(value)
            )
        });
    };
    let Some(array) = node.value.as_array() else {
        wrong(sink, key, node.value, node.span);
        return Vec::new();
    };
    let mut found = Vec::new();
    for (n, element) in array.iter().enumerate() {
        match element.get_ref().as_table() {
            Some(table) => found.push((n, table, span_of(element))),
            None => wrong(
                sink,
                &format!("{key}[{n}]"),
                element.get_ref(),
                span_of(element),
            ),
        }
    }
    found
}

fn count(value: Option<&Node<'_, '_>>) -> usize {
    value.map_or(0, |node| match node.value {
        DeValue::Table(table) => table.len(),
        DeValue::Array(array) => array.len(),
        DeValue::String(_)
        | DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_) => 1,
    })
}

/// Whether a figure with `[chart.*]` is a single standalone chart (or timeline) without a
/// diagram grid or diagram tables. Such figures follow the standalone chart path unchanged.
fn is_standalone_chart(top: &[(&str, Span, Node<'_, '_>)]) -> bool {
    let section = |key: &str| top.iter().find(|(k, _, _)| *k == key).map(|(_, _, n)| *n);
    let Some(chart_node) = section("chart") else {
        return false;
    };
    if section("box").is_some() || section("edge").is_some() {
        return false;
    }
    if let Some(fig) = section("figure").and_then(|n| n.value.as_table()) {
        let has_grid = fig.iter().any(|(k, _)| {
            matches!(
                k.get_ref().as_ref(),
                "areas"
                    | "columns"
                    | "rows"
                    | "gap"
                    | "column_gap"
                    | "row_gap"
                    | "padding"
                    | "edge_color"
            )
        });
        if has_grid {
            return false;
        }
    }
    if let Some(table) = chart_node.value.as_table()
        && table.len() > 1
    {
        return false;
    }
    true
}

/// The sections of the file, in the order they are written.
struct Top<'a, 'i>(Vec<(&'a str, Span, Node<'a, 'i>)>);

impl<'a, 'i> Top<'a, 'i> {
    fn section(&self, key: &str) -> Option<Node<'a, 'i>> {
        self.0
            .iter()
            .find(|(k, _, _)| *k == key)
            .map(|(_, _, n)| *n)
    }

    /// How many boxes, charts, edges, key entries and exceptions the file states.
    fn counts(&self) -> [usize; 5] {
        ["box", "chart", "edge", "key", "allow"].map(|key| count(self.section(key).as_ref()))
    }
}

/// What is read: the file and where the data and packs it names are found.
struct Input<'a, 'i> {
    source: &'a str,
    root: &'a Spanned<DeTable<'i>>,
    file: &'a str,
    data: &'a dyn DataFiles,
    packs: &'a dyn PackFiles,
    /// Whether a figure without `areas` is read, for `tympan arrange`.
    allow_unarranged: bool,
}

pub(crate) fn unarranged_figure(
    sink: Sink,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    file: &str,
    data: &dyn DataFiles,
    packs: &dyn PackFiles,
) -> Result<UnarrangedFigure, Vec<Diagnostic>> {
    let input = Input {
        source,
        root,
        file,
        data,
        packs,
        allow_unarranged: true,
    };
    read_diagram(sink, &input, &mut Vec::new()).and_then(|res| match res {
        ParsedDiagram::Unarranged(u) => Ok(*u),
        ParsedDiagram::Complete(_) => Err(Vec::new()),
    })
}

enum ParsedDiagram {
    Complete(Box<Figure>),
    Unarranged(Box<UnarrangedFigure>),
}

pub(crate) fn figure(
    sink: Sink,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    file: &str,
    data: &dyn DataFiles,
    packs: &dyn PackFiles,
    revealed: &mut Vec<Repair>,
) -> Result<Figure, Vec<Diagnostic>> {
    let input = Input {
        source,
        root,
        file,
        data,
        packs,
        allow_unarranged: false,
    };
    match read_diagram(sink, &input, revealed)? {
        ParsedDiagram::Complete(fig) => Ok(*fig),
        ParsedDiagram::Unarranged(_) => Err(Vec::new()),
    }
}

fn read_diagram(
    mut sink: Sink,
    input: &Input<'_, '_>,
    revealed: &mut Vec<Repair>,
) -> Result<ParsedDiagram, Vec<Diagnostic>> {
    let Input {
        source,
        root,
        file,
        allow_unarranged,
        ..
    } = *input;
    let Some(mut parts) = colors::blank(source, file) else {
        sink.whole_file(
            Code::I001,
            "A grid of one cell was refused; this is a bug.".to_owned(),
        );
        return Err(sink.finish());
    };
    let top = Top(entries(root.get_ref()));
    if let Some(node) = top.section("sequence") {
        if allow_unarranged {
            sink.error(Code::S019, None, Some("sequence"), node.span, || {
                "`tympan arrange` arranges diagrams with boxes; sequence diagrams have no grid."
                    .to_owned()
            });
            return Err(sink.finish());
        }
        return sequence::figure(sink, parts, source, root, node)
            .map(|f| ParsedDiagram::Complete(Box::new(f)));
    }
    if is_standalone_chart(&top.0)
        && let Some(node) = top.section("chart")
    {
        if allow_unarranged {
            sink.error(Code::S019, None, Some("chart"), node.span, || {
                "`tympan arrange` arranges diagrams with boxes; standalone charts and timelines have no grid."
                    .to_owned()
            });
            return Err(sink.finish());
        }
        return plain::chart_figure(sink, parts, root, node, input.data)
            .map(|f| ParsedDiagram::Complete(Box::new(f)));
    }
    let [box_count, chart_count, edge_count, key_count, allow_count] = top.counts();
    let items = box_count
        .saturating_add(chart_count)
        .saturating_add(edge_count)
        .saturating_add(key_count)
        .saturating_add(allow_count);
    if items > MAX_ITEMS {
        sink.whole_file(
            Code::S016,
            format!(
                "The figure has {box_count} boxes, {chart_count} charts, {edge_count} edges, \
                 {key_count} key entries and {allow_count} exceptions; at most {MAX_ITEMS} items \
                 are accepted."
            ),
        );
        return Err(sink.finish());
    }
    let whole = Table::new(root.get_ref(), String::new(), None, Span::default());
    whole.known_keys(
        &mut sink,
        &[
            "figure",
            "box",
            "chart",
            "edge",
            "edges",
            "zone",
            "callout",
            "key",
            "allow",
            "colors",
            "preset",
            "component",
            "shape",
        ],
        |_, _| None,
    );
    parts.style.colors = colors(&mut sink, top.section("colors"));
    let active_pack = declare::packs(&mut sink, input, &top, &mut parts);

    let mut grids = Grids {
        source,
        budget: crate::MAX_CELLS,
        bad: BTreeSet::new(),
    };
    // Boxes first: their ids decide what `areas` and edges may name.
    let boxes = declare::boxes(&mut sink, top.section("box"), &mut grids.bad, &mut parts);
    // A grid that cannot be read at all hides which boxes are placed.
    let mut hidden = boxes.hidden;
    let no_boxes = boxes.none;
    let charts = declare::charts(
        &mut sink,
        top.section("chart"),
        &boxes.names,
        &mut grids.bad,
        input.data,
        &mut parts,
    );

    let mut places = Places::default();
    let figure_table = figure_table::read(
        &mut sink,
        input,
        &top,
        &charts.names,
        &mut grids,
        &mut places,
        &mut parts,
    );
    hidden |= figure_table.hidden;

    hidden |= declare::bodies(
        &mut sink,
        &mut grids,
        boxes.boxes,
        &active_pack,
        &mut places,
        &mut parts,
    );
    if top.section("key").is_some() {
        declare::key_card(&boxes.names, &places, &mut parts);
    }

    parts.boxes.sort_by_key(|decl| decl.name.span);
    let ids: BTreeSet<Name> = parts.boxes.iter().map(|d| d.name.value.clone()).collect();
    let declared = Declared {
        ids: &ids,
        no_boxes,
    };

    // `[zone.<id>]` non-hierarchical backdrops and `[callout.<id>]` anchored captions (#426).
    if let Some(node) = top.section("zone") {
        overlays::zones(&mut sink, node, &active_pack.presets, declared, &mut parts);
    }
    if let Some(node) = top.section("callout") {
        overlays::callouts(&mut sink, node, declared, &mut parts);
    }

    names::placed(&mut sink, &places, declared);
    if !no_boxes {
        names::referred(&mut sink, &parts, &ids, allow_unarranged);
    }

    let mut numbers = wiring::written(&mut sink, source, &top, &grids.bad, &mut parts);
    let Some(read) = wiring::from_rows(&mut sink, source, &mut numbers, &mut parts) else {
        return Err(sink.finish());
    };
    // Both the `[[key]]` array of tables and the `[key]` card table (#426).
    if let Some(node) = top.section("key") {
        key::read(&mut sink, node, &mut parts);
    }
    if let Some(node) = top.section("allow") {
        let written = key::Written {
            numbers: &numbers,
            read,
            edge_tables: count(top.section("edge").as_ref()),
            charts: &charts,
        };
        key::allows(&mut sink, node, &written, &mut parts);
    }

    if allow_unarranged {
        if parts.boxes.is_empty() && charts.embedded.is_empty() {
            sink.whole_file(
                Code::S004,
                "The figure has no boxes to arrange; declare at least one [box.<id>].".to_owned(),
            );
        }
        wiring::unarranged(&mut sink, &parts, &numbers, declared);
        if !sink.is_empty() {
            return Err(sink.finish());
        }
        return Ok(ParsedDiagram::Unarranged(Box::new(UnarrangedFigure {
            parts,
            has_figure_areas: figure_table.has_areas,
            figure_span: figure_table.span,
            embedded_charts: charts.embedded,
        })));
    }

    let written = checked::Written {
        numbers: &numbers,
        places: &places,
        hidden,
        no_boxes,
    };
    let figure = checked::check(sink, parts, &written, revealed)?;
    let embedded_charts = charts.embedded;
    Ok(ParsedDiagram::Complete(Box::new(
        if embedded_charts.is_empty() {
            figure
        } else {
            figure.with_embedded_charts(embedded_charts)
        },
    )))
}

/// The end of a sentence about a box that does not exist.
fn or_boxes(name: &Name, declared: &BTreeSet<Name>) -> String {
    let names = || declared.iter().map(Name::as_str);
    let near = meant(name.as_str(), names());
    if declared.is_empty() {
        ". No box is declared.".to_owned()
    } else if near.is_empty() {
        format!(". The boxes are {}.", list(names()))
    } else {
        near
    }
}
