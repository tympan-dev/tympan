//! Every caption and label of the figure, measured once.

use std::collections::BTreeMap;

use tympan_kernel::scene::ITEM_LIMIT;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{CalloutDecl, Figure, Grid};
use tympan_model::id::{FigurePart, ItemRef, Name};
use tympan_model::kit::{Kit, TextStyle};
use tympan_model::near;
use tympan_model::span::Located;
use tympan_model::text::{Measure, TextError};

use super::key::{key_card_content_size, measured_key};
use super::measured_box::{Inputs, measured_box};
use super::{Measured, MeasuredCallout, MeasuredKey, MeasuredZone, Sides};
use crate::block::{Caption, Flush, add, floor_whole, sub};
use crate::labels::Text;
use crate::reflow::{WrapCache, reflow_stretched, wrapped};
use crate::{of_file, search};

impl<'a> Measured<'a> {
    pub(crate) fn new(
        figure: &'a Figure,
        kit: &'a Kit,
        measure: &dyn Measure,
    ) -> Result<Measured<'a>, Vec<Diagnostic>> {
        Self::new_with_charts(figure, kit, measure, &BTreeMap::new())
    }

    pub(crate) fn new_with_charts(
        figure: &'a Figure,
        kit: &'a Kit,
        measure: &dyn Measure,
        charts: &BTreeMap<Name, (i32, i32)>,
    ) -> Result<Measured<'a>, Vec<Diagnostic>> {
        let mut found = Vec::new();
        let grids = grids_outside_in(figure);
        if let Some(refusal) = too_many_items(figure) {
            found.push(refusal);
            return Err(found);
        }

        let mut wraps = WrapCache::default();
        let [title, subtitle] = [
            (FigurePart::Title, &kit.typography.text.title),
            (FigurePart::Subtitle, &kit.typography.text.note),
        ]
        .map(|(part, style)| {
            heading_caption(figure, kit, (part, style), measure, &mut wraps, &mut found)
        });

        let key: Vec<MeasuredKey> = figure
            .decor
            .key
            .iter()
            .enumerate()
            .filter_map(|(n, decl)| measured_key(figure, kit, n, decl, measure, &mut found))
            .collect();
        let key_card_title = card_title(figure, kit, measure, &mut found);
        let key_card_dims = figure.decor.key_card.in_grid.then(|| {
            key_card_content_size(
                &key,
                key_card_title.as_ref(),
                figure
                    .decor
                    .key_card
                    .columns
                    .as_ref()
                    .map_or(1, |c| c.value),
            )
        });

        let mut boxes = BTreeMap::new();
        let inputs = Inputs {
            figure,
            kit,
            measure,
            charts,
            key_card_dims,
        };
        for decl in &figure.boxes {
            if let Some(measured) = measured_box(&inputs, decl, &mut wraps, &mut found) {
                boxes.insert(&decl.name.value, measured);
            }
        }

        let (labels, ends) = edge_labels(figure, kit, measure, &mut wraps, &mut found);

        let zones: Vec<MeasuredZone<'a>> = figure
            .decor
            .zones
            .iter()
            .filter_map(|z| crate::scallop::measured_zone(figure, kit, z, measure, &mut found))
            .collect();
        let callouts: Vec<MeasuredCallout<'a>> = figure
            .decor
            .callouts
            .iter()
            .filter_map(|c| measured_callout(figure, kit, c, measure, &mut found))
            .collect();

        let title_lift = title.as_ref().map_or(0, above_capitals);
        let top = Sides::new(kit.spacing.margin, 0).top;

        if found.is_empty() {
            let mut measured = Measured {
                figure,
                kit,
                title,
                subtitle,
                title_lift: floor_whole(title_lift).clamp(0, top),
                boxes,
                labels,
                ends,
                key,
                key_card_title,
                zones,
                callouts,
                grids,
                paths: search::Memo::default(),
            };
            reflow_stretched(&mut measured, measure, &mut wraps);
            Ok(measured)
        } else {
            Err(found)
        }
    }
}

/// The figure's grid first, and every container's after the grid that holds it.
fn grids_outside_in(figure: &Figure) -> Vec<(Option<&Name>, &Grid)> {
    let mut grids = vec![(None, &figure.grid)];
    let mut next = 0;
    while let Some(&(_, grid)) = grids.get(next) {
        for area in grid.areas.value.areas() {
            if let Some(decl) = figure.box_named(&area.name)
                && let Some(inner) = &decl.inside.container
            {
                grids.push((Some(&decl.name.value), &inner.grid));
            }
        }
        next = next.saturating_add(1);
    }
    grids
}

/// The refusal of a figure that would draw more items than a scene holds.
fn too_many_items(figure: &Figure) -> Option<Diagnostic> {
    // The title, then an item for each box, label, note and word of a table, and for each edge's label.
    let items = figure.boxes.iter().fold(1_usize, |n, b| {
        n.saturating_add(2)
            .saturating_add(usize::from(b.note.is_some()))
            .saturating_add(
                b.inside
                    .table
                    .as_ref()
                    .map_or(0, |t| t.lines.len().saturating_mul(3)),
            )
    });
    let items = items
        .saturating_add(figure.edges.len())
        .saturating_add(figure.decor.key.len().saturating_mul(2));
    (items > ITEM_LIMIT).then(|| {
        of_file(
            figure,
            Code::S016,
            format!("The figure draws {items} items; the most is {ITEM_LIMIT}."),
        )
    })
}

/// The title or subtitle, wrapped and shaped.
fn heading_caption(
    figure: &Figure,
    kit: &Kit,
    (part, style): (FigurePart, &TextStyle),
    measure: &dyn Measure,
    wraps: &mut WrapCache,
    found: &mut Vec<Diagnostic>,
) -> Option<Caption> {
    let said = figure.text_of(part)?;
    let limit = figure
        .wraps()
        .then_some(kit.typography.text.title.wrap_width)
        .flatten();
    let text = wrapped(
        &said.value,
        figure.settings.math,
        limit,
        style,
        measure,
        wraps,
    );
    Caption::shape(Some((text.as_ref(), style)), None, Flush::Left, measure)
        .map_err(|(_, error)| {
            found.push(text_fault(figure, &ItemRef::Figure(part), said, error));
        })
        .ok()
}

/// The title of a framed `[key]` card.
fn card_title(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<Caption> {
    figure.decor.key_card.title.as_ref().and_then(|t| {
        Caption::shape(
            Some((t.value.as_str(), &kit.typography.text.group)),
            None,
            Flush::Left,
            measure,
        )
        .map_err(|(_, error)| {
            found.push(text_fault(
                figure,
                &ItemRef::Figure(FigurePart::KeyTitle),
                t,
                error,
            ));
        })
        .ok()
    })
}

/// Shapes every edge label that says something.
fn edge_labels(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
    wraps: &mut WrapCache,
    found: &mut Vec<Diagnostic>,
) -> (BTreeMap<usize, Text>, BTreeMap<(usize, bool), Text>) {
    let mut labels = BTreeMap::new();
    let mut ends = BTreeMap::new();
    for (number, edge) in figure.edges.iter().enumerate() {
        let said = |text: &&Located<String>| !text.value.trim().is_empty();
        let texts: Vec<(Option<bool>, &Located<String>)> = [
            (None, &edge.labels.main),
            (Some(false), &edge.labels.from),
            (Some(true), &edge.labels.to),
        ]
        .into_iter()
        .filter_map(|(end, text)| Some((end, text.as_ref().filter(said)?)))
        .collect();
        let item_of = |end: Option<bool>| {
            end.map_or(ItemRef::EdgeLabel(number), |to| {
                ItemRef::EndLabel(number, to)
            })
        };
        let Some(&(first, _)) = texts.first() else {
            continue;
        };
        let item = item_of(first);
        let style = match &edge.labels.role {
            Some(name) => {
                let style = kit.text_style(name.value.as_str());
                if style.is_none() {
                    let mut diagnostic = Diagnostic::new(
                        Code::K003,
                        format!(
                            "The kit '{}' has no text role '{}'{}",
                            kit.identity.name,
                            name.value,
                            near::ending(name.value.as_str(), kit.text_style_names())
                        ),
                    );
                    diagnostic
                        .subjects
                        .push(figure.subject(Some(&item), &name.path, name.span));
                    found.push(diagnostic);
                }
                style
            }
            None => Some(&kit.typography.text.edge),
        };
        let Some(style) = style else { continue };
        let edge_wraps = edge
            .labels
            .wrap
            .as_ref()
            .map_or_else(|| figure.wraps(), |w| w.value);
        let limit = edge_wraps.then_some(style.wrap_width).flatten();
        for (end, label) in texts {
            let text = wrapped(
                &label.value,
                figure.settings.math,
                limit,
                style,
                measure,
                wraps,
            );
            match Text::shape(text.as_ref(), style, measure) {
                Ok(text) => {
                    match end {
                        None => labels.insert(number, text),
                        Some(to) => ends.insert((number, to), text),
                    };
                }
                Err(error) => found.push(text_fault(figure, &item_of(end), label, error)),
            }
        }
    }
    (labels, ends)
}

/// The room between the top of a caption and the top of a capital on its first line. The
/// height of a capital is that of its style, so that every title sits alike whatever it says.
fn above_capitals(caption: &Caption) -> i64 {
    // A font without an `H` has no such height, and its title is not lifted.
    let block = caption.label.as_ref().filter(|block| block.capitals > 0);
    let first = block.and_then(|block| Some((block, block.lines.first()?)));
    first.map_or(0, |(block, line)| {
        sub(add(caption.label_top, line.baseline), block.capitals)
    })
}

pub(crate) fn text_fault(
    figure: &Figure,
    item: &ItemRef,
    text: &Located<String>,
    error: TextError,
) -> Diagnostic {
    error.diagnostic(figure, Some(item), &text.path, text.span, &text.value)
}

fn measured_callout<'a>(
    figure: &Figure,
    kit: &'a Kit,
    decl: &'a CalloutDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredCallout<'a>> {
    let color = decl
        .color
        .as_ref()
        .and_then(|c| kit.palette.colors.get(&c.value).copied())
        .unwrap_or(kit.palette.neutral);
    let note = decl
        .note
        .as_ref()
        .map(|n| (n.value.as_str(), &kit.typography.text.note));
    let caption = match Caption::shape(
        Some((decl.label.value.as_str(), &kit.typography.text.note)),
        note,
        Flush::Left,
        measure,
    ) {
        Ok(cap) => cap,
        Err((_, error)) => {
            found.push(text_fault(
                figure,
                &ItemRef::BoxNote(decl.name.value.clone()),
                &decl.label,
                error,
            ));
            return None;
        }
    };
    Some(MeasuredCallout {
        decl,
        color,
        caption,
    })
}
