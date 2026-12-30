//! The `[figure]` table of a diagram: its words, its grid and its target.

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::figure::FigureParts;
use tympan_model::id::Name;
use tympan_model::span::Span;

use super::{Input, Places, Top};
use crate::areas::{self, Picture};
use crate::boxes::{self, Grids};
use crate::foreign::Place;
use crate::read::{Field, Table, kind};
use crate::sink::Sink;

/// What the rest of the reading needs to know of `[figure]`.
#[derive(Default)]
pub(super) struct FigureTable {
    /// Whether the table is missing or unreadable, so that placement is unknown.
    pub(super) hidden: bool,
    pub(super) has_areas: bool,
    pub(super) span: Span,
}

pub(super) fn read(
    sink: &mut Sink,
    input: &Input<'_, '_>,
    top: &Top<'_, '_>,
    charts: &[Name],
    grids: &mut Grids<'_>,
    places: &mut Places,
    parts: &mut FigureParts,
) -> FigureTable {
    let allow_unarranged = input.allow_unarranged;
    let mut found = FigureTable::default();
    match top
        .section("figure")
        .map(|node| (node, node.value.as_table()))
    {
        Some((node, Some(table))) => {
            found.span = node.span;
            let table = Table::new(table, "figure".to_owned(), None, node.span);
            words(sink, &table, parts);
            found.has_areas = table.get("areas").is_some();
            let areas_field = if allow_unarranged {
                table.get("areas")
            } else {
                let chart_count = super::count(top.section("chart").as_ref());
                areas_field(sink, &table, node.span, chart_count, charts)
            };
            let picture = areas_field.and_then(|field| {
                areas::read(
                    sink,
                    input.source,
                    &table,
                    &field,
                    &mut grids.budget,
                    &grids.bad,
                )
            });
            found.hidden = !allow_unarranged && picture.as_ref().is_none_or(Picture::unreadable);
            if let Some(picture) =
                picture.or_else(|| areas::nothing(node.span, "figure.areas".to_owned()))
            {
                places.add(None, &picture);
                parts.grid = boxes::grid(sink, &table, &picture);
            }
            target(sink, &table, parts);
        }
        Some((node, None)) => {
            found.hidden = true;
            sink.error(Code::S004, None, Some("figure"), node.span, || {
                format!("figure must be a table [figure], not {}.", kind(node.value))
            });
        }
        None => {
            if !allow_unarranged {
                found.hidden = true;
                sink.error(Code::S004, None, Some("figure"), Span::default(), || {
                    "The file needs a [figure] table with `areas`, the grid of box ids (or run `tympan arrange`).".to_owned()
                });
            }
        }
    }
    found
}

/// The keys of `[figure]` that are not about its grid or its target.
fn words(sink: &mut Sink, table: &Table<'_, '_>, parts: &mut FigureParts) {
    table.known_keys(sink, &boxes::figure_keys(), |key, value| {
        Place::Figure.hint(key, value)
    });
    parts.header.title = table.string(sink, "title");
    parts.header.subtitle = table.string(sink, "subtitle");
    parts.header.alt = table.string(sink, "alt");
    parts.style.kit = table.string(sink, "kit");
    parts.style.theme = table.string(sink, "theme");
    parts.style.edge_color = boxes::edge_color(sink, table);
    parts.settings.flow = boxes::flow_dir(sink, table);
    parts.settings.math = crate::chart::flag(sink, table, "math").unwrap_or(false);
    parts.settings.wrap = table.boolean(sink, "wrap");
}

/// The `areas` of a figure that must be arranged; several charts are not arranged without it.
fn areas_field<'a, 'i>(
    sink: &mut Sink,
    table: &Table<'a, 'i>,
    figure: Span,
    chart_count: usize,
    charts: &[Name],
) -> Option<Field<'a, 'i>> {
    if table.get("areas").is_none() && chart_count > 1 {
        let example: Vec<&str> = charts.iter().map(Name::as_str).collect();
        let example = if example.is_empty() {
            "a b".to_owned()
        } else {
            example.join(" ")
        };
        sink.error(Code::S004, None, Some("figure.areas"), figure, || {
            format!(
                "This figure has {chart_count} charts; add `areas` in [figure] to \
                 arrange them (for example, `areas = \"{example}\"`)."
            )
        });
        return None;
    }
    table.require(
        sink,
        "areas",
        "the grid, one line of box ids per row (or run `tympan arrange`)",
    )
}

/// `[figure].target`: a preset's name or a table.
fn target(sink: &mut Sink, table: &Table<'_, '_>, parts: &mut FigureParts) {
    let Some(field) = table.get("target") else {
        return;
    };
    if let DeValue::String(_) = field.node.value {
        parts.settings.target = boxes::target_preset(sink, &field);
        return;
    }
    match field.node.value.as_table() {
        Some(inner) => {
            let inner = Table::new(inner, field.path.clone(), None, field.node.span);
            parts.settings.target = boxes::target(sink, &inner);
        }
        None => field.wrong_type(
            sink,
            "\"column\", \"wide\", \"slide\", or a table [figure.target]",
        ),
    }
}
