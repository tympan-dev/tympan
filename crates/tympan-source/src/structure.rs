//! From the tree to the figure: the top level, the checks of `Figure::new` in words, and the
//! one check that needs the checked figure.

use std::collections::{BTreeMap, BTreeSet};

use toml::Spanned;
use toml::de::{DeTable, DeValue};
use tympan_model::chart::{Chart, DataFiles, Kind, NoData};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{
    AllowDecl, BoxRole, EdgeDecl, Figure, FigureError, FigureParts, Grid, KeyDecl, Lane,
    StatedColor, Target, UnarrangedFigure, WarningAllow,
};
use tympan_model::id::{Name, edge_ids};
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::pack::{NoPacks, PackFiles};
use tympan_model::span::{LineIndex, Located, Span};

use crate::areas::{self, Picture};
use crate::boxes::{self, Grids};
use crate::edges_block;
use crate::foreign::Place;
use crate::inside::Repair;
use crate::pack;
use crate::read::{Node, Table, bad_name, entries, kind, span_of};
use crate::refs::{self, Tables};
use crate::sequence;
use crate::sink::{Sink, list, meant, quote};
use crate::{MAX_DEPTH, MAX_ITEMS, edges};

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

pub(crate) fn unarranged_figure(
    sink: Sink,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    file: &str,
    data: &dyn DataFiles,
    packs: &dyn PackFiles,
) -> Result<UnarrangedFigure, Vec<Diagnostic>> {
    read_diagram(sink, source, root, file, data, packs, &mut Vec::new(), true).and_then(|res| {
        match res {
            ParsedDiagram::Unarranged(u) => Ok(*u),
            ParsedDiagram::Complete(_) => Err(Vec::new()),
        }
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
    match read_diagram(sink, source, root, file, data, packs, revealed, false)? {
        ParsedDiagram::Complete(fig) => Ok(*fig),
        ParsedDiagram::Unarranged(_) => Err(Vec::new()),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal parser entry shared by figure and unarranged_figure"
)]
fn read_diagram(
    mut sink: Sink,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    file: &str,
    data: &dyn DataFiles,
    packs: &dyn PackFiles,
    revealed: &mut Vec<Repair>,
    allow_unarranged: bool,
) -> Result<ParsedDiagram, Vec<Diagnostic>> {
    let Some(mut parts) = blank(source, file) else {
        sink.whole_file(
            Code::I001,
            "A grid of one cell was refused; this is a bug.".to_owned(),
        );
        return Err(sink.finish());
    };
    let top = entries(root.get_ref());
    let section = |key: &str| top.iter().find(|(k, _, _)| *k == key).map(|(_, _, n)| *n);
    if let Some(node) = section("sequence") {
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
    if is_standalone_chart(&top)
        && let Some(node) = section("chart")
    {
        if allow_unarranged {
            sink.error(Code::S019, None, Some("chart"), node.span, || {
                "`tympan arrange` arranges diagrams with boxes; standalone charts and timelines have no grid."
                    .to_owned()
            });
            return Err(sink.finish());
        }
        return chart_figure(sink, parts, root, node, data)
            .map(|f| ParsedDiagram::Complete(Box::new(f)));
    }
    let [box_count, chart_count, edge_count, key_count, allow_count] =
        ["box", "chart", "edge", "key", "allow"].map(|key| count(section(key).as_ref()));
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
    parts.colors = colors(&mut sink, section("colors"));

    // Resolve local + imported packs (`[preset.*]`, `[component.*]`, `[shape.*]`, `[figure].imports`).
    let mut active_pack = pack::parse_pack_table(&mut sink, root.get_ref(), file, Span::default());
    if let Some(fig_tbl) = section("figure").and_then(|n| n.value.as_table()) {
        let fig_table = Table::new(fig_tbl, "figure".to_owned(), None, Span::default());
        parts.imports = boxes::imports(&mut sink, &fig_table);
    }
    if !parts.imports.is_empty() {
        let imported = pack::load_imports(&mut sink, &parts.imports, packs);
        parts.imports_digest = imported.digest;
        for (k, v) in imported.shapes {
            active_pack.shapes.entry(k).or_insert(v);
        }
        for (k, v) in imported.presets {
            active_pack.presets.entry(k).or_insert(v);
        }
        for (k, v) in imported.components {
            active_pack.components.entry(k).or_insert(v);
        }
    }
    parts.shapes = active_pack.shapes.clone();

    let mut grids = Grids {
        source,
        budget: crate::MAX_CELLS,
        bad: BTreeSet::new(),
    };
    // A grid that cannot be read at all hides which boxes are placed.
    let mut hidden = false;
    let mut no_boxes = false;

    // Boxes first: their ids decide what `areas` and edges may name.
    let mut declared = Vec::new();
    if let Some(node) = section("box") {
        if let Some(table) = node.value.as_table() {
            declared = entries(table);
        } else {
            sink.error(Code::S004, None, Some("box"), node.span, || {
                format!(
                    "box must be a table of [box.<id>] tables, not {}.",
                    kind(node.value)
                )
            });
            hidden = true;
            no_boxes = true;
        }
    }
    let mut boxes = Vec::new();
    let mut box_names = BTreeSet::new();
    for (key, span, node) in declared {
        let path = format!("box.{key}");
        let name = Name::new(key);
        if name.is_none() {
            sink.error(Code::S005, Some(key), Some(&path), span, || {
                bad_name(&path, key)
            });
            grids.bad.insert(key.to_owned());
        }
        let inner = node.value.as_table();
        if inner.is_none() {
            sink.error(Code::S004, Some(key), Some(&path), node.span, || {
                format!("{path} must be a table, not {}.", kind(node.value))
            });
        }
        match (name, inner) {
            (Some(name), Some(inner)) => {
                box_names.insert(name.clone());
                boxes.push((name, inner, node.span));
            }
            // Kept, so that nothing that names it is reported too.
            (Some(name), None) => {
                box_names.insert(name.clone());
                let label = Located::new(String::new(), node.span, path.clone());
                let decl =
                    tympan_model::figure::BoxDecl::new(Located::new(name, node.span, path), label);
                parts.boxes.push(decl);
            }
            (None, inner) => {
                hidden |= inner.is_some_and(|t| t.iter().any(|(k, _)| k.get_ref() == "areas"))
            }
        }
    }

    // Embedded `[chart.<id>]` tables: each becomes a chart box in the grid.
    let mut embedded_charts: Vec<Chart> = Vec::new();
    let mut chart_names: Vec<Name> = Vec::new();
    if let Some(node) = section("chart") {
        let tables = crate::chart::each_chart(&mut sink, node.value, node.span, &mut grids.bad);
        for (table, named) in tables {
            let id = named.value.clone();
            if box_names.contains(&id) {
                sink.error(
                    Code::S006,
                    Some(id.as_str()),
                    Some(&named.path),
                    named.span,
                    || {
                        format!(
                            "The id {} of {} is already the id of a box; ids are shared between \
                             boxes, charts and edges.",
                            quote(id.as_str()),
                            named.path
                        )
                    },
                );
                continue;
            }
            chart_names.push(id.clone());
            // Register a chart box so `areas` and edges naming it do not trigger S009/S012.
            let mut decl = tympan_model::figure::BoxDecl::new(
                named.clone(),
                Located::new(String::new(), named.span, named.path.clone()),
            );
            decl.is_chart = true;
            parts.boxes.push(decl);

            if crate::timeline::is_one(&table) {
                let at = table.get("kind").map_or(named.span, |f| f.node.span);
                let path = table
                    .get("kind")
                    .map_or_else(|| named.path.clone(), |f| f.path);
                sink.error(Code::S003, Some(id.as_str()), Some(&path), at, || {
                    format!(
                        "{}: a timeline cannot be placed inside a diagram or beside other charts: \
                         a timeline's bars have their own clearance. Put it in a figure of its \
                         own.",
                        named.path
                    )
                });
                continue;
            }
            if let Some(chart) = crate::chart::chart(&mut sink, &table, named, data) {
                embedded_charts.push(chart);
            }
        }
    }
    embedded_charts.sort_by_key(|c| c.name.span);

    let mut places = Places::default();
    let mut has_figure_areas = false;
    let mut figure_span = Span::default();
    match section("figure").map(|node| (node, node.value.as_table())) {
        Some((node, Some(table))) => {
            figure_span = node.span;
            let table = Table::new(table, "figure".to_owned(), None, node.span);
            table.known_keys(&mut sink, &boxes::figure_keys(), |key, value| {
                Place::Figure.hint(key, value)
            });
            parts.title = table.string(&mut sink, "title");
            parts.subtitle = table.string(&mut sink, "subtitle");
            parts.alt = table.string(&mut sink, "alt");
            parts.kit = table.string(&mut sink, "kit");
            parts.theme = table.string(&mut sink, "theme");
            parts.edge_color = boxes::edge_color(&mut sink, &table);
            parts.flow = boxes::flow_dir(&mut sink, &table);
            parts.math = crate::chart::flag(&mut sink, &table, "math").unwrap_or(false);
            parts.wrap = table.boolean(&mut sink, "wrap");
            has_figure_areas = table.get("areas").is_some();
            let areas_field = if allow_unarranged {
                table.get("areas")
            } else if table.get("areas").is_none() && chart_count > 1 {
                let example: Vec<&str> = chart_names.iter().map(Name::as_str).collect();
                let example = if example.is_empty() {
                    "a b".to_owned()
                } else {
                    example.join(" ")
                };
                sink.error(Code::S004, None, Some("figure.areas"), node.span, || {
                    format!(
                        "This figure has {chart_count} charts; add `areas` in [figure] to \
                             arrange them (for example, `areas = \"{example}\"`)."
                    )
                });
                None
            } else {
                table.require(
                    &mut sink,
                    "areas",
                    "the grid, one line of box ids per row (or run `tympan arrange`)",
                )
            };
            let picture = areas_field.and_then(|field| {
                areas::read(
                    &mut sink,
                    source,
                    &table,
                    &field,
                    &mut grids.budget,
                    &grids.bad,
                )
            });
            hidden |= !allow_unarranged && picture.as_ref().is_none_or(Picture::unreadable);
            if let Some(picture) =
                picture.or_else(|| areas::nothing(node.span, "figure.areas".to_owned()))
            {
                places.add(None, &picture);
                parts.grid = boxes::grid(&mut sink, &table, &picture);
            }
            if let Some(field) = table.get("target") {
                if field.node.value.as_str().is_some() {
                    parts.target = boxes::target_preset(&mut sink, &table, &field);
                } else {
                    match field.node.value.as_table() {
                        Some(inner) => {
                            let inner =
                                Table::new(inner, field.path.clone(), None, field.node.span);
                            parts.target = boxes::target(&mut sink, &inner);
                        }
                        None => table.wrong_type(
                            &mut sink,
                            &field,
                            "\"column\", \"wide\", \"slide\", or a table [figure.target]",
                        ),
                    }
                }
            }
        }
        Some((node, None)) => {
            hidden = true;
            sink.error(Code::S004, None, Some("figure"), node.span, || {
                format!("figure must be a table [figure], not {}.", kind(node.value))
            });
        }
        None => {
            if !allow_unarranged {
                hidden = true;
                sink.error(Code::S004, None, Some("figure"), Span::default(), || {
                    "The file needs a [figure] table with `areas`, the grid of box ids (or run `tympan arrange`).".to_owned()
                });
            }
        }
    }

    for (name, inner, span) in boxes {
        let path = format!("box.{name}");
        let table = Table::new(inner, path, Some(name.as_str().to_owned()), span);
        let (decl, picture) = boxes::declared(
            &mut sink,
            &mut grids,
            &table,
            name,
            &active_pack.presets,
            &active_pack.shapes,
        );
        if let Some(picture) = picture {
            hidden |= picture.unreadable();
            places.add(Some(&decl.name.value), &picture);
        }
        parts.boxes.push(decl);
    }

    // If `key` appears in `figure.areas` and no user `[box.key]` was declared, synthesize a
    // placeable legend card box (`is_key = true`) so `key` lays out inside that grid cell (#426).
    if let Some(key_name) = Name::new("key")
        && places.of.contains_key(&key_name)
        && !box_names.contains(&key_name)
        && section("key").is_some()
    {
        let key_span = places
            .of
            .get(&key_name)
            .and_then(|v| v.first())
            .map_or(Span::default(), |(_, s)| *s);
        let mut decl = tympan_model::figure::BoxDecl::new(
            Located::new(key_name, key_span, "key".to_owned()),
            Located::new(String::new(), key_span, "key".to_owned()),
        );
        decl.is_key = true;
        parts.key_card.in_grid = true;
        parts.boxes.push(decl);
    }

    parts.boxes.sort_by_key(|decl| decl.name.span);
    let declared: BTreeSet<Name> = parts.boxes.iter().map(|d| d.name.value.clone()).collect();

    // Parse `[zone.<id>]` non-hierarchical backdrops and `[callout.<id>]` anchored captions (#426).
    if let Some(node) = section("zone") {
        if let Some(tbl) = node.value.as_table() {
            for (zname, zspan, znode) in entries(tbl) {
                let path = format!("zone.{zname}");
                let Some(name) = Name::new(zname) else {
                    sink.error(Code::S005, Some(zname), Some(&path), zspan, || {
                        bad_name(&path, zname)
                    });
                    continue;
                };
                let Some(inner) = znode.value.as_table() else {
                    sink.error(Code::S004, Some(zname), Some(&path), znode.span, || {
                        format!("{path} must be a table, not {}.", kind(znode.value))
                    });
                    continue;
                };
                let ztbl = Table::new(inner, path, Some(zname.to_owned()), znode.span);
                if let Some(zdecl) = boxes::zone_decl(&mut sink, &ztbl, name, &active_pack.presets)
                {
                    for member in &zdecl.over {
                        if !no_boxes && !declared.contains(&member.value) {
                            let m = &member.value;
                            sink.error(
                                Code::S012,
                                Some(zdecl.name.value.as_str()),
                                Some(&member.path),
                                member.span,
                                || {
                                    format!(
                                        "{} names {}, which is not a box{}",
                                        member.path,
                                        quote(m.as_str()),
                                        or_boxes(m, &declared)
                                    )
                                },
                            );
                        }
                    }
                    parts.zones.push(zdecl);
                }
            }
        } else {
            sink.error(Code::S004, None, Some("zone"), node.span, || {
                format!(
                    "zone must be a table of [zone.<id>] tables, not {}.",
                    kind(node.value)
                )
            });
        }
    }
    if let Some(node) = section("callout") {
        if let Some(tbl) = node.value.as_table() {
            for (cname, cspan, cnode) in entries(tbl) {
                let path = format!("callout.{cname}");
                let Some(name) = Name::new(cname) else {
                    sink.error(Code::S005, Some(cname), Some(&path), cspan, || {
                        bad_name(&path, cname)
                    });
                    continue;
                };
                let Some(inner) = cnode.value.as_table() else {
                    sink.error(Code::S004, Some(cname), Some(&path), cnode.span, || {
                        format!("{path} must be a table, not {}.", kind(cnode.value))
                    });
                    continue;
                };
                let ctbl = Table::new(inner, path, Some(cname.to_owned()), cnode.span);
                if let Some(cdecl) = boxes::callout_decl(&mut sink, &ctbl, name) {
                    if !no_boxes && !declared.contains(&cdecl.to.value) {
                        let target = &cdecl.to.value;
                        sink.error(
                            Code::S012,
                            Some(cdecl.name.value.as_str()),
                            Some(&cdecl.to.path),
                            cdecl.to.span,
                            || {
                                format!(
                                    "{} anchors to {}, which is not a box{}",
                                    cdecl.to.path,
                                    quote(target.as_str()),
                                    or_boxes(target, &declared)
                                )
                            },
                        );
                    }
                    parts.callouts.push(cdecl);
                }
            }
        } else {
            sink.error(Code::S004, None, Some("callout"), node.span, || {
                format!(
                    "callout must be a table of [callout.<id>] tables, not {}.",
                    kind(node.value)
                )
            });
        }
    }

    // Every grid is checked here, also one that the figure's never leads to.
    for (name, at) in &places.of {
        if no_boxes || declared.contains(name) {
            continue;
        }
        for (owner, span) in at {
            let path = grid_name(owner.as_ref());
            sink.error(Code::S009, Some(name.as_str()), Some(&path), *span, || {
                format!(
                    "{path} names {}, but there is no [box.{name}]{}",
                    quote(name.as_str()),
                    or_boxes(name, &declared)
                )
            });
        }
    }
    if !no_boxes {
        let mut held_by: BTreeMap<Name, Name> = BTreeMap::new();
        for decl in &parts.boxes {
            if !decl.holds.is_empty() {
                if !allow_unarranged && decl.container.is_none() {
                    let span = decl.holds_span.unwrap_or(decl.name.span);
                    let path = format!("{}.holds", decl.name.path);
                    sink.error(
                        Code::S035,
                        Some(decl.name.value.as_str()),
                        Some(&path),
                        span,
                        || {
                            format!(
                                "{} declares `holds` without `areas`; run `tympan arrange` to \
                                 compute `areas`, or write `areas` directly.",
                                decl.name.path
                            )
                        },
                    );
                }
                for child in &decl.holds {
                    if child.value == decl.name.value {
                        sink.error(
                            Code::S013,
                            Some(decl.name.value.as_str()),
                            Some(&child.path),
                            child.span,
                            || {
                                format!(
                                    "{} cannot hold itself ({}).",
                                    decl.name.path,
                                    quote(child.value.as_str())
                                )
                            },
                        );
                    } else if !declared.contains(&child.value) {
                        sink.error(
                            Code::S012,
                            Some(decl.name.value.as_str()),
                            Some(&child.path),
                            child.span,
                            || {
                                format!(
                                    "{} holds {}, which is not a box{}",
                                    decl.name.path,
                                    quote(child.value.as_str()),
                                    or_boxes(&child.value, &declared)
                                )
                            },
                        );
                    } else if let Some(prev) = held_by.get(&child.value) {
                        sink.error(
                            Code::S011,
                            Some(child.value.as_str()),
                            Some(&child.path),
                            child.span,
                            || {
                                format!(
                                    "{} is held by both {} and {}; a box may belong to one \
                                     container only.",
                                    quote(child.value.as_str()),
                                    quote(prev.as_str()),
                                    quote(decl.name.value.as_str())
                                )
                            },
                        );
                    } else {
                        held_by.insert(child.value.clone(), decl.name.value.clone());
                    }
                }
            }
            let Some(aw) = &decl.align_with else {
                continue;
            };
            for target in [&aw.x, &aw.y].into_iter().flatten() {
                if !declared.contains(&target.value) {
                    let name = &target.value;
                    sink.error(
                        Code::S012,
                        Some(decl.name.value.as_str()),
                        Some(&target.path),
                        target.span,
                        || {
                            format!(
                                "{} is {}, which is not a box{}",
                                target.path,
                                quote(name.as_str()),
                                or_boxes(name, &declared)
                            )
                        },
                    );
                }
            }
        }
    }

    // `edge[n]` keeps the source number even when an edge is unreadable.
    let mut numbers = Vec::new();
    let mut via_budget = MAX_ITEMS;
    let mut edge_budget = MAX_ITEMS
        .saturating_sub(box_count)
        .saturating_sub(chart_count)
        .saturating_sub(allow_count);
    for (n, table, span) in section("edge")
        .map(|node| tables(&mut sink, "edge", node))
        .unwrap_or_default()
    {
        let path = format!("edge[{n}]");
        let id = table
            .iter()
            .find(|(k, _)| k.get_ref() == "id")
            .and_then(|(_, v)| v.get_ref().as_str())
            .and_then(Name::new);
        let item = id.map_or_else(|| path.clone(), |id| id.to_string());
        let table = Table::new(table, path, Some(item), span);
        for edge in edges::edge(
            &mut sink,
            &table,
            &grids.bad,
            &mut via_budget,
            &mut edge_budget,
        ) {
            numbers.push(n);
            parts.edges.push(edge);
        }
    }
    // Also parse concise span-tracked `edges = '''...'''` at root or inside `[figure]` (#425).
    let block_start = numbers.last().map_or(0, |n: &usize| n.saturating_add(1));
    let mut next_block_idx = block_start;
    if let Some(node) = section("edges") {
        if node.value.as_str().is_some() {
            for (idx, edge) in edges_block::parse_edges_block(
                &mut sink,
                source,
                node.span,
                "edges",
                next_block_idx,
            ) {
                numbers.push(idx);
                parts.edges.push(edge);
                next_block_idx = idx.saturating_add(1);
            }
        } else {
            sink.error(Code::S004, None, Some("edges"), node.span, || {
                format!(
                    "edges must be a string of edge lines, not {}.",
                    kind(node.value)
                )
            });
        }
    }
    if let Some(fig_tbl) = section("figure").and_then(|n| n.value.as_table())
        && let Some((_, _, enode)) = entries(fig_tbl).into_iter().find(|(k, _, _)| *k == "edges")
    {
        if enode.value.as_str().is_some() {
            for (idx, edge) in edges_block::parse_edges_block(
                &mut sink,
                source,
                enode.span,
                "figure.edges",
                next_block_idx,
            ) {
                numbers.push(idx);
                parts.edges.push(edge);
            }
        } else {
            sink.error(Code::S004, None, Some("figure.edges"), enode.span, || {
                format!(
                    "figure.edges must be a string of edge lines, not {}.",
                    kind(enode.value)
                )
            });
        }
    }
    let rows: Tables<'_> = parts
        .boxes
        .iter()
        .map(|b| (&b.name.value, (b.table.as_ref(), b.slots.as_ref())))
        .collect();
    let mut stated: Vec<EdgeDecl> = parts
        .boxes
        .iter()
        .filter_map(|b| Some(refs::stated(&b.name.value, b.table.as_ref()?)))
        .flatten()
        .collect();
    if parts.edges.len().saturating_add(stated.len()) > MAX_ITEMS {
        sink.whole_file(
            Code::S016,
            format!(
                "The figure has {} edges, those its rows state by `->` among them; at most \
                 {MAX_ITEMS} are accepted.",
                parts.edges.len().saturating_add(stated.len())
            ),
        );
        return Err(sink.finish());
    }
    let read = numbers.len();
    let next = numbers.last().map_or(0, |n: &usize| n.saturating_add(1));
    numbers.extend(next..next.saturating_add(stated.len()));
    parts.edges.append(&mut stated);
    let numbered: Vec<(usize, &EdgeDecl)> = numbers.iter().copied().zip(&parts.edges).collect();
    refs::check(&mut sink, &mut Vec::new(), source, &rows, &numbered);
    let edge_names = edge_ids(&parts.edges);
    let written: Vec<&EdgeDecl> = parts.edges.iter().take(read).collect();
    let by_number = edges::by_number(
        count(section("edge").as_ref()),
        numbers.get(..read).unwrap_or_default(),
        &written,
        &edge_names,
    );
    let places_of: BTreeMap<String, usize> = edge_names
        .iter()
        .enumerate()
        .map(|(n, id)| (id.text.clone(), n))
        .collect();
    // Support both legacy `[[key]]` array-of-tables and Surface v2 `[key]` card table (#426).
    if let Some(node) = section("key") {
        if let Some(card_tbl) = node.value.as_table() {
            let kt = Table::new(
                card_tbl,
                "key".to_owned(),
                Some("key".to_owned()),
                node.span,
            );
            kt.known_keys(
                &mut sink,
                &["title", "surface", "columns", "entries", "entry"],
                |_, _| None,
            );
            parts.key_card.title = kt.string(&mut sink, "title");
            parts.key_card.surface = boxes::surface_word(&mut sink, &kt, "surface");
            if let Some(cf) = kt.get("columns") {
                match cf.node.value {
                    DeValue::Integer(n) => match n.as_str().parse::<usize>() {
                        Ok(c) if (1..=4).contains(&c) => {
                            parts.key_card.columns = Some(Located::new(c, cf.node.span, cf.path));
                        }
                        _ => kt.error(&mut sink, Code::S013, &cf, || {
                            "key.columns must be an integer from 1 to 4.".to_owned()
                        }),
                    },
                    _ => kt.wrong_type(&mut sink, &cf, "an integer from 1 to 4"),
                }
            }
            for key_list in ["entries", "entry"] {
                if let Some(ef) = kt.get(key_list)
                    && let Some(arr) = kt.array(&mut sink, &ef, "an array of key entry tables")
                {
                    for (n, el) in arr.iter().enumerate() {
                        if let Some(etbl) = el.node.value.as_table() {
                            let path = format!("key.{key_list}[{n}]");
                            let tbl = Table::new(etbl, path.clone(), Some(path), el.node.span);
                            if let Some(entry) = key_entry(&mut sink, &tbl, el.node.span) {
                                parts.key.push(entry);
                            }
                        } else {
                            kt.wrong_type(&mut sink, el, "a key entry table");
                        }
                    }
                }
            }
        } else {
            for (n, table, span) in tables(&mut sink, "key", node) {
                let path = format!("key[{n}]");
                let table = Table::new(table, path.clone(), Some(path), span);
                if let Some(entry) = key_entry(&mut sink, &table, span) {
                    parts.key.push(entry);
                }
            }
        }
    }
    let has_scatter = embedded_charts.iter().any(|c| c.kind == Kind::Scatter);
    for (n, table, span) in section("allow")
        .map(|node| tables(&mut sink, "allow", node))
        .unwrap_or_default()
    {
        let table = Table::new(table, format!("allow[{n}]"), None, span);
        let named = edges::Named::Diagram(&by_number, &places_of, &parts.boxes, &chart_names);
        let cannot = |code| cannot_be_accepted(code, parts.target.as_ref(), has_scatter);
        let read = edges::allow(&mut sink, &table, n, named, &cannot);
        take(&mut parts.allows, &mut parts.warning_allows, read);
    }

    if allow_unarranged {
        if parts.boxes.is_empty() && embedded_charts.is_empty() {
            sink.whole_file(
                Code::S004,
                "The figure has no boxes to arrange; declare at least one [box.<id>].".to_owned(),
            );
        }
        // Check duplicate edge ids and unknown endpoints even when unarranged.
        let mut seen_ids: BTreeSet<&Name> = declared.iter().collect();
        for (i, edge) in parts.edges.iter().enumerate() {
            if let Some(id) = &edge.id
                && !seen_ids.insert(&id.value)
            {
                let n = numbers.get(i).copied().unwrap_or(i);
                sink.error(
                    Code::S006,
                    Some(id.value.as_str()),
                    Some(&id.path),
                    id.span,
                    || {
                        format!(
                            "The id {} of edge[{n}] is already used; ids are shared between \
                             boxes and edges.",
                            quote(id.value.as_str())
                        )
                    },
                );
            }
            for end in [&edge.from, &edge.to] {
                if !no_boxes && !declared.contains(&end.value) {
                    sink.error(Code::S012, None, Some(&end.path), end.span, || {
                        format!(
                            "{} is {}, which is not a box{}",
                            end.path,
                            quote(end.value.as_str()),
                            or_boxes(&end.value, &declared)
                        )
                    });
                }
            }
        }
        if !sink.is_empty() {
            return Err(sink.finish());
        }
        return Ok(ParsedDiagram::Unarranged(Box::new(UnarrangedFigure {
            parts,
            has_figure_areas,
            figure_span,
            embedded_charts,
        })));
    }

    let figure = check(sink, parts, &numbers, &places, hidden, no_boxes, revealed)?;
    Ok(ParsedDiagram::Complete(Box::new(
        if embedded_charts.is_empty() {
            figure
        } else {
            figure.with_embedded_charts(embedded_charts)
        },
    )))
}

/// One `[[key]]` or `[key].entries[n]` table.
fn key_entry(sink: &mut Sink, table: &Table<'_, '_>, span: Span) -> Option<KeyDecl> {
    table.known_keys(
        sink,
        &[
            "label", "color", "style", "border", "shape", "role", "surface",
        ],
        |_, _| None,
    );
    let label = table
        .require(sink, "label", "what this key entry stands for")
        .and_then(|field| {
            let text = table.text(sink, &field)?;
            if text.trim().is_empty() {
                table.error(sink, Code::S013, &field, || {
                    format!("{} must not be empty.", field.path)
                });
                return None;
            }
            Some(Located::new(text.to_owned(), field.node.span, field.path))
        });
    let color = table.color(sink);
    let style = table.optional_name(sink, "style");
    let border = table.optional_name(sink, "border");
    let shape = table.optional_name(sink, "shape").and_then(|name| {
        let field = table.get("shape")?;
        let value = name.value.as_str();
        match BoxShape::from_name(value) {
            None => {
                let names: Vec<&str> = BoxShape::names()
                    .filter(|&n| n != BoxShape::Text.name())
                    .collect();
                table.error(sink, Code::S013, &field, || {
                    let meant = BoxShape::meant_by(value)
                        .filter(|&s| s != BoxShape::Text)
                        .map_or_else(
                            || near::ending(value, names.iter().copied()),
                            |shape| near::its(value, shape.name()),
                        );
                    format!(
                        "`{value}` is not a key shape: write {}{meant}",
                        names.join(", ")
                    )
                });
                None
            }
            Some(BoxShape::Text) => {
                table.error(sink, Code::S013, &field, || {
                    "`shape = \"text\"` is only words and cannot be a key swatch.".to_owned()
                });
                None
            }
            Some(shape) => Some(Located::new(shape, name.span, name.path)),
        }
    });
    let role = table.get("role").and_then(|field| {
        let words = [("primary", BoxRole::Primary), ("quiet", BoxRole::Quiet)];
        let v = table.word(sink, &field, &words)?;
        Some(Located::new(v, field.node.span, field.path))
    });
    let surface = boxes::surface_word(sink, table, "surface");
    let stated = ["color", "style", "border", "shape", "role", "surface"]
        .into_iter()
        .any(|k| table.get(k).is_some());
    if !stated {
        sink.error(
            Code::S013,
            Some(&table.path),
            Some(&table.path),
            span,
            || {
                format!(
                    "{} needs at least one of `color`, `style`, `border` or `shape`.",
                    table.path
                )
            },
        );
        return None;
    }
    if style.is_some() {
        for conflict in ["border", "shape"] {
            if let Some(field) = table.get(conflict) {
                table.error(sink, Code::S013, &field, || {
                    format!(
                        "`{conflict}` does not go with `style` in {}: `style` draws a line \
                         sample.",
                        table.path
                    )
                });
                return None;
            }
        }
    }
    let label = label?;
    // A [[key]] table's span is only its header; extend it through its last key so removing the
    // table takes the whole block cleanly.
    let end = [
        Some(label.span),
        color.as_ref().map(|v| v.span),
        style.as_ref().map(|v| v.span),
        border.as_ref().map(|v| v.span),
        shape.as_ref().map(|v| v.span),
    ]
    .into_iter()
    .flatten()
    .map(Span::end)
    .max()
    .unwrap_or_else(|| span.end());
    let whole = Span::new(span.start(), span.end().max(end));
    Some(KeyDecl {
        span: whole,
        label,
        color,
        style,
        border,
        shape,
        role,
        surface,
    })
}

/// The most entries of `[colors]`.
const MAX_COLORS: usize = 64;

/// `[colors]`: names and the values they stand for. The values are the kit's to read.
pub(crate) fn colors(sink: &mut Sink, section: Option<Node<'_, '_>>) -> Vec<StatedColor> {
    let mut out = Vec::new();
    let Some(node) = section else {
        return out;
    };
    let Some(table) = node.value.as_table() else {
        sink.error(Code::S004, None, Some("colors"), node.span, || {
            format!("colors must be a table [colors], not {}.", kind(node.value))
        });
        return out;
    };
    let entries = entries(table);
    if entries.len() > MAX_COLORS {
        let many = entries.len();
        sink.whole_file(
            Code::S016,
            format!("[colors] has {many} entries; at most {MAX_COLORS} are accepted."),
        );
        return out;
    }
    for (key, span, value) in entries {
        let path = format!("colors.{key}");
        let Some(name) = Name::new(key) else {
            sink.error(Code::S005, Some(key), Some(&path), span, || {
                bad_name(&path, key)
            });
            continue;
        };
        let Some(text) = value.value.as_str() else {
            sink.error(Code::S004, Some(key), Some(&path), value.span, || {
                if value.value.as_table().is_some() {
                    format!(
                        "{path} is one colour, a string. For a colour of its own in each theme, \
                         write [theme.<name>.color.{key}] in a kit."
                    )
                } else {
                    format!("{path} must be a string, not {}.", kind(value.value))
                }
            });
            continue;
        };
        out.push(StatedColor {
            name: Located::new(name, span, path.clone()),
            value: Located::new(text.to_owned(), value.span, path),
        });
    }
    out
}

/// `[colors]` as a source writes it.
#[derive(Default)]
pub struct Written {
    /// Each name and value.
    pub entries: Vec<(String, String)>,
    /// The byte after which another entry goes; `None` for a source without the table.
    pub after: Option<usize>,
}

/// The `[colors]` of a source. `None` for a source that is not TOML.
#[must_use]
pub fn stated_colors(source: &str) -> Option<Written> {
    let root = DeTable::parse(source).ok()?;
    let top = entries(root.get_ref());
    let Some((_, _, node)) = top.iter().find(|(k, _, _)| *k == "colors") else {
        return Some(Written::default());
    };
    let table = entries(node.value.as_table()?);
    let last = table.iter().map(|(_, _, value)| value.span.end()).max();
    let after = last.unwrap_or_else(|| node.span.end());
    let pairs = table
        .iter()
        .filter_map(|(key, _, value)| Some(((*key).to_owned(), value.value.as_str()?.to_owned())))
        .collect();
    Some(Written {
        entries: pairs,
        after: Some(after),
    })
}

/// The parts of a figure before its tables are read: the file, and an empty grid.
fn blank(source: &str, file: &str) -> Option<FigureParts> {
    // The figure's grid until its own has been read.
    let blank = areas::nothing(Span::default(), "figure.areas".to_owned())?;
    Some(FigureParts {
        file: file.to_owned(),
        lines: LineIndex::new(source),
        title: None,
        subtitle: None,
        alt: None,
        kit: None,
        theme: None,
        edge_color: None,
        grid: Grid::new(blank.areas),
        boxes: Vec::new(),
        edges: Vec::new(),
        zones: Vec::new(),
        callouts: Vec::new(),
        key: Vec::new(),
        key_card: Default::default(),
        allows: Vec::new(),
        warning_allows: Vec::new(),
        target: None,
        math: false,
        colors: Vec::new(),
        wrap: None,
        flow: None,
        imports: Vec::new(),
        shapes: Default::default(),
        imports_digest: String::new(),
    })
}

/// The rewrites a sequence or a figure of boxes might take.
pub(crate) fn repairs(
    sink: Sink,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    file: &str,
) -> Vec<Repair> {
    let top = entries(root.get_ref());
    let section = |key: &str| top.iter().find(|(k, _, _)| *k == key).map(|(_, _, n)| *n);
    if let Some(node) = section("sequence") {
        return blank(source, file).map_or_else(Vec::new, |parts| {
            sequence::read(sink, parts, source, root, node).0.repairs
        });
    }
    let mut repairs = Vec::new();
    let mut sink = sink;
    let boxes = section("box").and_then(|node| node.value.as_table());
    if is_standalone_chart(&top) {
        return repairs;
    }
    if let Some(table) = section("figure").and_then(|node| node.value.as_table()) {
        Place::Figure.repairs(&mut repairs, source, "figure", table);
    }
    let mut read = Vec::new();
    for (id, _, node) in boxes.map(entries).unwrap_or_default() {
        let table = node.value.as_table().and_then(|t| {
            Place::Box.repairs(&mut repairs, source, &format!("box.{id}"), t);
            t.get("table")
        });
        let table = table
            .filter(|t| t.get_ref().as_str().is_some())
            .map(|table| crate::rows::read(&mut sink, &mut repairs, source, span_of(table), id));
        read.extend(Name::new(id).map(|name| (name, table)));
    }
    let tables: Tables<'_> = read
        .iter()
        .map(|(n, table)| (n, (table.as_ref(), None)))
        .collect();
    let mut edges = Vec::new();
    let mut via_budget = MAX_ITEMS;
    let mut edge_budget = MAX_ITEMS;
    for (n, table, span) in section("edge")
        .map(|node| self::tables(&mut sink, "edge", node))
        .unwrap_or_default()
    {
        let path = format!("edge[{n}]");
        let id = table
            .iter()
            .find(|(k, _)| k.get_ref() == "id")
            .and_then(|(_, v)| v.get_ref().as_str())
            .and_then(Name::new);
        let item = id.map_or_else(|| path.clone(), |id| id.to_string());
        Place::Edge.repairs(&mut repairs, source, &path, table);
        edges::label_repair(&mut repairs, source, &path, &item, table, span);
        let table = Table::new(table, path, Some(item), span);
        for edge in edges::edge(
            &mut sink,
            &table,
            &BTreeSet::new(),
            &mut via_budget,
            &mut edge_budget,
        ) {
            edges.push((n, edge));
        }
    }
    let written = edges.len();
    let stated = tables
        .iter()
        .filter_map(|(name, (table, _))| Some(refs::stated(name, (*table)?)));
    edges.extend(stated.flatten().map(|edge| (0, edge)));
    let edges: Vec<(usize, &EdgeDecl)> = edges.iter().map(|(n, edge)| (*n, edge)).collect();
    refs::check(&mut sink, &mut repairs, source, &tables, &edges);
    let ids = edge_ids(edges.iter().map(|&(_, edge)| edge));
    let (numbers, read): (Vec<usize>, Vec<&EdgeDecl>) = edges.iter().take(written).copied().unzip();
    let by_number = edges::by_number(count(section("edge").as_ref()), &numbers, &read, &ids);
    let allows = section("allow").map(|node| self::tables(&mut sink, "allow", node));
    for (n, table, _) in allows.unwrap_or_default() {
        by_position(&mut repairs, &by_number, n, table);
    }
    // What `reveal` asks of one another is known of the whole figure only.
    if source.contains("reveal") {
        let sink = Sink::new(file, source);
        drop(figure(
            sink,
            source,
            root,
            file,
            &NoData,
            &NoPacks,
            &mut repairs,
        ));
    }
    repairs
}

/// The rewrites of the items of `allow[n]` that name an edge by its place.
fn by_position(
    repairs: &mut Vec<Repair>,
    by_number: &[Option<String>],
    n: usize,
    table: &DeTable<'_>,
) {
    let items = entries(table)
        .into_iter()
        .find(|(key, _, _)| *key == "items");
    let Some(DeValue::Array(items)) = items.map(|(_, _, node)| node.value) else {
        return;
    };
    for (i, item) in items.iter().enumerate() {
        let DeValue::String(text) = item.get_ref() else {
            continue;
        };
        let Some((place, part)) = edges::by_position(text) else {
            continue;
        };
        let Some(id) = by_number.get(place).and_then(Option::as_ref) else {
            continue;
        };
        let id = format!("{id}{part}");
        let path = format!("allow[{n}].items[{i}]");
        let written = id.replace('\\', "\\\\").replace('"', "\\\"");
        repairs.push(Repair {
            keys: Vec::new(),
            code: Code::S029,
            title: format!("Set {path} from \"{text}\" to \"{id}\""),
            edits: vec![(span_of(item), format!("\"{written}\""))],
            id,
            path,
        });
    }
}

/// Why a warning of `code` cannot be accepted in this figure: it would depend on a size given on
/// the command line, and the exception would be unused at another.
fn cannot_be_accepted(code: Code, target: Option<&Target>, scatter: bool) -> Option<&'static str> {
    let screen = target.and_then(|t| t.screen.as_ref());
    if code == Code::W009 && !scatter {
        return Some(
            "only the points a scatter chart hides can be accepted, since points that share a \
             column of pixels depend on the width the chart is drawn at",
        );
    }
    if code == Code::W014 && screen.is_some_and(|s| s.min_px.is_some()) {
        return Some(
            "only the W014 of the figure's own page (default or stated without `min_px`) can be \
             accepted: a width given on the command line is that run's own",
        );
    }
    None
}

fn take(
    allows: &mut Vec<AllowDecl>,
    warnings: &mut Vec<WarningAllow>,
    read: Option<edges::Allowed>,
) {
    match read {
        Some(edges::Allowed::Geometry(allow)) => allows.push(allow),
        Some(edges::Allowed::Warning(allow)) => warnings.push(allow),
        None => {}
    }
}

/// The `[figure]` of a chart or a sequence, which has no grid.
pub(crate) fn plain_figure(sink: &mut Sink, parts: &mut FigureParts, node: Option<Node<'_, '_>>) {
    let Some(figure) = node else {
        sink.error(Code::S004, None, Some("figure"), Span::default(), || {
            "The file needs a [figure] table with a `title`.".to_owned()
        });
        return;
    };
    let Some(table) = figure.value.as_table() else {
        sink.error(Code::S004, None, Some("figure"), figure.span, || {
            format!(
                "figure must be a table [figure], not {}.",
                kind(figure.value)
            )
        });
        return;
    };
    let table = Table::new(table, "figure".to_owned(), None, figure.span);
    let keys = ["title", "alt", "kit", "theme", "math", "target", "wrap"];
    table.known_keys(sink, &keys, |key, _| {
        (key == "areas").then(|| ": this figure has no grid; take `areas` out.".to_owned())
    });
    parts.title = table.string(sink, "title");
    parts.alt = table.string(sink, "alt");
    parts.kit = table.string(sink, "kit");
    parts.theme = table.string(sink, "theme");
    parts.math = crate::chart::flag(sink, &table, "math").unwrap_or(false);
    parts.wrap = table.boolean(sink, "wrap");
    page(sink, parts, &table);
}

/// `[figure.target]` of a figure without a grid.
fn page(sink: &mut Sink, parts: &mut FigureParts, table: &Table<'_, '_>) {
    let Some(field) = table.get("target") else {
        return;
    };
    match field.node.value.as_table() {
        Some(inner) => {
            let inner = Table::new(inner, field.path.clone(), None, field.node.span);
            parts.target = boxes::target(sink, &inner);
        }
        None => table.wrong_type(sink, &field, "a table [figure.target]"),
    }
}

/// A figure that is one chart: a `[figure]` without a grid, and one `[chart.<id>]`.
fn chart_figure(
    mut sink: Sink,
    mut parts: FigureParts,
    root: &Spanned<DeTable<'_>>,
    node: Node<'_, '_>,
    data: &dyn DataFiles,
) -> Result<Figure, Vec<Diagnostic>> {
    let whole = Table::new(root.get_ref(), String::new(), None, Span::default());
    whole.known_keys(
        &mut sink,
        &["figure", "chart", "colors", "allow"],
        |key, _| {
            matches!(key, "box" | "edge" | "key").then(|| {
                ": a figure with a chart holds nothing else yet; take this out.".to_owned()
            })
        },
    );
    let top = entries(root.get_ref());
    let stated = top.iter().find(|(k, _, _)| *k == "colors");
    parts.colors = colors(&mut sink, stated.map(|(_, _, node)| *node));
    match top.iter().find(|(k, _, _)| *k == "figure") {
        Some((_, _, figure)) => match figure.value.as_table() {
            Some(table) => {
                let table = Table::new(table, "figure".to_owned(), None, figure.span);
                let keys = ["title", "alt", "kit", "theme", "math", "target", "wrap"];
                table.known_keys(&mut sink, &keys, |key, _| {
                    (key == "areas").then(|| {
                        ": a figure that is one chart has no grid yet; take `areas` out.".to_owned()
                    })
                });
                parts.title = table.string(&mut sink, "title");
                parts.alt = table.string(&mut sink, "alt");
                parts.kit = table.string(&mut sink, "kit");
                parts.theme = table.string(&mut sink, "theme");
                parts.math = crate::chart::flag(&mut sink, &table, "math").unwrap_or(false);
                parts.wrap = table.boolean(&mut sink, "wrap");
                page(&mut sink, &mut parts, &table);
            }
            None => sink.error(Code::S004, None, Some("figure"), figure.span, || {
                format!(
                    "figure must be a table [figure], not {}.",
                    kind(figure.value)
                )
            }),
        },
        None => sink.error(Code::S004, None, Some("figure"), Span::default(), || {
            "The file needs a [figure] table with a `title`.".to_owned()
        }),
    }
    let only = crate::chart::only(&mut sink, node.value, node.span);
    if let Some((table, name)) = &only
        && crate::timeline::is_one(table)
    {
        let read = crate::timeline::timeline(&mut sink, table, name.clone());
        if read.is_some() {
            excused(&mut sink, &mut parts, &top, edges::Named::Timeline, false);
        }
        return of_one_kind(sink, parts, read, Figure::with_timeline);
    }
    let chart = only.and_then(|(table, name)| crate::chart::chart(&mut sink, &table, name, data));
    if let Some(name) = chart.as_ref().map(|c| &c.name.value) {
        let named = edges::Named::Chart(name);
        let scatter = chart.as_ref().is_some_and(|c| c.kind == Kind::Scatter);
        excused(&mut sink, &mut parts, &top, named, scatter);
    }
    of_one_kind(sink, parts, chart, Figure::with_chart)
}

/// The `[[allow]]` tables of a figure that is one chart.
fn excused(
    sink: &mut Sink,
    parts: &mut FigureParts,
    top: &[(&str, Span, Node<'_, '_>)],
    named: edges::Named<'_>,
    scatter: bool,
) {
    let stated = top.iter().find(|(k, _, _)| *k == "allow");
    let tables = stated
        .map(|(_, _, node)| tables(sink, "allow", *node))
        .unwrap_or_default();
    if tables.len() > MAX_ITEMS {
        sink.whole_file(
            Code::S016,
            format!(
                "The figure has {} exceptions; at most {MAX_ITEMS} are accepted.",
                tables.len()
            ),
        );
        return;
    }
    for (n, table, span) in tables {
        let table = Table::new(table, format!("allow[{n}]"), None, span);
        let cannot = |code| cannot_be_accepted(code, parts.target.as_ref(), scatter);
        let read = edges::allow(sink, &table, n, named, &cannot);
        take(&mut parts.allows, &mut parts.warning_allows, read);
    }
}

/// The figure that is what was read, if it was and nothing was refused.
fn of_one_kind<T>(
    mut sink: Sink,
    parts: FigureParts,
    read: Option<T>,
    with: impl FnOnce(Figure, T) -> Figure,
) -> Result<Figure, Vec<Diagnostic>> {
    match (read, Figure::new(parts)) {
        (Some(read), Ok(figure)) if sink.is_empty() => Ok(with(figure, read)),
        (_, built) => {
            if sink.is_empty() {
                let why = built.err().map(|e| format!("{e:?}")).unwrap_or_default();
                sink.whole_file(
                    Code::I001,
                    format!("The chart was refused: {why}; this is a bug."),
                );
            }
            Err(sink.finish())
        }
    }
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

/// Runs `Figure::new` and puts each of its errors in words.
fn check(
    mut sink: Sink,
    parts: FigureParts,
    numbers: &[usize],
    places: &Places,
    hidden: bool,
    no_boxes: bool,
    revealed: &mut Vec<Repair>,
) -> Result<Figure, Vec<Diagnostic>> {
    let declared: BTreeSet<Name> = parts.boxes.iter().map(|d| d.name.value.clone()).collect();
    // What is needed of the parts once `Figure::new` has refused and taken them.
    let headers: BTreeMap<Name, (Span, String)> = parts
        .boxes
        .iter()
        .map(|d| (d.name.value.clone(), (d.name.span, d.name.path.clone())))
        .collect();
    let number = |i: usize| numbers.get(i).copied().unwrap_or(i);
    let ends: Vec<_> = parts
        .edges
        .iter()
        .zip(edge_ids(&parts.edges))
        .map(|(e, id)| {
            let row = e.from_row.clone().filter(|_| e.by_row);
            let item = id.text;
            ((e.id.clone(), item, row), e.from.clone(), e.to.clone())
        })
        .collect();
    let figure = match Figure::new(parts) {
        Ok(figure) => figure,
        Err(errors) => {
            let mut twice = BTreeSet::new();
            let mut unknown_ends = BTreeSet::new();
            for error in errors {
                match error {
                    // TOML refuses a second table of one name before this; track lists are
                    // set only when they match; undeclared names and align_with targets are
                    // reported above.
                    FigureError::DuplicateBox(_)
                    | FigureError::TrackCount(_)
                    | FigureError::UndeclaredArea { .. }
                    | FigureError::UnknownAlignWith(_) => {}
                    FigureError::DuplicateEdgeId(i) => {
                        let Some(((Some(id), ..), ..)) = ends.get(i) else {
                            continue;
                        };
                        let taken = if declared.contains(&id.value) {
                            "a box"
                        } else {
                            "an earlier edge"
                        };
                        let name = id.value.as_str();
                        sink.error(Code::S006, Some(name), Some(&id.path), id.span, || {
                            format!(
                                "The id {} of edge[{}] is already the id of {taken}; ids are \
                                 shared between boxes and edges.",
                                quote(name),
                                number(i)
                            )
                        });
                    }
                    FigureError::UnknownEndpoint(_) if no_boxes => {}
                    FigureError::UnknownEndpoint(i) => {
                        let Some(((_, item, row), from, to)) = ends.get(i) else {
                            continue;
                        };
                        for end in [from, to] {
                            if declared.contains(&end.value) || !unknown_ends.insert(end.span) {
                                continue;
                            }
                            let name = &end.value;
                            sink.error(Code::S012, Some(item), Some(&end.path), end.span, || {
                                let from = row.as_ref().map_or_else(
                                    || format!("{} is", end.path),
                                    |row| format!("The row {} refers to", quote(&row.value)),
                                );
                                format!(
                                    "{from} {}, which is not a box{}",
                                    quote(name.as_str()),
                                    or_boxes(name, &declared)
                                )
                            });
                        }
                    }
                    // Reported by `refs::check`.
                    FigureError::UnknownRow(_) => {}
                    FigureError::NotPlaced(name) => {
                        if !hidden {
                            not_placed(&mut sink, &name, &headers, places);
                        }
                    }
                    FigureError::PlacedTwice(name) => {
                        if !twice.insert(name.clone()) {
                            continue;
                        }
                        let at = places.of.get(&name).map(Vec::as_slice).unwrap_or_default();
                        for (owner, span) in at.iter().skip(1) {
                            let path = grid_name(owner.as_ref());
                            let first = grid_name(at.first().and_then(|(o, _)| o.as_ref()));
                            sink.error(Code::S011, Some(name.as_str()), Some(&path), *span, || {
                                format!(
                                    "{} is placed twice, in {first} and in {path}; name it \
                                         in one `areas` only.",
                                    quote(name.as_str())
                                )
                            });
                        }
                    }
                }
            }
            if sink.is_empty() && !hidden {
                sink.whole_file(
                    Code::I001,
                    "The figure's structure was refused for no stated reason; this is a bug."
                        .to_owned(),
                );
            }
            return Err(sink.finish());
        }
    };
    depth(&mut sink, &figure);
    lanes(&mut sink, &figure, numbers);
    // Frames are read from a figure whose structure holds.
    if sink.is_empty() {
        crate::reveal::check(&mut sink, &figure, revealed);
    }
    if sink.is_empty() {
        Ok(figure)
    } else {
        Err(sink.finish())
    }
}

fn not_placed(
    sink: &mut Sink,
    name: &Name,
    headers: &BTreeMap<Name, (Span, String)>,
    places: &Places,
) {
    let (span, path) = headers
        .get(name)
        .map_or_else(|| (Span::default(), format!("box.{name}")), Clone::clone);
    sink.error(Code::S010, Some(name.as_str()), Some(&path), span, || {
        let quoted = quote(name.as_str());
        match places.of.get(name).and_then(|at| at.first()) {
            Some((Some(owner), _)) if places.in_cycle(name) => format!(
                "{quoted} is never placed: it is in box.{owner}.areas, and the containers above \
                 it contain each other in a cycle. Name one of them in figure.areas instead."
            ),
            Some((owner, _)) => format!(
                "{quoted} is never placed: it is in {}, which the figure never reaches. Place \
                 that container.",
                grid_name(owner.as_ref())
            ),
            None => {
                let unused = places
                    .of
                    .keys()
                    .filter(|n| !headers.contains_key(n))
                    .map(Name::as_str);
                let near = meant(name.as_str(), unused);
                format!(
                    "{quoted} is declared but never placed; name it in figure.areas or in a \
                     container's `areas`{}",
                    if near.is_empty() {
                        ".".to_owned()
                    } else {
                        near
                    }
                )
            }
        }
    });
}

/// Containers nest at most [`MAX_DEPTH`] deep, so that a later stage may walk them by recursion.
fn depth(sink: &mut Sink, figure: &Figure) {
    for decl in &figure.boxes {
        let mut at = &decl.name.value;
        let mut above = 0usize;
        while let Some(parent) = figure.parent_of(at) {
            above = above.saturating_add(1);
            at = parent;
            if above > MAX_DEPTH {
                break;
            }
        }
        // Only the first box too deep on each branch: its children follow from it.
        if above == MAX_DEPTH {
            let name = decl.name.value.as_str();
            if decl.container.is_none() {
                continue;
            }
            sink.error(
                Code::S016,
                Some(name),
                Some(&decl.name.path),
                decl.name.span,
                || {
                    format!(
                        "Containers nest deeper than {MAX_DEPTH} levels at {}.",
                        quote(name)
                    )
                },
            );
        }
    }
}

/// `row:n` and `column:n` name a gap of the grid that holds both ends, so `n` is less than its
/// rows or columns.
fn lanes(sink: &mut Sink, figure: &Figure, numbers: &[usize]) {
    let chain = |name: &Name| {
        let mut chain: Vec<Option<Name>> = Vec::new();
        let mut at = name;
        while let Some(parent) = figure.parent_of(at) {
            chain.push(Some(parent.clone()));
            at = parent;
        }
        chain.push(None);
        chain
    };
    let mut reported_lanes = BTreeSet::new();
    for (i, edge) in figure.edges.iter().enumerate() {
        let Some(lane) = &edge.lane else { continue };
        let (n, word) = match lane.value {
            Lane::Row(n) => (n.get(), "row"),
            Lane::Column(n) => (n.get(), "column"),
            Lane::Above | Lane::Below | Lane::Left | Lane::Right => continue,
        };
        let (from, to) = (chain(&edge.from.value), chain(&edge.to.value));
        // Between a box and its own container the grid is not one of the two chains' first.
        let inside = |chain: &[Option<Name>], name: &Name| chain.contains(&Some(name.clone()));
        if inside(&from, &edge.to.value) || inside(&to, &edge.from.value) {
            continue;
        }
        let outside: BTreeSet<&Option<Name>> = to.iter().collect();
        let Some(owner) = from.iter().find(|grid| outside.contains(grid)) else {
            continue;
        };
        let grid = match owner {
            None => Some(&figure.grid),
            Some(name) => figure
                .box_named(name)
                .and_then(|d| d.container.as_ref())
                .map(|c| &c.grid),
        };
        let Some(grid) = grid else { continue };
        let tracks = if word == "row" {
            grid.areas.value.rows()
        } else {
            grid.areas.value.columns()
        };
        if n < tracks || !reported_lanes.insert((lane.span, owner.clone())) {
            continue;
        }
        let number = numbers.get(i).copied().unwrap_or(i);
        let item = edge
            .id
            .as_ref()
            .map_or_else(|| format!("edge[{number}]"), |id| id.value.to_string());
        sink.error(Code::S014, Some(&item), Some(&lane.path), lane.span, || {
            let gaps = match tracks.saturating_sub(1) {
                0 => format!("it has one {word}, so no gap; use above, below, left or right"),
                1 => format!("its only such gap is {word}:1"),
                last => format!("its gaps are {word}:1 to {word}:{last}"),
            };
            format!(
                "{} = `{word}:{n}` is not a gap of the grid that holds both ends ({}): {gaps}.",
                lane.path,
                grid_name(owner.as_ref())
            )
        });
    }
}
