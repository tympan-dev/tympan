//! `[figure].target`: the page the figure is placed on.

use tympan_model::figure::{PrintTarget, ScreenTarget, Target};
use tympan_model::span::Located;

use crate::read::{Field, Least, Table};
use crate::sink::Sink;

/// `[figure].target` string preset: `"column"` (830), `"wide"` (1120), or `"slide"` (1280).
pub(crate) fn target_preset(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    field: &Field<'_, '_>,
) -> Option<Target> {
    let words = [
        ("column", 830 * 1024),
        ("wide", 1120 * 1024),
        ("slide", 1280 * 1024),
    ];
    let width = table.word(sink, field, &words)?;
    Some(Target {
        print: None,
        screen: Some(ScreenTarget {
            width_px: Located::new(width, field.node.span, field.path.clone()),
            min_px: None,
        }),
    })
}

/// `[figure.target]`: a printed page, a screen page or both. A screen's `min_px` may be left to
/// the kit; every other key comes with its pair.
pub(crate) fn target(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Target> {
    table.known_keys(
        sink,
        &["width_mm", "min_pt", "width_px", "min_px"],
        |_, _| None,
    );
    let mut size = |key: &str, what: &str, required: bool| {
        let field = if required {
            table.require(sink, key, what)?
        } else {
            table.get(key)?
        };
        let value = table.length(sink, &field, Least::Above0)?;
        Some(Located::new(value, field.node.span, field.path))
    };
    let written = |key: &str| table.get(key).is_some();
    let screen = written("width_px") || written("min_px");
    // With neither pair begun, the print pair is asked for, as it always was.
    let print = written("width_mm") || written("min_pt") || !screen;
    let print = print.then(|| {
        let width_mm = size("width_mm", "the placed width in millimetres", true);
        let min_pt = size("min_pt", "the smallest type allowed there, in points", true);
        Some(PrintTarget {
            width_mm: width_mm?,
            min_pt: min_pt?,
        })
    });
    let screen = screen.then(|| {
        let width_px = size("width_px", "the page's width in pixels", true);
        let min_px = written("min_px").then(|| size("min_px", "", false));
        Some(ScreenTarget {
            width_px: width_px?,
            min_px: match min_px {
                Some(read) => Some(read?),
                None => None,
            },
        })
    });
    Some(Target {
        print: match print {
            Some(read) => Some(read?),
            None => None,
        },
        screen: match screen {
            Some(read) => Some(read?),
            None => None,
        },
    })
}
