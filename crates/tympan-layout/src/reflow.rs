//! Text wrapping cache and Pass-2 stretched-width reflow (`#444`).
//!
//! Pass 1 wraps every auto-sized box at the kit's single-column measure (`136u`) so narrow
//! spanned boxes never bloat sibling columns. Once Pass 1 resolves baseline column tracks,
//! [`reflow_stretched`] re-wraps any horizontally stretching box (`align = "stretch"` or a
//! stretched container) that wrapped in Pass 1 to fill its resolved stretched interior room.

use std::borrow::Cow;
use std::collections::BTreeMap;

use tympan_model::breaks;
use tympan_model::figure::{Align, BoxDecl};
use tympan_model::kit::{FontId, Kit, TextStyle};
use tympan_model::outline::BoxShape;
use tympan_model::text::Measure;

use crate::block::{Caption, add, sub, to_i32};
use crate::grid::Demand;
use crate::overrides;
use crate::place::{Measured, MeasuredBox, Sides};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct WrapStyle {
    font: FontId,
    size: i32,
    weight: u16,
    optical_size: Option<i32>,
    tracking: i32,
    uppercase: bool,
    mono: Option<FontId>,
    italic: Option<FontId>,
    fallbacks: Vec<FontId>,
    features: Vec<([u8; 4], u32)>,
}

impl WrapStyle {
    fn of(style: &TextStyle) -> Self {
        Self {
            font: style.font,
            size: style.size,
            weight: style.weight,
            optical_size: style.optical_size,
            tracking: style.tracking,
            uppercase: style.uppercase,
            mono: style.mono,
            italic: style.italic,
            fallbacks: style.fallbacks.clone(),
            features: style
                .features
                .iter()
                .map(|f| (f.tag(), f.value()))
                .collect(),
        }
    }
}

/// Memoizes text wrapping and shaped line advances across Pass 1 and Pass 2 reflow.
#[derive(Default)]
pub(crate) struct WrapCache {
    wrapped: BTreeMap<(String, bool, i32, WrapStyle), String>,
    widths: BTreeMap<(String, WrapStyle), Option<i32>>,
}

/// Wraps `text` to `limit` sub-units (when `Some`) using Knuth–Plass breaks, memoized in `wraps`.
pub(crate) fn wrapped<'a>(
    text: &'a str,
    math: bool,
    limit: Option<i32>,
    style: &TextStyle,
    measure: &dyn Measure,
    wraps: &mut WrapCache,
) -> Cow<'a, str> {
    let Some(limit) = limit else {
        return Cow::Borrowed(text);
    };
    if text.is_empty() || text.contains('\n') {
        return Cow::Borrowed(text);
    }
    let style_key = WrapStyle::of(style);
    let key = (text.to_owned(), math, limit, style_key.clone());
    if let Some(cached) = wraps.wrapped.get(&key) {
        return Cow::Owned(cached.clone());
    }
    let mut line_width = |line: &str| {
        let wkey = (line.to_owned(), style_key.clone());
        if let Some(&width) = wraps.widths.get(&wkey) {
            return width;
        }
        let width = measure.shape(line, style).ok().map(|l| l.advance);
        wraps.widths.insert(wkey, width);
        width
    };
    let out = breaks::wrap_to(text, math, limit, &mut line_width);
    wraps.wrapped.insert(key, out.clone());
    Cow::Owned(out)
}

/// Whether `b` stretches horizontally to its grid cell or spanned columns (matching
/// `global::stretches_on(b, true)`).
pub(crate) fn stretches_x(b: &MeasuredBox<'_>) -> bool {
    let (ax, _) = overrides::alignment(b.decl);
    b.style.shape.stretches()
        && b.decl.geometry.width.is_none()
        && match ax {
            Some(Align::Stretch) => true,
            None => b.decl.inside.container.is_some(),
            Some(Align::Start | Align::Center | Align::End) => false,
        }
}

fn label_text_style<'a>(kit: &'a Kit, decl: &BoxDecl) -> &'a TextStyle {
    let default_text = if decl.inside.container.is_some() {
        &kit.typography.text.group
    } else if decl.inside.table.is_some() {
        &kit.boxes.table.head_text
    } else {
        &kit.typography.text.label
    };
    decl.look
        .text
        .as_ref()
        .and_then(|name| kit.text_style(name.value.as_str()))
        .unwrap_or(default_text)
}

fn caption_wrapped_in_pass1(caption: &Caption) -> bool {
    caption.label.as_ref().is_some_and(|l| l.lines.len() > 1)
        || caption.note.as_ref().is_some_and(|n| n.lines.len() > 1)
}

/// Runs a baseline Pass-1 placement and re-wraps any stretched box whose resolved interior text
/// room exceeds its Pass-1 wrap limit (`#444`).
pub(crate) fn reflow_stretched(
    measured: &mut Measured<'_>,
    measure: &dyn Measure,
    wraps: &mut WrapCache,
) {
    let Ok((baseline, _, _)) = measured.arrange_pair(&Demand::default(), false) else {
        return;
    };
    let figure = measured.figure;
    let kit = measured.kit;
    for (&name, b) in &mut measured.boxes {
        if !stretches_x(b)
            || b.table.is_some()
            || b.slots.is_some()
            || b.decl.is_chart
            || b.decl.is_key
            || b.style.shape == BoxShape::Text
        {
            continue;
        }
        let box_wraps = b
            .decl
            .wrap
            .as_ref()
            .map_or_else(|| figure.wraps(), |w| w.value);
        if !box_wraps || !caption_wrapped_in_pass1(&b.caption) {
            continue;
        }
        let Some(frame) = baseline.boxes.get(name) else {
            continue;
        };
        let stretched_w = sub(i64::from(frame.rect.x1), i64::from(frame.rect.x0));
        let inset = Sides::new(b.style.padding, b.style.stroke).across();
        let avail_room = to_i32(sub(
            stretched_w,
            add(inset, add(b.symbol_width, b.symbol_gap)),
        ));
        let label_style = label_text_style(kit, b.decl);
        let label_limit = label_style.wrap_width.map(|w| w.max(avail_room));
        let note_limit = kit
            .typography
            .text
            .note
            .wrap_width
            .map(|w| w.max(avail_room));
        let grew_label = label_style.wrap_width.is_some_and(|w| avail_room > w);
        let grew_note = kit
            .typography
            .text
            .note
            .wrap_width
            .is_some_and(|w| avail_room > w);
        if !grew_label && !grew_note {
            continue;
        }
        let label_text = wrapped(
            &b.decl.label.value,
            figure.settings.math,
            label_limit,
            label_style,
            measure,
            wraps,
        );
        let note_text = b.decl.note.as_ref().map(|n| {
            wrapped(
                &n.value,
                figure.settings.math,
                note_limit,
                &kit.typography.text.note,
                measure,
                wraps,
            )
        });
        let label = Some((label_text.as_ref(), label_style));
        let note = note_text.as_deref().map(|n| (n, &kit.typography.text.note));
        if let Ok(next) = Caption::shape(label, note, b.caption.flush, measure) {
            b.caption = next;
        }
    }
}
