//! The boxes, key entries, zones and callouts once their roles are looked up and their text
//! is shaped.

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::figure::{BoxDecl, CalloutDecl, Heading, ZoneDecl};
use tympan_model::kit::{BoxStyle, ColorRole, Symbol};
use tympan_model::outline::BoxShape;

use crate::block::{Caption, add, up_whole};
use crate::slots::SetSlots;
use crate::table::SetTable;

/// One box with its roles looked up and its text shaped.
pub(crate) struct MeasuredBox<'a> {
    pub decl: &'a BoxDecl,
    /// The style, with the box's own `border`.
    pub style: BoxStyle,
    pub color: ColorRole,
    /// Whether the box or its style names a colour.
    pub coloured: bool,
    pub caption: Caption,
    pub symbol: Option<&'a Symbol>,
    pub symbol_width: i64,
    pub symbol_height: i64,
    /// Between the symbol and the caption.
    pub symbol_gap: i64,
    /// The rows of a table, whose head is the caption.
    pub table: Option<SetTable>,
    /// The rows of a unified `slots` compartment card (`#88`).
    pub slots: Option<SetSlots>,
    /// Optional quiet footer caption inside the bottom of a box/container (`#426`).
    pub footer: Option<Caption>,
    /// Pre-measured content rectangle `(width, height)` for an embedded chart box or grid-placed
    /// `[key]` legend card.
    pub chart_content: Option<(i64, i64)>,
}

impl MeasuredBox<'_> {
    /// How far words without a box hang out of their cell at the side they are flush with, left
    /// and right: their side padding, so that the words and not the air round them line up with
    /// the boxes of the column. That air is still theirs: the checker judges the whole frame.
    pub(crate) fn hang(&self) -> (i64, i64) {
        if self.style.shape == BoxShape::Text {
            let padding = self.style.padding;
            (i64::from(padding.left), i64::from(padding.right))
        } else {
            (0, 0)
        }
    }

    /// The symbol and caption side by side, a whole table/slots card, or an embedded chart's
    /// content rect.
    pub(crate) fn head(&self) -> (i64, i64) {
        if let Some(content) = self.chart_content {
            return content;
        }
        if let Some(table) = &self.table {
            return (table.width, table.height);
        }
        if let Some(slots) = &self.slots {
            return (slots.width, slots.height);
        }
        let mut w = add(add(self.symbol_width, self.symbol_gap), self.caption.width);
        let mut h = self.caption.height.max(self.symbol_height);
        if self.decl.inside.container.is_none()
            && let Some(foot) = &self.footer
            && !foot.is_empty()
        {
            w = w.max(foot.width);
            h = add(add(h, 6 * i64::from(SUBUNITS_PER_UNIT)), foot.height);
        }
        (w, h)
    }

    /// Bottom footer band height reserved inside a container (`0` when no footer).
    pub(crate) fn footer_band(&self) -> i64 {
        match &self.footer {
            Some(f) if !f.is_empty() => add(up_whole(f.height), 8 * i64::from(SUBUNITS_PER_UNIT)),
            _ => 0,
        }
    }

    /// Whether a container's heading is at its bottom edge.
    pub(crate) fn heading_below(&self) -> bool {
        let container = self.decl.inside.container.as_ref();
        let heading = container.and_then(|c| c.heading.as_ref());
        matches!(
            heading.map(|h| h.value),
            Some(Heading::Sw | Heading::S | Heading::Se)
        )
    }
}

/// What a `[[key]]` entry draws beside its label.
pub(crate) enum KeySwatch {
    /// A short horizontal line sample (`style` set).
    Line {
        stroke: i32,
        dash: Option<(i32, i32)>,
    },
    /// A small box swatch (`color`, `border`, or `shape` without `style`).
    Box { style: BoxStyle, shape: BoxShape },
}

/// One `[[key]]` entry with its roles looked up and its label shaped.
pub(crate) struct MeasuredKey {
    pub swatch: KeySwatch,
    pub color: ColorRole,
    pub caption: Caption,
}

/// One `[zone.<id>]` backdrop with its colours and captions resolved (`#426`).
pub(crate) struct MeasuredZone<'a> {
    pub decl: &'a ZoneDecl,
    pub color: ColorRole,
    pub filled: bool,
    pub border: Option<tympan_model::kit::BorderStyle>,
    pub label: Option<Caption>,
    pub footer: Option<Caption>,
}

/// One `[callout.<id>]` anchored caption with its text shaped (`#426`).
pub(crate) struct MeasuredCallout<'a> {
    pub decl: &'a CalloutDecl,
    pub color: ColorRole,
    pub caption: Caption,
}
