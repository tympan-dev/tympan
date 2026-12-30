//! One box, measured: its style composed, its words wrapped and shaped.

use std::collections::BTreeMap;

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{
    Align, BoxContentKind, BoxDecl, BoxRole, Figure, Heading, Side, Surface,
};
use tympan_model::geom::Insets;
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Symbol, TextStyle};
use tympan_model::outline::BoxShape;
use tympan_model::shape_pack;
use tympan_model::span::Located;
use tympan_model::text::Measure;

use super::roles::{Lookup, Roles};
use super::{LEAST_SYMBOL_GAP, MeasuredBox, Sides, text_fault};
use crate::block::{Caption, Flush, add, floor_whole, half, sub, to_i32};
use crate::overrides;
use crate::reflow::{WrapCache, wrapped};
use crate::slots::SetSlots;
use crate::table::SetTable;

/// What every box of a figure is measured from.
pub(super) struct Inputs<'m, 'a> {
    pub(super) figure: &'a Figure,
    pub(super) kit: &'a Kit,
    pub(super) measure: &'m dyn Measure,
    pub(super) charts: &'m BTreeMap<Name, (i32, i32)>,
    pub(super) key_card_dims: Option<(i64, i64)>,
}

/// The symbol of a box and the room it takes.
#[derive(Clone, Copy)]
struct SymbolRoom<'a> {
    symbol: Option<&'a Symbol>,
    width: i64,
    height: i64,
    /// Between the symbol and the caption.
    gap: i64,
}

pub(super) fn measured_box<'a>(
    inputs: &Inputs<'_, 'a>,
    decl: &'a BoxDecl,
    wraps: &mut WrapCache,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredBox<'a>> {
    if decl.is_key {
        return key_card_box(inputs, decl);
    }
    if decl.is_chart {
        return chart_box(inputs, decl);
    }
    let (figure, kit, measure) = (inputs.figure, inputs.kit, inputs.measure);
    let mut lookup = Lookup {
        figure,
        kit,
        item: ItemRef::Box(decl.name.value.clone()),
        found: &mut *found,
    };
    let roles = lookup.roles(decl)?;
    if !shape_suits(&mut lookup, decl, roles.style) {
        return None;
    }
    let style = composed(figure, kit, decl, &roles);
    let words = roles.style.shape == BoxShape::Text;
    let flush = flush(decl, words);
    let symbol = symbol_room(decl, &style, roles.symbol);
    let (caption, footer) = captions(
        inputs,
        decl,
        (&style, roles.text, flush),
        symbol,
        wraps,
        found,
    )?;

    let table = match &decl.table {
        Some(table) => {
            let of = (decl, table);
            Some(SetTable::new(figure, kit, of, &caption, measure, found)?)
        }
        None => None,
    };
    let slots = match &decl.slots {
        Some(s) => Some(SetSlots::new(
            figure,
            kit,
            decl,
            s,
            &caption,
            footer.as_ref(),
            measure,
            found,
        )?),
        None => None,
    };

    Some(MeasuredBox {
        decl,
        style,
        color: roles.color.unwrap_or(kit.neutral),
        coloured: roles.color.is_some(),
        caption,
        symbol: symbol.symbol,
        symbol_width: symbol.width,
        symbol_height: symbol.height,
        symbol_gap: symbol.gap,
        table,
        slots,
        footer,
        chart_content: None,
    })
}

/// The box of a framed `[key]` legend placed in a grid: its content is the card's.
fn key_card_box<'a>(inputs: &Inputs<'_, 'a>, decl: &'a BoxDecl) -> Option<MeasuredBox<'a>> {
    let (figure, kit, measure) = (inputs.figure, inputs.kit, inputs.measure);
    let key_card_dims = inputs.key_card_dims;
    let caption = Caption::shape(None, None, Flush::Left, measure).ok()?;
    let mut style = kit.plain.clone();
    style.widths = Vec::new();
    style.padding = Insets {
        top: 10 * SUBUNITS_PER_UNIT,
        right: 12 * SUBUNITS_PER_UNIT,
        bottom: 10 * SUBUNITS_PER_UNIT,
        left: 12 * SUBUNITS_PER_UNIT,
    };
    if figure
        .key_card
        .surface
        .as_ref()
        .is_some_and(|s| s.value == Surface::None)
    {
        style.stroke = 0;
    }
    Some(MeasuredBox {
        decl,
        style,
        color: kit.panel_depths[0],
        coloured: false,
        caption,
        symbol: None,
        symbol_width: 0,
        symbol_height: 0,
        symbol_gap: 0,
        table: None,
        slots: None,
        footer: None,
        chart_content: key_card_dims.or(Some((
            80 * i64::from(SUBUNITS_PER_UNIT),
            32 * i64::from(SUBUNITS_PER_UNIT),
        ))),
    })
}

/// The box of an embedded chart: a panel round the chart's own size.
fn chart_box<'a>(inputs: &Inputs<'_, 'a>, decl: &'a BoxDecl) -> Option<MeasuredBox<'a>> {
    let (kit, measure, charts) = (inputs.kit, inputs.measure, inputs.charts);
    let border_line = kit
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel")
        .map_or(kit.neutral.line, |(_, r)| r.line);
    let color = ColorRole {
        fill: kit.paper,
        line: border_line,
        border: border_line,
        text: kit.ink,
        solid: kit.neutral.solid,
    };
    let caption = Caption::shape(None, None, Flush::Left, measure).ok()?;
    let chart_content = charts
        .get(&decl.name.value)
        .map(|&(w, h)| (i64::from(w), i64::from(h)));
    Some(MeasuredBox {
        decl,
        style: BoxStyle {
            widths: Vec::new(),
            ..kit.plain.clone()
        },
        color,
        coloured: false,
        caption,
        symbol: None,
        symbol_width: 0,
        symbol_height: 0,
        symbol_gap: 0,
        table: None,
        slots: None,
        footer: None,
        chart_content,
    })
}

/// Whether the style's shape can draw what the box asks of it: words alone have no border
/// and hold no grid.
fn shape_suits(lookup: &mut Lookup<'_, '_>, decl: &BoxDecl, style: &BoxStyle) -> bool {
    let words = style.shape == BoxShape::Text;
    if let Some(name) = &decl.style
        && decl.asks_words()
        && !words
    {
        lookup.unknown(
            "text shape",
            name,
            format!(
                ": its box style '{}' is a {}.",
                name.value,
                style.shape.name()
            ),
        );
        return false;
    }
    // A style may be named by `style` too, where the source cannot tell what it is.
    let taken = [
        ("border", decl.border.as_ref().map(|b| (&b.path, b.span))),
        (
            "areas",
            decl.container
                .as_ref()
                .map(|c| (&c.grid.areas.path, c.grid.areas.span)),
        ),
    ];
    if words && let Some((key, (path, span))) = taken.into_iter().find_map(|(k, at)| Some((k, at?)))
    {
        let mut diagnostic = Diagnostic::new(
            Code::S013,
            format!("`{key}` does not go with a box style that is only words."),
        );
        diagnostic
            .subjects
            .push(lookup.figure.subject(Some(&lookup.item), path, span));
        lookup.found.push(diagnostic);
        return false;
    }
    true
}

/// The box's style: its own `border` on the named style, then what its role, kind, shape,
/// accent and copies add.
fn composed(figure: &Figure, kit: &Kit, decl: &BoxDecl, roles: &Roles<'_>) -> BoxStyle {
    let mut style = roles
        .border
        .map_or_else(|| roles.style.clone(), |border| border.on(roles.style));
    // Compose `role = "primary"` stroke weight with patterned borders (`dashed`/`dotted`) that do
    // not explicitly override stroke thickness (#424).
    if roles.border.is_none_or(|b| b.stroke.is_none())
        && style.shape != BoxShape::Text
        && let Some(role) = decl.role.as_ref().map(|r| r.value)
    {
        let rs = match role {
            BoxRole::Primary => kit.role_styles.primary,
            BoxRole::Quiet => kit.role_styles.quiet,
        };
        if let Some(stroke) = rs.stroke {
            style.stroke = stroke;
        }
    }
    // Borderless subgrid (`surface = "none"` without explicit border) and `kind = "ellipsis"` (#426).
    if decl.is_borderless_group() {
        style.stroke = 0;
        if decl.label.value.trim().is_empty() && decl.note.is_none() {
            style.padding = Insets::default();
        }
    } else if decl.kind == BoxContentKind::Ellipsis {
        style.stroke = 0;
        style.shape = BoxShape::Text;
        style.padding = Insets {
            top: 4 * SUBUNITS_PER_UNIT,
            right: 6 * SUBUNITS_PER_UNIT,
            bottom: 4 * SUBUNITS_PER_UNIT,
            left: 6 * SUBUNITS_PER_UNIT,
        };
    }
    // Custom parametric shape padding from imported pack (#427, #233).
    if let Some(sh_name) = &decl.custom_shape
        && let Some(tmpl) = figure.shapes.get(&sh_name.value)
    {
        let pad = shape_pack::base_padding(tmpl);
        style.padding = Insets {
            top: style.padding.top.max(pad.top),
            right: style.padding.right.max(pad.right),
            bottom: style.padding.bottom.max(pad.bottom),
            left: style.padding.left.max(pad.left),
        };
    }
    add_accent_padding(&mut style, decl);
    // Multi-copy stepped stack (`copies = 2..4`) reserves room inside bottom-right so all echo
    // frames remain strictly inside `frame.rect` (#426).
    if let Some(c) = decl.copies.as_ref().map(|c| c.value)
        && c >= 2
    {
        let step = i32::from(c.saturating_sub(1)).saturating_mul(4 * SUBUNITS_PER_UNIT);
        style.padding.right = style.padding.right.saturating_add(step);
        style.padding.bottom = style.padding.bottom.saturating_add(step);
    }
    style
}

/// Which side the lines of a box's caption are flush with.
fn flush(decl: &BoxDecl, words: bool) -> Flush {
    let container = decl.container.is_some();
    match decl.container.as_ref().and_then(|c| c.heading.as_ref()) {
        // Beside a symbol, two texts centred on each other would leave it a ragged edge.
        _ if !container
            && decl.symbol.is_some()
            && !(words && overrides::alignment(decl).0 == Some(Align::End))
            && !decl.label.value.is_empty()
            && decl.note.as_ref().is_some_and(|n| !n.value.is_empty()) =>
        {
            Flush::Left
        }
        _ if decl.table.is_some() => Flush::Left,
        // Words alone are flush with the side they are placed at.
        _ if words => match overrides::alignment(decl).0 {
            Some(Align::Start) => Flush::Left,
            Some(Align::End) => Flush::Right,
            Some(Align::Center | Align::Stretch) | None => Flush::Center,
        },
        _ if !container => Flush::Center,
        Some(Located {
            value: Heading::N | Heading::S,
            ..
        }) => Flush::Center,
        Some(Located {
            value: Heading::Ne | Heading::Se,
            ..
        }) => Flush::Right,
        _ => Flush::Left,
    }
}

fn symbol_room<'a>(decl: &BoxDecl, style: &BoxStyle, symbol: Option<&'a Symbol>) -> SymbolRoom<'a> {
    let size = |from: i32, to: i32| sub(i64::from(to), i64::from(from)).max(0);
    let width = symbol.map_or(0, |s| size(s.bounds.x0, s.bounds.x1));
    let height = symbol.map_or(0, |s| size(s.bounds.y0, s.bounds.y1));
    let has_words =
        !decl.label.value.is_empty() || decl.note.as_ref().is_some_and(|n| !n.value.is_empty());
    // The model gives no symbol spacing: half the side padding reads as one group. A kit with
    // little or none still parts a symbol from its words.
    let gap = if symbol.is_some() && has_words {
        half(i64::from(style.padding.left).max(0)).max(LEAST_SYMBOL_GAP)
    } else {
        0
    };
    SymbolRoom {
        symbol,
        width,
        height,
        gap,
    }
}

/// The widest a line of each of the box's captions may be before it is wrapped.
fn wrap_limit(
    inputs: &Inputs<'_, '_>,
    decl: &BoxDecl,
    style: &BoxStyle,
    symbol: SymbolRoom<'_>,
    role: Option<i32>,
) -> Option<i32> {
    let (figure, kit) = (inputs.figure, inputs.kit);
    let words = style.shape == BoxShape::Text;
    let box_wraps = decl.table.is_none()
        && decl
            .wrap
            .as_ref()
            .map_or_else(|| figure.wraps(), |w| w.value);
    if !box_wraps {
        return None;
    }
    let fixed_room = decl.width.as_ref().map(|w| {
        let box_width = floor_whole(i64::from(w.value).max(0));
        let inset = Sides::new(style.padding, style.stroke).across();
        to_i32(sub(box_width, add(inset, add(symbol.width, symbol.gap))).max(0))
    });
    let footnote = words
        && decl
            .text
            .as_ref()
            .is_some_and(|t| t.value.as_str() == "note")
        && decl.width.is_none()
        && kit.text.note.wrap_width.is_some();
    let base = if footnote {
        Some(TEXT_NOTE_WRAP_WIDTH)
    } else {
        role
    }?;
    Some(match fixed_room {
        Some(room) if room < base => room,
        _ => base,
    })
}

/// The label and note of a box, and its footer.
fn captions(
    inputs: &Inputs<'_, '_>,
    decl: &BoxDecl,
    (style, text, flush): (&BoxStyle, &TextStyle, Flush),
    symbol: SymbolRoom<'_>,
    wraps: &mut WrapCache,
    found: &mut Vec<Diagnostic>,
) -> Option<(Caption, Option<Caption>)> {
    let (figure, kit, measure) = (inputs.figure, inputs.kit, inputs.measure);
    let measure_for = |role: Option<i32>| wrap_limit(inputs, decl, style, symbol, role);
    let label_text = wrapped(
        &decl.label.value,
        figure.math,
        measure_for(text.wrap_width),
        text,
        measure,
        wraps,
    );
    let note_text = decl.note.as_ref().map(|n| {
        wrapped(
            &n.value,
            figure.math,
            measure_for(kit.text.note.wrap_width),
            &kit.text.note,
            measure,
            wraps,
        )
    });
    let label = Some((label_text.as_ref(), text));
    let note = note_text.as_deref().map(|n| (n, &kit.text.note));
    let caption = match Caption::shape(label, note, flush, measure) {
        Ok(caption) => caption,
        Err((in_note, error)) => {
            let (part, source) = match (&decl.note, in_note) {
                (Some(note), true) => (ItemRef::BoxNote(decl.name.value.clone()), note),
                _ => (ItemRef::BoxLabel(decl.name.value.clone()), &decl.label),
            };
            found.push(text_fault(figure, &part, source, error));
            return None;
        }
    };
    let footer = match &decl.footer {
        Some(f) if !f.value.trim().is_empty() => {
            match Caption::shape(
                Some((f.value.as_str(), &kit.text.note)),
                None,
                if decl.container.is_some() {
                    Flush::Left
                } else {
                    Flush::Center
                },
                measure,
            ) {
                Ok(cap) => Some(cap),
                Err((_, error)) => {
                    found.push(text_fault(
                        figure,
                        &ItemRef::BoxNote(decl.name.value.clone()),
                        f,
                        error,
                    ));
                    return None;
                }
            }
        }
        _ => None,
    };
    Some((caption, footer))
}

/// Directional accent stripe reserves 6u on its side for rectangular boxes (`#426`, `#441`).
fn add_accent_padding(style: &mut BoxStyle, decl: &BoxDecl) {
    if decl.custom_shape.is_some() || style.shape != BoxShape::Rectangle || decl.table.is_some() {
        return;
    }
    let Some(side) = decl.accent.as_ref().map(|a| a.value) else {
        return;
    };
    let extra = 6 * SUBUNITS_PER_UNIT;
    match side {
        Side::W => style.padding.left = style.padding.left.saturating_add(extra),
        Side::E => style.padding.right = style.padding.right.saturating_add(extra),
        Side::N => style.padding.top = style.padding.top.saturating_add(extra),
        Side::S => style.padding.bottom = style.padding.bottom.saturating_add(extra),
    }
}

/// Wrap measure for a `shape = "text"` box with `text = "note"` and no stated `width`, in
/// sub-units (560 scene units).
const TEXT_NOTE_WRAP_WIDTH: i32 = 560 * SUBUNITS_PER_UNIT;
