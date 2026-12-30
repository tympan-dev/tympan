//! The words of a box, wrapped and shaped.

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::Diagnostic;
use tympan_model::figure::BoxDecl;
use tympan_model::id::ItemRef;
use tympan_model::kit::{BoxStyle, TextStyle};
use tympan_model::outline::BoxShape;

use super::measured_box::{Inputs, SymbolRoom};
use super::{Sides, text_fault};
use crate::block::{Caption, Flush, add, floor_whole, sub, to_i32};
use crate::reflow::{WrapCache, wrapped};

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
    let box_wraps = decl.inside.table.is_none()
        && decl
            .wrap
            .as_ref()
            .map_or_else(|| figure.wraps(), |w| w.value);
    if !box_wraps {
        return None;
    }
    let fixed_room = decl.geometry.width.as_ref().map(|w| {
        let box_width = floor_whole(i64::from(w.value).max(0));
        let inset = Sides::new(style.padding, style.stroke).across();
        to_i32(sub(box_width, add(inset, add(symbol.width, symbol.gap))).max(0))
    });
    let footnote = words
        && decl
            .look
            .text
            .as_ref()
            .is_some_and(|t| t.value.as_str() == "note")
        && decl.geometry.width.is_none()
        && kit.typography.text.note.wrap_width.is_some();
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
pub(super) fn captions(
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
        figure.settings.math,
        measure_for(text.wrap_width),
        text,
        measure,
        wraps,
    );
    let note_text = decl.note.as_ref().map(|n| {
        wrapped(
            &n.value,
            figure.settings.math,
            measure_for(kit.typography.text.note.wrap_width),
            &kit.typography.text.note,
            measure,
            wraps,
        )
    });
    let label = Some((label_text.as_ref(), text));
    let note = note_text.as_deref().map(|n| (n, &kit.typography.text.note));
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
    let footer = match &decl.inside.footer {
        Some(f) if !f.value.trim().is_empty() => {
            match Caption::shape(
                Some((f.value.as_str(), &kit.typography.text.note)),
                None,
                if decl.inside.container.is_some() {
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

/// Wrap measure for a `shape = "text"` box with `text = "note"` and no stated `width`, in
/// sub-units (560 scene units).
const TEXT_NOTE_WRAP_WIDTH: i32 = 560 * SUBUNITS_PER_UNIT;
