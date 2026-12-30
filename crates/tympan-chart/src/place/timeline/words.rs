//! The words of a timeline: the colour they take, whether they fit a bar, and their lines set as
//! one item.

use tympan_kernel::{Item, Role};
use tympan_model::breaks;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{ColorRole, Kit, Rgb8, TextStyle};
use tympan_model::span::Span;

use crate::place::colors::no_colour;
use crate::place::frame::{baseline, line_box};
use crate::place::geometry::{U, up};
use crate::place::sheet::{At, Set, Sheet, origin};

/// The colours of the role `name`.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(super) fn role_of(
    figure: &Figure,
    kit: &Kit,
    name: &Name,
    path: &str,
    span: Span,
) -> Result<ColorRole, Diagnostic> {
    let found = kit.palette.colors.iter().find(|(n, _)| *n == name);
    found.map(|(_, role)| *role).ok_or_else(|| {
        let message = no_colour(kit, path, name.as_str());
        let mut diagnostic = Diagnostic::new(Code::K003, message);
        diagnostic.subjects.push(figure.subject(None, path, span));
        diagnostic
    })
}
/// The whole units that hold `length`.
pub(super) fn units(length: i32) -> i32 {
    up(length).div_euclid(U)
}
/// Measures `label`'s lines and checks whether they fit inside a bar `bar_width` wide. For a
/// single-line span label that does not fit as written, first tries breaking it into two balanced
/// lines inside the bar; keeps the original lines when it still does not fit.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(super) fn fit_label(
    sheet: &Sheet<'_>,
    label: &tympan_model::span::Located<String>,
    style: &TextStyle,
    point: bool,
    bar_width: i32,
    padding: i32,
) -> Result<(Vec<Set>, i32, i32, i32, bool), Diagnostic> {
    let measure = |text: &str| -> Result<(Vec<Set>, i32, i32, i32), Diagnostic> {
        let sets = sheet.set_lines(text, style, &label.path, label.span)?;
        let (mut wide, mut inked, mut high) = (0_i32, 0_i32, 0_i32);
        for set in &sets {
            wide = wide.max(set.width());
            let ink = set.line.unfitted;
            inked = inked.max(ink.x1.saturating_sub(ink.x0));
            high = high.saturating_add(line_box(set, style));
        }
        Ok((sets, wide, inked, high))
    };
    let fits_in =
        |inked: i32| !point && inked.saturating_add(padding.saturating_mul(2)) <= bar_width;
    let (sets, wide, inked, high) = measure(&label.value)?;
    if fits_in(inked) {
        return Ok((sets, wide, inked, high, true));
    }
    if !point && !label.value.contains('\n') {
        let mut line_width = |part: &str| {
            let line = sheet.measure.shape(part, style).ok()?;
            let ink = line.unfitted;
            Some(ink.x1.saturating_sub(ink.x0))
        };
        if let Some(at) = breaks::balanced(&label.value, false, 1, &mut line_width)
            .into_iter()
            .next()
            && let Some(&split) = at.first()
            && let (Some(first), Some(second)) = (
                label.value.get(..split),
                label.value.get(split.saturating_add(1)..),
            )
        {
            let broken = format!("{first}\n{second}");
            let (broken_sets, broken_wide, broken_inked, broken_high) = measure(&broken)?;
            if fits_in(broken_inked) {
                return Ok((broken_sets, broken_wide, broken_inked, broken_high, true));
            }
        }
    }
    if !point
        && sheet.figure.wraps()
        && let Some(limit) = style.wrap_width
        && !label.value.contains('\n')
    {
        let mut line_width = |part: &str| sheet.measure.shape(part, style).ok().map(|l| l.advance);
        let wrapped = breaks::wrap_to(
            &label.value,
            sheet.figure.settings.math,
            limit,
            &mut line_width,
        );
        if wrapped != label.value {
            let (wrapped_sets, wrapped_wide, wrapped_inked, wrapped_high) = measure(&wrapped)?;
            return Ok((
                wrapped_sets,
                wrapped_wide,
                wrapped_inked,
                wrapped_high,
                false,
            ));
        }
    }
    Ok((sets, wide, inked, high, false))
}

/// The lines of one text from `top` down, as one item held by `parent`.
pub(super) fn block(
    sheet: &mut Sheet<'_>,
    sets: Vec<Set>,
    style: &TextStyle,
    (at, x, top): (At, i32, i32),
    color: Rgb8,
    parent: usize,
    what: ItemRef,
) {
    block_aligned(sheet, sets, style, top, color, parent, what, |set, y| {
        origin(set, at, x, y)
    });
}

/// Like [`block`], with each line's right ink edge flush at `right`.
pub(super) fn block_right_ink(
    sheet: &mut Sheet<'_>,
    sets: Vec<Set>,
    style: &TextStyle,
    (right, top): (i32, i32),
    color: Rgb8,
    parent: usize,
    what: ItemRef,
) {
    block_aligned(sheet, sets, style, top, color, parent, what, |set, y| {
        let ink = set.line.unfitted;
        let left = right.saturating_sub(ink.x1.saturating_sub(ink.x0));
        origin(set, At::Ink, left, y)
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "a block is its text, style, vertical place, colour, parent, name and line origin"
)]
pub(super) fn block_aligned(
    sheet: &mut Sheet<'_>,
    sets: Vec<Set>,
    style: &TextStyle,
    top: i32,
    color: Rgb8,
    parent: usize,
    what: ItemRef,
    place: impl Fn(&Set, i32) -> Point,
) {
    let mut all: Option<Rect> = None;
    let mut set_down = Vec::new();
    let mut line = top;
    for set in sets {
        let y = line.saturating_add(baseline(&set, style));
        line = line.saturating_add(line_box(&set, style));
        let origin = place(&set, y);
        let ink = set.line.unfitted;
        if ink.x0 >= ink.x1 || ink.y0 >= ink.y1 {
            continue;
        }
        let rect = Rect {
            x0: origin.x.saturating_add(ink.x0),
            y0: origin.y.saturating_add(ink.y0),
            x1: origin.x.saturating_add(ink.x1),
            y1: origin.y.saturating_add(ink.y1),
        };
        all = Some(all.map_or(rect, |a: Rect| Rect {
            x0: a.x0.min(rect.x0),
            y0: a.y0.min(rect.y0),
            x1: a.x1.max(rect.x1),
            y1: a.y1.max(rect.y1),
        }));
        set_down.push((set.line, origin));
    }
    let Some(rect) = all else { return };
    let item = sheet.table.push(what);
    sheet.items.push(Item {
        role: Role::Label,
        rect,
        slot: rect,
        parent: Some(parent),
        edge: None,
    });
    for (line, origin) in set_down {
        sheet.ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Glyphs {
                line,
                origin,
                color,
            },
        });
    }
}
