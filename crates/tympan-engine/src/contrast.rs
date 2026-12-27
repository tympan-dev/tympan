//! W002: text with too little contrast against what is painted behind it, by the WCAG 2
//! ratio in exact integers ([diagnostics RFC, "Diagnostic codes"]). The built-in kit's pairs
//! are tested to pass; this is for a kit that does not, and for a pairing no test lists.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use std::collections::BTreeSet;
pub(crate) use tympan_model::contrast::ratio;

use tympan_model::diag::{Code, Contrast, Diagnostic, Nearest, Ratio};
use tympan_model::drawing::{Op, OpKind, area_outline};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::kit::Rgb8;
use tympan_model::placed::Placed;
use tympan_model::span::Span;

/// Text this high, in sub-units, is large: it needs 3 to 1 and smaller text 4.5 to 1.
pub(crate) const LARGE: i32 = 24 * 1024;

/// The most W002 diagnostics of one theme.
const SHOWN: usize = 6;

/// Whether a point is inside a closed outline: a level ray from it crosses the outline an odd
/// number of times.
fn inside(outline: &[Point], (x, y): (i32, i32)) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    let next = outline.iter().cycle().skip(1);
    let crossings = outline.iter().zip(next).filter(|(a, b)| {
        let (ax, ay) = (i64::from(a.x), i64::from(a.y));
        let (bx, by) = (i64::from(b.x), i64::from(b.y));
        if (ay > y) == (by > y) {
            return false;
        }
        // Which side of the segment the point is on, the segment taken upwards.
        let along = (bx.saturating_sub(ax)).saturating_mul(y.saturating_sub(ay));
        let across = (x.saturating_sub(ax)).saturating_mul(by.saturating_sub(ay));
        (across < along) == (by > ay)
    });
    crossings.count() & 1 == 1
}

/// What is painted behind a point before the op at `at`.
fn behind(ops: &[Op], at: usize, (x, y): (i32, i32), paper: Rgb8) -> Rgb8 {
    let holds = |r: &tympan_kernel::Rect| r.x0 <= x && x <= r.x1 && r.y0 <= y && y <= r.y1;
    let painted = ops.iter().take(at).rev().find_map(|op| {
        // A chart's bars and bands are four corners of a rectangle.
        if let OpKind::Polygon { points, fill } = &op.kind
            && let [a, _, c, _] = points.as_slice()
        {
            let rect = tympan_kernel::Rect {
                x0: a.x.min(c.x),
                y0: a.y.min(c.y),
                x1: a.x.max(c.x),
                y1: a.y.max(c.y),
            };
            return holds(&rect).then_some(*fill);
        }
        if let OpKind::Area {
            upper, lower, fill, ..
        } = &op.kind
        {
            return inside(&area_outline(upper, lower), (x, y)).then_some(*fill);
        }
        let (rect, fill) = match &op.kind {
            OpKind::Rect { rect, fill, .. } => (rect, *fill),
            OpKind::Outline { rect, fill, .. } => (rect, Some(*fill)),
            OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => return None,
        };
        fill.filter(|_| holds(rect))
    });
    painted.unwrap_or(paper)
}

pub(crate) fn hex(c: Rgb8) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The span of what declares an item's text.
fn declared(figure: &Figure, item: &ItemRef) -> Span {
    let span = match item {
        ItemRef::Box(name) | ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) => {
            figure.box_named(name).map(|b| b.label.span)
        }
        ItemRef::Row(name, row, part) => figure
            .box_named(name)
            .and_then(|b| b.table.as_ref()?.word(row, *part))
            .map(|(_, at)| at.span),
        ItemRef::Edge(n)
        | ItemRef::EdgeLabel(n)
        | ItemRef::EdgeMark(n)
        | ItemRef::EndLabel(n, _) => figure.edges.get(*n).map(|e| e.span),
        ItemRef::Step(n) => figure
            .sequence()
            .and_then(|s| s.steps.get(*n))
            .map(|step| step.span),
        ItemRef::Key(n, _) => figure.key.get(*n).map(|k| k.label.span),
        ItemRef::Chart(name, _) => figure.chart_named(name).map(|c| c.name.span),
        ItemRef::Figure | ItemRef::Sequence => None,
    };
    span.unwrap_or_else(|| Span::new(0, 0))
}

/// One text of a figure as it is judged.
struct Judged {
    /// The item it is, by its place among those placed.
    item: usize,
    color: Rgb8,
    under: Rgb8,
    have: u64,
    /// What text of its size needs.
    least: u64,
}

/// Every text of the figure as placed, against what is painted behind it: what W002 and the
/// report's `contrast` both go by.
fn texts(placed: &Placed) -> impl Iterator<Item = Judged> + '_ {
    let drawing = placed.drawing();
    drawing.ops.iter().enumerate().filter_map(|(at, op)| {
        let OpKind::Glyphs { line, color, .. } = &op.kind else {
            return None;
        };
        let ink = placed.scene().items.get(op.item)?.rect;
        let centre = (i32::midpoint(ink.x0, ink.x1), i32::midpoint(ink.y0, ink.y1));
        let under = behind(&drawing.ops, at, centre, drawing.background);
        // The smallest glyphs decide: a script is small print.
        let size = line.runs().map(|run| run.size).min().unwrap_or(0);
        Some(Judged {
            item: op.item,
            color: *color,
            under,
            have: ratio(*color, under),
            least: if size >= LARGE { 300 } else { 450 },
        })
    })
}

/// Makes `text` the nearest if it has less to spare than what is: its ratio is a smaller part of
/// what it needs, or the same part and a smaller ratio.
fn nearer(nearest: &mut Option<(u64, u64, usize)>, text: &Judged) {
    let closer = nearest.is_none_or(|(have, least, _)| {
        let this = text.have.saturating_mul(least);
        let that = have.saturating_mul(text.least);
        this < that || (this == that && text.have < have)
    });
    if closer {
        *nearest = Some((text.have, text.least, text.item));
    }
}

/// The text of each measure that is nearest to being too faint, in one theme.
pub(crate) fn measured(figure: &Figure, placed: &Placed, theme: &str) -> Contrast {
    let paper = placed.drawing().background;
    let (mut on_fill, mut on_paper, mut on_solid) = (None, None, None);
    for text in texts(placed) {
        let nearest = if text.under == paper {
            &mut on_paper
        } else if text.color == paper {
            &mut on_solid
        } else {
            &mut on_fill
        };
        nearer(nearest, &text);
    }
    let said = |nearest: Option<(u64, u64, usize)>| {
        let (have, least, item) = nearest?;
        let ratio = |v: u64| Ratio(u32::try_from(v).unwrap_or(u32::MAX));
        Some(Nearest {
            ratio: ratio(have),
            needs: ratio(least),
            id: figure.report_id(placed.items().get(item)?),
        })
    };
    Contrast {
        theme: theme.to_owned(),
        text_on_fill: said(on_fill),
        text_on_paper: said(on_paper),
        paper_on_solid: said(on_solid),
    }
}

/// W002 for the figure as placed in one theme: one for each pair of colours, at the first
/// text set in them.
pub(crate) fn findings(figure: &Figure, placed: &Placed, theme: &str) -> Vec<Diagnostic> {
    // The pairs of colours said, the texts an exception excuses, and how many are not excused.
    let (mut said, mut excused) = (BTreeSet::new(), BTreeSet::new());
    let mut open = 0_usize;
    let mut found = Vec::new();
    for Judged {
        item,
        color,
        under,
        have,
        least,
    } in texts(placed)
    {
        if have >= least {
            continue;
        }
        let pair = (hex(color), hex(under));
        let Some(item) = placed.items().get(item) else {
            continue;
        };
        let name = figure.report_id(item);
        let message = format!(
            "The text of '{name}' is {} on {}, a contrast of {}.{:02} to 1 in the {theme} theme; \
             text of its size needs {}. Choose another `color`, or change the kit's theme.",
            pair.0,
            pair.1,
            have.saturating_div(100),
            have.checked_rem(100).unwrap_or_default(),
            if least == 300 { "3" } else { "4.5" },
        );
        let mut diagnostic = Diagnostic::new(Code::W002, message);
        diagnostic
            .subjects
            .push(figure.subject(Some(item), &name, declared(figure, item)));
        // An excused text stands for itself: the next of the same colours is still said, since
        // its exception names one text and not the pair.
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
    fn what_is_reported_is_the_least_over_the_texts_of_every_gallery_figure() {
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
            let fonts = Fonts::new(&kit.fonts).with_math(kit.math.filter(|_| figure.math));
            let placed = tympan_layout::layout(&figure, &kit, &fonts).unwrap();
            let drawing = placed.drawing();
            let least = drawing.ops.iter().enumerate().filter_map(|(at, op)| {
                let OpKind::Glyphs { color, .. } = &op.kind else {
                    return None;
                };
                let ink = placed.scene().items[op.item].rect;
                let centre = (i32::midpoint(ink.x0, ink.x1), i32::midpoint(ink.y0, ink.y1));
                let under = behind(&drawing.ops, at, centre, drawing.background);
                Some(ratio(*color, under))
            });
            let said = measured(&figure, &placed, theme);
            let reported = [said.text_on_fill, said.text_on_paper, said.paper_on_solid];
            let reported = reported.into_iter().flatten().map(|n| u64::from(n.ratio.0));
            assert_eq!(reported.min(), least.min(), "{theme}: {source}");
        }
    }
}
