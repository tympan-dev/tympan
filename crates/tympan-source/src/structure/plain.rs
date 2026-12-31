//! A figure without a grid: one chart or timeline, and the `[figure]` a sequence shares.

use toml::Spanned;
use toml::de::DeTable;
use tympan_model::chart::{DataFiles, Kind};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Body, Charts, Figure, FigureParts};
use tympan_model::span::Span;

use super::colors::colors;
use super::key::{cannot_be_accepted, take};
use super::tables;
use crate::boxes;
use crate::read::{Node, Table, entries, kind};
use crate::sink::Sink;
use crate::{MAX_ITEMS, edges};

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
    parts.header.title = table.string(sink, "title");
    parts.header.alt = table.string(sink, "alt");
    parts.style.kit = table.string(sink, "kit");
    parts.style.theme = table.string(sink, "theme");
    parts.settings.math = crate::chart::flag(sink, &table, "math").unwrap_or(false);
    parts.settings.wrap = table.boolean(sink, "wrap");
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
            parts.settings.target = boxes::target(sink, &inner);
        }
        None => field.wrong_type(sink, "a table [figure.target]"),
    }
}

/// A figure that is one chart: a `[figure]` without a grid, and one `[chart.<id>]`.
pub(super) fn chart_figure(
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
    parts.style.colors = colors(&mut sink, stated.map(|(_, _, node)| *node));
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
                parts.header.title = table.string(&mut sink, "title");
                parts.header.alt = table.string(&mut sink, "alt");
                parts.style.kit = table.string(&mut sink, "kit");
                parts.style.theme = table.string(&mut sink, "theme");
                parts.settings.math =
                    crate::chart::flag(&mut sink, &table, "math").unwrap_or(false);
                parts.settings.wrap = table.boolean(&mut sink, "wrap");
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
        return of_one_kind(sink, parts, read, |figure, timeline| {
            figure.with_body(Body::Timeline(Box::new(timeline)))
        });
    }
    // Only a timeline wraps words: any other chart would pass `wrap` over.
    if let Some(wrap) = &parts.settings.wrap {
        sink.error(Code::S003, None, Some(&wrap.path), wrap.span, || {
            "`wrap` does not wrap the words of a chart, only those of a timeline; break a long \
             title with \\n and take `wrap` out."
                .to_owned()
        });
    }
    let chart = only.and_then(|(table, name)| crate::chart::chart(&mut sink, &table, name, data));
    if let Some(name) = chart.as_ref().map(|c| &c.name.value) {
        let named = edges::Named::Chart(name);
        let scatter = chart.as_ref().is_some_and(|c| c.kind == Kind::Scatter);
        excused(&mut sink, &mut parts, &top, named, scatter);
    }
    of_one_kind(sink, parts, chart, |figure, chart| {
        figure.with_body(Body::Charts(Charts::Standalone(Box::new(chart))))
    })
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
        let cannot = |code| cannot_be_accepted(code, parts.settings.target.as_ref(), scatter);
        let read = edges::allow(sink, &table, n, named, &cannot);
        take(&mut parts.allows.geometry, &mut parts.allows.warnings, read);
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
