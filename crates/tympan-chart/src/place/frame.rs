//! The frame of a figure: its titles, the chart's box and how a line of text sits in it.

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::geom::{Insets, Rect};
use tympan_model::id::{ChartPart, FigurePart, ItemRef, Name};
use tympan_model::kit::{Feature, Kit, TextStyle};
use tympan_model::span::{Located, Span};

use crate::place::geometry::{U, down, up};
use crate::place::sheet::{At, Set, Sheet};

/// G002 for a label too wide to stand anywhere.
pub(super) fn too_wide(
    figure: &Figure,
    (path, span): (&str, Span),
    width: i32,
    chart: i32,
    names: bool,
) -> Diagnostic {
    let units = |v: i32| v.saturating_add(U - 1).div_euclid(U);
    let message = format!(
        "{path}: {} {} units wide and the chart {}; shorten {}.",
        if names {
            "the names at the line ends are"
        } else {
            "the label is"
        },
        units(width),
        units(chart),
        if names { "them" } else { "it" },
    );
    let mut diagnostic = Diagnostic::new(Code::G002, message);
    diagnostic.subjects.push(figure.subject(None, path, span));
    diagnostic
}

/// The chart's box: the frame everything is placed in, and around it the room a snap to pixels
/// needs. Text at the frame's edge is exactly as wide as its place, and rounding it to whole
/// pixels moves it by up to one: a pixel is 2.1 units of this canvas when it is drawn 400 wide.
/// The box is not drawn, and the room never reaches past the margin.
pub(super) fn boxed(frame: Rect, canvas: Rect, margin: Insets) -> Rect {
    let room = up(canvas.x1.div_euclid(400));
    Rect {
        x0: frame.x0.saturating_sub(room.min(margin.left)),
        y0: frame.y0.saturating_sub(room.min(margin.top)),
        x1: frame.x1.saturating_add(room.min(margin.right)),
        y1: frame.y1.saturating_add(room.min(margin.bottom)),
    }
}

/// The chart's box: [`boxed`] for a standalone chart or timeline, or the tight content frame
/// (including any chart subtitle at its head) for a chart embedded inside a diagram.
pub(super) fn box_rect(
    figure: &Figure,
    frame: Rect,
    canvas: Rect,
    margin: Insets,
    title_width: i32,
) -> Rect {
    if figure.charts().standalone().is_some() || figure.timeline().is_some() {
        return boxed(frame, canvas, margin);
    }
    let slack = U.min(margin.left);
    Rect {
        x0: frame.x0.saturating_sub(slack),
        y0: margin.top.min(frame.y0),
        x1: up(frame.x1.max(frame.x0.saturating_add(title_width))).saturating_add(U),
        y1: up(frame.y1),
    }
}

/// Where a label centred at `x` stands so as not to leave `frame` on the right.
pub(super) fn within_box(set: &Set, x: i32, frame: Rect) -> (At, i32) {
    if x.saturating_add(set.width() >> 1) > frame.x1 {
        (At::Right, frame.x1)
    } else if x.saturating_sub(set.width() >> 1) < frame.x0 {
        (At::Left, frame.x0)
    } else {
        (At::Centre, x)
    }
}

/// `style` with figures of one width, for the values in cells, which stand in columns.
pub(super) fn tabular(style: &TextStyle) -> TextStyle {
    let mut style = style.clone();
    style.features.extend(Feature::new("tnum", 1));
    style
}

/// From the top of a line box to its baseline.
pub(super) fn baseline(set: &Set, style: &TextStyle) -> i32 {
    // A formula taller than its line opens the box above and below the words' place in it.
    let ascent = set.line.ascent.saturating_sub(set.line.over);
    let descent = set.line.descent.saturating_sub(set.line.under);
    let leading = style.line_height.saturating_sub(ascent);
    (leading.saturating_sub(descent) >> 1)
        .saturating_add(ascent)
        .saturating_add(set.line.over)
}

/// How high the line box of `set` is.
pub(super) fn line_box(set: &Set, style: &TextStyle) -> i32 {
    style
        .line_height
        .saturating_add(set.line.over)
        .saturating_add(set.line.under)
}

/// The figure's title and the chart's subtitle: where the chart's box starts below them, and
/// how wide they are. For a chart embedded inside a diagram, the figure's title is drawn by the
/// diagram itself and only this chart's subtitle stands at the head of its box.
pub(super) fn titles(
    sheet: &mut Sheet<'_>,
    figure: &Figure,
    (name, subtitle): (&Name, Option<&Located<String>>),
    kit: &Kit,
    note: &TextStyle,
) -> Result<(i32, i32), Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let text = &kit.typography.text;
    let margin = kit.spacing.margin;
    let left = margin.left;
    let name = name.clone();
    let standalone = figure.charts().standalone().is_some() || figure.timeline().is_some();
    let mut top = margin.top;
    let mut title_width = 0;
    if !standalone {
        if let Some(subtitle) = subtitle.filter(|t| !t.value.is_empty()) {
            let set = sheet
                .set(&subtitle.value, note, &subtitle.path, subtitle.span)
                .map_err(one)?;
            let y = top.saturating_add(baseline(&set, note));
            title_width = set.width();
            let what = ItemRef::Chart(name, ChartPart::Subtitle);
            let deep = line_box(&set, note);
            sheet.label(set, At::Ink, left, y, kit.palette.muted, Some(0), what);
            top = up(top.saturating_add(deep)).saturating_add(10 * U);
        }
        return Ok((top, title_width));
    }
    if let Some(title) = figure.header.title.as_ref().filter(|t| !t.value.is_empty()) {
        let set = sheet
            .set(&title.value, &text.title, &title.path, title.span)
            .map_err(one)?;
        // The margin ends at the top of the capitals, as in a diagram.
        let capital = sheet
            .set("H", &text.title, &title.path, title.span)
            .map_err(one)?;
        let reach = baseline(&capital, &text.title).saturating_add(capital.line.unfitted.y0);
        let lift = down(reach.clamp(0, margin.top));
        let line = margin.top.saturating_sub(lift);
        let y = line.saturating_add(baseline(&set, &text.title));
        let deep = line_box(&set, &text.title);
        title_width = set.width();
        sheet.label(
            set,
            At::Ink,
            left,
            y,
            kit.palette.ink,
            None,
            ItemRef::Figure(FigurePart::Title),
        );
        top = up(line.saturating_add(deep));
    }
    if let Some(subtitle) = subtitle.filter(|t| !t.value.is_empty()) {
        let set = sheet
            .set(&subtitle.value, note, &subtitle.path, subtitle.span)
            .map_err(one)?;
        let line = top.saturating_add(4 * U);
        let y = line.saturating_add(baseline(&set, note));
        title_width = title_width.max(set.width());
        let what = ItemRef::Chart(name.clone(), ChartPart::Subtitle);
        let deep = line_box(&set, note);
        sheet.label(set, At::Ink, left, y, kit.palette.muted, None, what);
        top = up(line.saturating_add(deep));
    }
    if top > margin.top {
        top = top.saturating_add(up(kit.spacing.title_gap));
    }
    Ok((top, title_width))
}

/// The line that says where the data is from, under everything else of the chart: the canvas with
/// room for it. A chart in a diagram holds it in its box, which grows to it.
pub(super) fn source_line(
    sheet: &mut Sheet<'_>,
    figure: &Figure,
    (name, source): (&Name, Option<&Located<String>>),
    kit: &Kit,
    canvas: Rect,
) -> Result<Rect, Vec<Diagnostic>> {
    let Some(source) = source.filter(|t| !t.value.is_empty()) else {
        return Ok(canvas);
    };
    let note = &kit.typography.text.note;
    let set = sheet
        .set(&source.value, note, &source.path, source.span)
        .map_err(|d| vec![d])?;
    let margin = kit.spacing.margin;
    let standalone = figure.charts().standalone().is_some() || figure.timeline().is_some();
    let line = canvas
        .y1
        .saturating_sub(margin.bottom)
        .saturating_add(8 * U);
    let y = line.saturating_add(baseline(&set, note));
    let foot = up(line.saturating_add(line_box(&set, note)));
    let right = up(margin
        .left
        .saturating_add(set.width())
        .saturating_add(margin.right));
    let grown = Rect {
        x1: canvas.x1.max(right),
        y1: foot.saturating_add(margin.bottom),
        ..canvas
    };
    let parent = if standalone { None } else { Some(0) };
    if parent.is_some()
        && let Some(item) = sheet.items.first_mut()
    {
        item.rect.x1 = item.rect.x1.max(grown.x1.saturating_sub(margin.right));
        item.rect.y1 = item.rect.y1.max(foot);
        item.slot = item.rect;
    }
    let what = ItemRef::Chart(name.clone(), ChartPart::Source);
    let ink = kit.palette.muted;
    sheet.label(set, At::Ink, margin.left, y, ink, parent, what);
    Ok(grown)
}
