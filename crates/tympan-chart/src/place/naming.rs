//! Where the names inside a plot can stand: of a marked point, and of a line or band.

pub(super) mod spread;
pub(super) mod surroundings;

use tympan_kernel::Role;
use tympan_model::chart::{Chart, Mark, Number, Series};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::span::Located;
use tympan_model::text::{literal, outside_math};

use crate::leaders;
use crate::place::frame::too_wide;
use crate::place::geometry::{U, mark_air};
use crate::place::groups::mark_group;
use crate::place::naming::surroundings::{MOST_PLACES, Surroundings};
use crate::place::scatter;
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{At, Set, Sheet, Spot};
use crate::place::stack;
use crate::place::words::{along_x, places, worded};
use crate::stroke;
use crate::stroke::Stroke;

/// Whether the edge of a span's tint, at one of `edges`, runs through `block`.
pub(super) fn crossed(edges: &[i32], block: Rect) -> bool {
    edges.iter().any(|&x| block.x0 < x && x < block.x1)
}

/// The name of a line or a band.
pub(super) struct Level<'a> {
    pub(super) key: (bool, usize),
    pub(super) label: &'a Located<String>,
    pub(super) text: String,
    pub(super) part: ChartPart,
    pub(super) color: ColorRole,
}

/// One plot of a chart, as its names are placed in it.
pub(super) struct Plot<'a> {
    pub(super) x0: i32,
    pub(super) x1: i32,
    /// Where a mark's name may stand.
    pub(super) inner: Rect,
    pub(super) bands: &'a [(i32, i32, ColorRole)],
    /// Where a span's tint starts or ends inside the plot.
    pub(super) edges: &'a [i32],
    /// The upper edge of a stack, over which a level's name stands; empty without one.
    pub(super) stack: &'a [Point],
    /// The width of the canvas, and of the chart's box.
    pub(super) canvas: i32,
    pub(super) across: i32,
}

/// A marked point.
pub(super) struct Marked<'a> {
    pub(super) n: usize,
    pub(super) mark: &'a Mark,
    pub(super) series: &'a Series,
    pub(super) value: Number,
    pub(super) at: Point,
    pub(super) color: Rgb8,
}

/// A leader that crosses this many pieces of data lines runs through the chart, and the name
/// at its end is lost among them.
const BURIED: usize = 8;

/// How a marked point's name came to stand.
#[derive(Clone, Copy)]
pub(super) struct Standing {
    /// It found no place beside its point.
    pub(super) crowded: bool,
    /// Its leader runs through the data.
    pub(super) buried: bool,
}

/// Places the name of a marked point, and its note; how it came to stand.
pub(super) fn name_mark(
    sheet: &mut Sheet<'_>,
    chart: &Chart,
    kit: &Kit,
    plot: &Plot<'_>,
    point: &Marked<'_>,
) -> Result<Standing, Vec<Diagnostic>> {
    let &Marked {
        n,
        mark,
        series,
        value,
        at,
        color,
    } = point;
    let figure = sheet.figure;
    let one = |d: Diagnostic| vec![d];
    let note = kit.typography.text.note.clone();
    let mut strong = kit.typography.text.edge.clone();
    strong.weight = 700;
    let name = chart.name.value.clone();
    let clearance = kit.spacing.clearance;
    let group = mark_group(chart, n);
    let word = |text: &str| {
        let x = along_x(chart, mark.row);
        let y = worded(chart, value, places(series));
        let row = chart.names.as_ref().and_then(|n| n.get(mark.row));
        let called = row.and_then(Option::as_deref);
        let put = |words: &str, x: &str, called: Option<&str>| {
            // The name last: what it holds is data, and stands for nothing.
            let put = words.replace("{x}", x).replace("{y}", &y);
            called.map_or(put.clone(), |name| put.replace("{name}", name))
        };
        if figure.settings.math {
            // Between dollars a brace is math's, and a category's dollar sign is money.
            let (x, called) = (literal(&x), called.map(literal));
            outside_math(text, |words| put(words, &x, called.as_deref()))
        } else {
            put(text, &x, called)
        }
    };
    let text = word(&mark.label.value);
    let label = sheet
        .set(&text, &strong, &mark.label.path, mark.label.span)
        .map_err(one)?;
    let second = match &mark.note {
        Some(t) => {
            let set = sheet.set(&word(&t.value), &note, &t.path, t.span);
            Some(set.map_err(one)?)
        }
        None => None,
    };
    let wide = label.width().max(second.as_ref().map_or(0, Set::width));
    if wide > plot.inner.x1.saturating_sub(plot.inner.x0) {
        let at = &mark.label;
        return Err(vec![too_wide(
            figure,
            (&at.path, at.span),
            wide,
            plot.across,
            false,
        )]);
    }
    // A tall formula parts the two lines, and keeps them off the point.
    let tail = label.line.under;
    let (under, over) = if let Some(set) = &second {
        let mut apart = tail.saturating_add(set.line.over);
        // Two lines of one style's height leave a formula's ink no room to spare.
        if apart > 0 {
            apart = apart.saturating_add(U);
        }
        let below = apart.saturating_add(set.line.under);
        (
            (18 * U).saturating_add(apart),
            (34 * U).saturating_add(below),
        )
    } else {
        (0, (14 * U).saturating_add(tail))
    };
    let up_over = over.saturating_neg();
    let spots = |side: At, x: i32, y: i32| {
        let mut all = vec![Spot {
            set: &label,
            at: side,
            x,
            y,
        }];
        if let Some(set) = &second {
            let y = y.saturating_add(under);
            all.push(Spot {
                set,
                at: side,
                x,
                y,
            });
        }
        all
    };
    let block = |all: &[Spot<'_>]| {
        let inks = all.iter().map(Spot::ink);
        inks.reduce(|a, b| Rect {
            x0: a.x0.min(b.x0),
            y0: a.y0.min(b.y0),
            x1: a.x1.max(b.x1),
            y1: a.y1.max(b.y1),
        })
    };
    let lines = Obstacles::of(&sheet.ops, plot.canvas);
    // Beside the point first, on every side of it.
    let near = [
        (At::Left, 14 * U, up_over),
        (At::Right, -14 * U, up_over),
        (At::Left, 14 * U, -4 * U),
        (At::Right, -14 * U, -4 * U),
        (At::Left, 14 * U, 24 * U),
        (At::Right, -14 * U, 24 * U),
        (At::Centre, 0, up_over.saturating_add(2 * U)),
        (At::Centre, 0, 26 * U),
    ];
    let surroundings = Surroundings::of(&sheet.ops, plot.bands, at, scatter::is(chart));
    // The places beside the point, then anywhere in the plot, the nearest first. The first
    // with nothing against it is taken; else the one with least against it.
    let beside = near.iter().map(|&(side, dx, dy)| {
        let (x, y) = (at.x.saturating_add(dx), at.y.saturating_add(dy));
        (side, x, y, false)
    });
    let mut far = Vec::new();
    let step = usize::try_from(6 * U).unwrap_or(1);
    let lowest = plot.inner.y1.saturating_sub(under.saturating_add(4 * U));
    for left in (plot.inner.x0..=plot.inner.x1.saturating_sub(wide)).step_by(step) {
        for y in (plot.inner.y0.saturating_add(12 * U)..=lowest).step_by(step) {
            let right = left.saturating_add(wide);
            let dx = left.saturating_sub(at.x).max(at.x.saturating_sub(right));
            let top = y.saturating_sub(12 * U);
            let foot = y.saturating_add(under).saturating_add(4 * U);
            let dy = top.saturating_sub(at.y).max(at.y.saturating_sub(foot));
            let (dx, dy) = (i64::from(dx.max(0)), i64::from(dy.max(0)));
            let squared = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
            far.push((squared, left, y));
        }
    }
    far.sort_unstable();
    let far = far.into_iter().map(|(_, left, y)| {
        if left.saturating_add(wide >> 1) >= at.x {
            (At::Left, left, y, true)
        } else {
            (At::Right, left.saturating_add(wide), y, true)
        }
    });
    let mut chosen = None;
    let mut least = (u32::MAX, true, true);
    let mut tried = 0_usize;
    for (side, x, y, may_have_leader) in beside.chain(far) {
        let all = spots(side, x, y);
        if !sheet.free(&lines, &all, plot.inner, clearance) {
            continue;
        }
        let Some(block) = block(&all) else {
            continue;
        };
        // A moved name has its leader to where it goes.
        let by = mark.offset.as_ref().map(|o| o.value);
        let block = by.map_or(block, |by| Rect {
            x0: block.x0.saturating_add(by.x),
            y0: block.y0.saturating_add(by.y),
            x1: block.x1.saturating_add(by.x),
            y1: block.y1.saturating_add(by.y),
        });
        let lead = (may_have_leader || by.is_some())
            .then(|| leader(at, block, mark_air(plot.canvas)))
            .flatten();
        if lead.is_some_and(|(from, to)| !may_lead(sheet, chart, from, to, group)) {
            continue;
        }
        // Among places otherwise equal, beside the point or away from it, one that no
        // span's edge runs through.
        let against = surroundings.against(block, lead);
        let score = (against, may_have_leader, crossed(plot.edges, block));
        if score < least {
            least = score;
            chosen = Some((side, x, y, lead));
        }
        tried = tried.saturating_add(1);
        let settled = least.0 == 0 && (!least.2 || may_have_leader);
        if settled || tried >= MOST_PLACES {
            break;
        }
    }
    let crowded = chosen.as_ref().is_none_or(|c| c.3.is_some());
    let (side, x, mut y, mut lead) = chosen.unwrap_or((
        At::Left,
        at.x.saturating_add(14 * U),
        at.y.saturating_add(up_over),
        None,
    ));
    // A label nearer a line than an export can bear is eased up or down, the least that frees
    // it, where that puts nothing else against it. A name the author moved stays put.
    let wanted = (clearance, mark_air(plot.canvas));
    let clear = |y| sheet.free_by(&lines, &spots(side, x, y), plot.inner, wanted);
    if mark.offset.is_none() && least.0 < u32::MAX && !clear(y) {
        let eased = (1..=8_i32)
            .flat_map(|k| [k, k.saturating_neg()])
            .map(|k| y.saturating_add(k.saturating_mul(U)))
            .filter(|&y| clear(y))
            .find_map(|y| {
                let block = block(&spots(side, x, y))?;
                let gap = mark_air(plot.canvas);
                let moved = lead.and_then(|_| leader(at, block, gap));
                let may = moved.is_none_or(|(from, to)| may_lead(sheet, chart, from, to, group));
                (may && surroundings.against(block, moved) <= least.0).then_some((y, moved))
            });
        if let Some(eased) = eased {
            (y, lead) = eased;
        }
    }
    let buried = lead.is_some_and(|(from, to)| surroundings.crossings(from, to) >= BURIED);
    if let Some((from, to)) = lead {
        sheet.draw(OpKind::Line {
            points: vec![from, to],
            width: U,
            color,
            group,
        });
    }
    let what = ItemRef::Chart(name.clone(), ChartPart::Mark(n));
    sheet.label(label, side, x, y, kit.palette.ink, Some(0), what);
    if let Some(set) = second {
        let what = ItemRef::Chart(name.clone(), ChartPart::MarkNote(n));
        let y = y.saturating_add(under);
        sheet.label(set, side, x, y, kit.palette.muted, Some(0), what);
    }
    Ok(Standing { crowded, buried })
}

/// Where the name of a line or band can stand in a plot, at one of the heights `rows`: first at
/// the usual places, then anywhere along.
pub(super) fn level_place(
    sheet: &Sheet<'_>,
    lines: &Obstacles,
    set: &Set,
    rows: &[i32],
    plot: &Plot<'_>,
    (clearance, ease): (i32, i32),
) -> Option<(At, i32, i32)> {
    let (x0, x1) = (plot.x0, plot.x1);
    let wide = x1.saturating_sub(x0);
    let usual = [
        (At::Left, x0.saturating_add(8 * U)),
        (At::Right, x1.saturating_sub(8 * U)),
        (At::Centre, x0.saturating_add(wide >> 1)),
        (At::Centre, x0.saturating_add(wide >> 2)),
        (At::Centre, x1.saturating_sub(wide >> 2)),
    ];
    let along = (x0.saturating_add(8 * U)..x1.saturating_sub(set.width()))
        .step_by(usize::try_from(8 * U).unwrap_or(1))
        .map(|x| (At::Left, x));
    let places: Vec<(At, i32, i32)> = usual
        .iter()
        .copied()
        .chain(along)
        .flat_map(|(side, x)| rows.iter().map(move |&y| (side, x, y)))
        .collect();
    let spot = |&(at, x, y): &(At, i32, i32)| Spot { set, at, x, y };
    // A mark's area is inset from the plot's sides; a level's name may reach them.
    let area = Rect {
        x0,
        x1,
        ..plot.inner
    };
    let free = |place: &&(At, i32, i32)| {
        sheet.free_by(lines, &[spot(place)], area, (clearance, ease))
            && stack::above(plot.stack, spot(place).ink())
    };
    // Wholly on one side of every band's edge, and then of every span's, where some free
    // place is.
    let level_with =
        |place: &&(At, i32, i32)| !Surroundings::straddles(plot.bands, spot(place).ink());
    places
        .iter()
        .filter(free)
        .filter(level_with)
        .find(|place| !crossed(plot.edges, spot(place).ink()))
        .or_else(|| places.iter().filter(free).find(level_with))
        .or_else(|| places.iter().find(free))
        .copied()
}

/// The rows a name is tried at: over and under a line, or at the edges of a band.
pub(super) fn level_rows(band: Option<(i32, i32)>, line: i32) -> Vec<i32> {
    match band {
        Some((top, foot)) => vec![
            top.saturating_sub(9 * U),
            top.saturating_add(18 * U),
            foot.saturating_add(20 * U),
            foot.saturating_sub(9 * U),
        ],
        None => vec![line.saturating_sub(9 * U), line.saturating_add(20 * U)],
    }
}

/// The leader from `point` to a name whose ink is `block`, if the name is far enough off
/// to need one: from beside the point to `gap` short of the nearest side of the block.
fn leader(point: Point, block: Rect, gap: i32) -> Option<(Point, Point)> {
    let to = Point {
        x: point
            .x
            .max(block.x0.saturating_sub(gap))
            .min(block.x1.saturating_add(gap)),
        y: point
            .y
            .max(block.y0.saturating_sub(gap))
            .min(block.y1.saturating_add(gap)),
    };
    let (dx, dy) = (to.x.saturating_sub(point.x), to.y.saturating_sub(point.y));
    if dx.saturating_abs().max(dy.saturating_abs()) <= 16 * U {
        return None;
    }
    let from = Point {
        x: point.x.saturating_add(dx.clamp(-5 * U, 5 * U)),
        y: point.y.saturating_add(dy.clamp(-5 * U, 5 * U)),
    };
    Some((from, to))
}

/// Whether a leader covers no label and runs over no point and no other leader.
fn may_lead(sheet: &Sheet<'_>, chart: &Chart, from: Point, to: Point, group: usize) -> bool {
    let stroke = Stroke {
        a: from,
        b: to,
        half: U >> 1,
        parent: None,
        group,
    };
    let crossed = scatter::crossed(chart);
    let mut labels = sheet.items.iter().filter(|i| i.role == Role::Label);
    !labels.any(|i| stroke::meets(stroke, i.rect))
        && !leaders::hits(&sheet.ops, (from, to), group, crossed)
}
