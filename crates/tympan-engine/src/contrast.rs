//! W002: text with too little contrast against what is painted behind it, by the WCAG 2
//! ratio in exact integers ([diagnostics RFC, "Diagnostic codes"]). The built-in kit's pairs
//! are tested to pass; this is for a kit that does not, and for a pairing no test lists.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use std::collections::BTreeSet;

use tympan_model::diag::{Code, Contrast, Diagnostic, Nearest, Ratio};
use tympan_model::drawing::{Op, OpKind, area_outline};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::kit::Rgb8;
use tympan_model::placed::Placed;
use tympan_model::span::Span;

/// Each value of an sRGB channel made linear, in hundred thousandths.
const LINEAR: [u32; 256] = [
    0, 30, 61, 91, 121, 152, 182, 212, 243, 273, 304, 335, 368, 402, 439, 478, 518, 561, 605, 651,
    700, 750, 802, 857, 913, 972, 1033, 1096, 1161, 1229, 1298, 1370, 1444, 1521, 1600, 1681, 1764,
    1850, 1938, 2029, 2122, 2217, 2315, 2416, 2519, 2624, 2732, 2843, 2956, 3071, 3190, 3310, 3434,
    3560, 3689, 3820, 3955, 4092, 4231, 4374, 4519, 4667, 4817, 4971, 5127, 5286, 5448, 5613, 5781,
    5951, 6125, 6301, 6480, 6663, 6848, 7036, 7227, 7421, 7619, 7819, 8022, 8228, 8438, 8650, 8866,
    9084, 9306, 9531, 9759, 9990, 10224, 10462, 10702, 10946, 11193, 11444, 11697, 11954, 12214,
    12477, 12744, 13014, 13287, 13563, 13843, 14126, 14413, 14703, 14996, 15293, 15593, 15896,
    16203, 16513, 16827, 17144, 17465, 17789, 18116, 18447, 18782, 19120, 19462, 19807, 20156,
    20508, 20864, 21223, 21586, 21953, 22323, 22697, 23074, 23455, 23840, 24228, 24620, 25016,
    25415, 25818, 26225, 26636, 27050, 27468, 27889, 28315, 28744, 29177, 29614, 30054, 30499,
    30947, 31399, 31855, 32314, 32778, 33245, 33716, 34191, 34670, 35153, 35640, 36131, 36625,
    37124, 37626, 38133, 38643, 39157, 39676, 40198, 40724, 41254, 41789, 42327, 42869, 43415,
    43966, 44520, 45079, 45641, 46208, 46778, 47353, 47932, 48515, 49102, 49693, 50289, 50888,
    51492, 52100, 52712, 53328, 53948, 54572, 55201, 55834, 56471, 57112, 57758, 58408, 59062,
    59720, 60383, 61050, 61721, 62396, 63076, 63760, 64448, 65141, 65837, 66539, 67244, 67954,
    68669, 69387, 70110, 70838, 71569, 72306, 73046, 73791, 74540, 75294, 76052, 76815, 77582,
    78354, 79130, 79910, 80695, 81485, 82279, 83077, 83880, 84687, 85499, 86316, 87137, 87962,
    88792, 89627, 90466, 91310, 92158, 93011, 93869, 94731, 95597, 96469, 97345, 98225, 99110,
    100000,
];

/// Text this high, in sub-units, is large: it needs 3 to 1 and smaller text 4.5 to 1.
pub(crate) const LARGE: i32 = 24 * 1024;

/// The most W002 diagnostics of one theme.
const SHOWN: usize = 6;

/// 0.05 in the units of [`luminance`].
const FLARE: u64 = 50_000_000;

/// The relative luminance in thousand millionths.
fn luminance(c: Rgb8) -> u64 {
    let part = |v: u8, weight: u64| {
        let linear = LINEAR.get(usize::from(v)).copied().unwrap_or_default();
        u64::from(linear).saturating_mul(weight)
    };
    part(c.r, 2126)
        .saturating_add(part(c.g, 7152))
        .saturating_add(part(c.b, 722))
}

/// The contrast ratio of two colours in hundredths, rounded down.
pub(crate) fn ratio(a: Rgb8, b: Rgb8) -> u64 {
    let (a, b) = (luminance(a), luminance(b));
    let (light, dark) = (a.max(b), a.min(b));
    let light = light.saturating_add(FLARE).saturating_mul(100);
    light
        .checked_div(dark.saturating_add(FLARE))
        .unwrap_or_default()
}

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
        ItemRef::Figure | ItemRef::Chart(..) | ItemRef::Sequence => None,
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
