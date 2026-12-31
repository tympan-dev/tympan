//! W002 and W026: text and lines with too little perceptual contrast against what is painted
//! behind them, by APCA-W3 `|L^c|` in exact integers and lookup tables ([diagnostics RFC,
//! "Diagnostic codes"]; [the look RFC]). The built-in kit's pairs are tested to pass; this is
//! for a kit that does not, and for a pairing no test lists.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes
//! [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md

use std::collections::BTreeSet;
pub(crate) use tympan_model::contrast::{
    APCA_BODY, APCA_NON_TEXT, apca_lc, apca_threshold, ratio, solid_ink,
};

use crate::contrast_bg::{behind, behind_excluding};
use tympan_model::diag::{Code, Contrast, Diagnostic, Nearest, Ratio};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, Drawn, ItemRef, KeyPart, Name};
use tympan_model::kit::{Kit, Rgb8};
use tympan_model::placed::Placed;
use tympan_model::span::Span;
use tympan_model::text::Line;

/// The role that draws gridlines and faint structural rims: its line is meant to be faint.
mod lines;

use lines::lines;

pub(crate) const GRIDLINES: &str = "panel";

/// The most W002 or W026 diagnostics of one theme.
const SHOWN: usize = 6;

/// Formats an APCA `|L^c|` value (in tenths) as a plain decimal: `600` -> `"60"`, `754` -> `"75.4"`.
pub(crate) fn format_lc(tenths: u32) -> String {
    let whole = tenths.saturating_div(10);
    let part = tenths.checked_rem(10).unwrap_or_default();
    if part == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{part}")
    }
}

/// Unsigned APCA perceptual contrast `|L^c|` in tenths.
pub(crate) fn lc(fg: Rgb8, bg: Rgb8) -> u32 {
    apca_lc(fg, bg).unsigned_abs()
}

pub(crate) fn hex(c: Rgb8) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The span of what declares an item's text or line.
fn declared(figure: &Figure, item: &ItemRef) -> Span {
    let span = match item {
        ItemRef::Box(name) | ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) => {
            figure.box_named(name).map(|b| b.label.span)
        }
        ItemRef::Row(name, row, part) => figure
            .box_named(name)
            .and_then(|b| b.inside.table.as_ref()?.word(row, *part))
            .map(|(_, at)| at.span),
        ItemRef::Edge(n)
        | ItemRef::EdgeLabel(n)
        | ItemRef::EdgeMark(n)
        | ItemRef::EndLabel(n, _) => figure
            .edges
            .get(*n)
            .map(|e| e.span)
            .or_else(|| figure.timeline().map(|t| t.name.span)),
        ItemRef::Step(n) => figure
            .sequence()
            .and_then(|s| s.steps.get(*n))
            .map(|step| step.span),
        ItemRef::Key(n, _) => figure.decor.key.get(*n).map(|k| k.label.span),
        ItemRef::Chart(name, part) => match part {
            ChartPart::Drawn(Drawn::Series(n)) => figure.charts().named(name).and_then(|c| {
                c.series
                    .get(*n)
                    .map(|s| s.column.span)
                    .or(Some(c.name.span))
            }),
            ChartPart::Drawn(Drawn::Line(n)) => figure
                .charts()
                .named(name)
                .and_then(|c| {
                    c.overlays
                        .lines
                        .get(*n)
                        .map(|l| l.y.span)
                        .or(Some(c.name.span))
                })
                .or_else(|| {
                    figure.timeline().and_then(|t| {
                        t.lines
                            .get(*n)
                            .map(|l| l.x.written.span)
                            .or(Some(t.name.span))
                    })
                }),
            ChartPart::Item(n) => figure
                .timeline()
                .and_then(|t| t.items.get(*n).map(|i| i.span).or(Some(t.name.span))),
            ChartPart::Subtitle
            | ChartPart::Source
            | ChartPart::YTitle
            | ChartPart::XTitle
            | ChartPart::XTick(_)
            | ChartPart::XPeriod(_)
            | ChartPart::YTick(_)
            | ChartPart::PanelXTick(_, _)
            | ChartPart::PanelXPeriod(_, _)
            | ChartPart::PanelYTick(_, _)
            | ChartPart::SeriesName(_)
            | ChartPart::SeriesValue(_)
            | ChartPart::Line(_)
            | ChartPart::Band(_)
            | ChartPart::Mark(_)
            | ChartPart::MarkNote(_)
            | ChartPart::Value(_, _)
            | ChartPart::Total(_)
            | ChartPart::ItemLabel(_)
            | ChartPart::Lane(_)
            | ChartPart::Cell(_)
            | ChartPart::CellValue(_)
            | ChartPart::KeySwatch(_)
            | ChartPart::KeyLabel(_)
            | ChartPart::Drawn(Drawn::Grid | Drawn::Mark(_) | Drawn::Band(_)) => figure
                .charts()
                .named(name)
                .map(|c| c.name.span)
                .or_else(|| figure.timeline().map(|t| t.name.span)),
        },
        ItemRef::Figure(_) | ItemRef::Sequence => None,
    };
    span.unwrap_or_else(|| Span::new(0, 0))
}

/// The APCA threshold for a shaped line: judged at its word em size (`line.em`, so math
/// subscripts and fractions read with their base) and the lightest weight among its base-size runs.
fn text_threshold(line: &Line) -> u32 {
    let size = if line.em > 0 {
        line.em
    } else {
        line.runs().map(|run| run.size).min().unwrap_or(0)
    };
    let weight = line
        .runs()
        .filter(|run| run.size >= size)
        .map(|run| run.instance.weight)
        .min()
        .or_else(|| line.runs().map(|run| run.instance.weight).min())
        .unwrap_or(400);
    apca_threshold(size, weight)
}

/// One text or line of a figure as it is judged.
struct Judged {
    /// The item it stands for.
    item: ItemRef,
    color: Rgb8,
    under: Rgb8,
    /// Measured APCA `|L^c|` in tenths.
    have: u32,
    /// Required APCA `|L^c|` in tenths.
    least: u32,
}

/// Every text of the figure as placed, against what is painted behind it: what W002 and the
/// report's `contrast` both go by.
fn texts<'a>(placed: &'a Placed) -> impl Iterator<Item = Judged> + 'a {
    let drawing = placed.drawing();
    drawing.ops.iter().enumerate().filter_map(|(at, op)| {
        if op.parts {
            return None;
        }
        let OpKind::Glyphs { line, color, .. } = &op.kind else {
            return None;
        };
        let item = placed.items().get(op.item)?.clone();
        let ink = placed.scene().items.get(op.item)?.rect;
        let centre = (i32::midpoint(ink.x0, ink.x1), i32::midpoint(ink.y0, ink.y1));
        let under = behind(&drawing.ops, at, centre, drawing.background);
        Some(Judged {
            item,
            color: *color,
            under,
            have: lc(*color, under),
            least: text_threshold(line),
        })
    })
}

/// Makes `entry` the nearest if it has less to spare than what is: its contrast is a smaller
/// part of what it needs, or the same part and a smaller contrast.
fn nearer(nearest: &mut Option<(u32, u32, ItemRef)>, entry: &Judged) {
    let closer = nearest.as_ref().is_none_or(|&(have, least, _)| {
        let this = u64::from(entry.have).saturating_mul(u64::from(least));
        let that = u64::from(have).saturating_mul(u64::from(entry.least));
        this < that || (this == that && entry.have < have)
    });
    if closer {
        *nearest = Some((entry.have, entry.least, entry.item.clone()));
    }
}

/// Whether `bg` is one of the kit's `solid` fills (used for dark-theme Variant B solids whose
/// label text is `kit.ink` rather than `kit.paper`).
fn is_solid_bg(kit: &Kit, bg: Rgb8) -> bool {
    kit.palette.neutral.solid == bg || kit.palette.colors.values().any(|role| role.solid == bg)
}

/// The text and line of each measure that is nearest to being too faint, in one theme.
pub(crate) fn measured(figure: &Figure, placed: &Placed, kit: &Kit, theme: &str) -> Contrast {
    let paper = placed.drawing().background;
    let (mut on_fill, mut on_paper, mut on_solid, mut on_lines) = (None, None, None, None);
    for text in texts(placed) {
        let nearest = if text.under == paper {
            &mut on_paper
        } else if text.color == paper
            || (text.color == kit.palette.ink && is_solid_bg(kit, text.under))
        {
            &mut on_solid
        } else {
            &mut on_fill
        };
        nearer(nearest, &text);
    }
    for line in lines(figure, placed, kit) {
        nearer(&mut on_lines, &line);
    }
    let said = |nearest: Option<(u32, u32, ItemRef)>| {
        let (have, least, item) = nearest?;
        Some(Nearest {
            ratio: Ratio(have),
            needs: Ratio(least),
            id: figure.report_id(&item),
        })
    };
    Contrast {
        theme: theme.to_owned(),
        text_on_fill: said(on_fill),
        text_on_paper: said(on_paper),
        paper_on_solid: said(on_solid),
        lines: said(on_lines),
    }
}

/// Collects W002 or W026 findings for one category of judged items: one for each distinct pair
/// of colours (up to `SHOWN`), plus every item whose finding is excused by an `[[allow]]`.
fn collect_findings(
    figure: &Figure,
    code: Code,
    items: impl IntoIterator<Item = Judged>,
    format_message: impl Fn(&str, &(String, String), u32, u32) -> String,
) -> Vec<Diagnostic> {
    let (mut said, mut excused) = (BTreeSet::new(), BTreeSet::new());
    let mut open = 0_usize;
    let mut found = Vec::new();
    for Judged {
        item,
        color,
        under,
        have,
        least,
    } in items
    {
        if have >= least {
            continue;
        }
        let pair = (hex(color), hex(under));
        let name = figure.report_id(&item);
        let message = format_message(&name, &pair, have, least);
        let mut diagnostic = Diagnostic::new(code, message);
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &name, declared(figure, &item)));
        // An excused item stands for itself: the next of the same colours is still said, since
        // its exception names one item and not the pair.
        if figure.accepting(&diagnostic).is_some() {
            if excused.insert(name) {
                found.push(diagnostic);
            }
        } else if open < SHOWN && said.insert(pair) {
            open = open.saturating_add(1);
            found.push(diagnostic);
        }
    }
    found
}

/// W002 and W026 for the figure as placed in one theme: one for each pair of colours, at the
/// first text or line set in them.
pub(crate) fn findings(
    figure: &Figure,
    placed: &Placed,
    kit: &Kit,
    theme: &str,
) -> Vec<Diagnostic> {
    let mut found = collect_findings(
        figure,
        Code::W002,
        texts(placed),
        |name, pair, have, least| {
            format!(
                "The text of '{name}' is {} on {}, a contrast of Lc {} in the {theme} theme; \
             text of its size and weight needs Lc {}. Choose another `color`, or change the kit's theme.",
                pair.0,
                pair.1,
                format_lc(have),
                format_lc(least),
            )
        },
    );
    found.extend(collect_findings(
        figure,
        Code::W026,
        lines(figure, placed, kit),
        |name, pair, have, least| {
            format!(
                "The line of '{name}' is {} on {}, a contrast of Lc {} in the {theme} theme; \
                 borders and routes need Lc {}. Choose another `color`, or change the kit's theme.",
                pair.0,
                pair.1,
                format_lc(have),
                format_lc(least),
            )
        },
    ));
    found
}

#[cfg(test)]
mod tests {
    use tympan_model::chart::NoData;
    use tympan_text::Fonts;

    use super::*;

    #[test]
    fn an_area_is_behind_what_is_in_it_and_not_beside_it() {
        let at = |x: i32, y: i32| Point { x, y };
        let shade = |r: u8| Rgb8 { r, g: 0, b: 0 };
        // Over zero, which is at 50, and then under it.
        let ops = [Op {
            item: 0,
            parts: false,
            kind: OpKind::Area {
                upper: vec![at(0, 10), at(40, 10), at(60, 90), at(100, 90)],
                lower: vec![at(0, 50), at(100, 50)],
                fill: shade(9),
                group: 1,
            },
        }];
        for (point, inside) in [
            ((20, 30), true),
            ((80, 70), true),
            ((80, 30), false),
            ((20, 70), false),
            ((20, 5), false),
            ((-5, 30), false),
            ((105, 70), false),
        ] {
            let paper = shade(1);
            let wanted = if inside { shade(9) } else { paper };
            assert_eq!(behind(&ops, 1, point, paper), wanted, "{point:?}");
        }
    }

    #[test]
    fn what_is_reported_is_the_least_over_the_texts_and_lines_of_every_gallery_figure() {
        let gallery = [
            include_str!("../../../gallery/tympan/01-bakery-bread.toml"),
            include_str!("../../../gallery/tympan/02-library-return.toml"),
            include_str!("../../../gallery/tympan/03-museum-ticket.toml"),
            include_str!("../../../gallery/tympan/04-parcel-lockers.toml"),
            include_str!("../../../gallery/tympan/05-school-timetable.toml"),
            include_str!("../../../gallery/tympan/06-greenhouse.toml"),
            include_str!("../../../gallery/tympan/07-book-loan-states.toml"),
            include_str!("../../../gallery/tympan/08-bike-hub.toml"),
            include_str!("../../../gallery/tympan/09-seed-library.toml"),
            include_str!("../../../gallery/tympan/10-ferry-terminal.toml"),
            include_str!("../../../gallery/tympan/11-kayak-out.toml"),
        ];
        for (source, theme) in gallery.iter().flat_map(|g| [(g, "light"), (g, "dark")]) {
            let figure = tympan_source::parse_with("f.toml", source.as_bytes(), &NoData).unwrap();
            let kit = tympan_kit::builtin(theme).unwrap();
            let fonts = Fonts::new(&kit.typography.fonts)
                .with_math(kit.typography.math.filter(|_| figure.settings.math));
            let placed = tympan_layout::layout(&figure, &kit, &fonts).unwrap();
            let said = measured(&figure, &placed, &kit, theme);
            // Text: the nearest reported in each bucket has the smallest ratio-to-threshold
            // (have / least) among all texts in that bucket.
            let paper = placed.drawing().background;
            let least_by_margin = |pred: &dyn Fn(&Judged) -> bool| -> Option<(u32, u32)> {
                let mut best: Option<(u32, u32)> = None;
                for t in texts(&placed).filter(|t| pred(t)) {
                    let closer = best.is_none_or(|(have, least)| {
                        let this = u64::from(t.have).saturating_mul(u64::from(least));
                        let that = u64::from(have).saturating_mul(u64::from(t.least));
                        this < that || (this == that && t.have < have)
                    });
                    if closer {
                        best = Some((t.have, t.least));
                    }
                }
                best
            };
            let pair = |n: Option<Nearest>| n.map(|n| (n.ratio.0, n.needs.0));
            assert_eq!(
                pair(said.text_on_paper),
                least_by_margin(&|t| t.under == paper),
                "{theme}: {source}"
            );
            let on_solid_text = |t: &Judged| {
                t.under != paper
                    && (t.color == paper
                        || (t.color == kit.palette.ink && is_solid_bg(&kit, t.under)))
            };
            assert_eq!(
                pair(said.paper_on_solid),
                least_by_margin(&on_solid_text),
                "{theme}: {source}"
            );
            assert_eq!(
                pair(said.text_on_fill),
                least_by_margin(&|t| t.under != paper && !on_solid_text(t)),
                "{theme}: {source}"
            );
            // Lines: all lines share APCA_NON_TEXT, so the reported measure is the minimum.
            let least_line = lines(&figure, &placed, &kit)
                .into_iter()
                .map(|l| l.have)
                .min();
            assert_eq!(
                said.lines.map(|n| n.ratio.0),
                least_line,
                "{theme}: {source}"
            );
        }
    }
}
