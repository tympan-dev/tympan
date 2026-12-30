//! Bars: one for each value, from zero, side by side or piled, standing or lying.
//!
//! Everything here is in terms of a category axis and a value axis; [`Turn`] says which way
//! each runs on the page. A bar's ends are places on whole units rounded from exact sums, so
//! the parts of a stack meet and add up to its total.

use std::borrow::Cow;
use std::collections::BTreeSet;

use tympan_kernel::{Item, Role, Scene};
use tympan_model::chart::{Chart, Number, XColumn};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::kit::{Kit, Rgb8, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::text::{Measure, literal, outside_math};

use super::{
    At, LEVEL, LEVEL_DASH, NOWHERE, Obstacles, SIZE, Set, Sheet, Spot, U, baseline, box_rect,
    colors, down, grown, level_group, line_box, mix, not_zero, outside, overlap, places, role,
    series_group, series_name, span, spread, styled, tabular, titles, too_wide, up, with_level,
    with_unit, worded,
};
use crate::scale;
use crate::stroke;

/// The most one bar is thick, alone and beside others of its group.
const WIDEST: i32 = 72 * U;
const WIDEST_GROUPED: i32 = 48 * U;
/// Between the bars of one group.
const INNER: i32 = 2 * U;
/// A lying bar, alone and beside others.
const THICK: i32 = 24 * U;
const THICK_GROUPED: i32 = 17 * U;
/// From a bar's end to its value.
const GAP: i32 = 6 * U;
/// The side of a key's square.
const KEY: i32 = 9 * U;

/// The values drawn, in drawing order, as `(series, row)`: the fills after those of the bands.
pub(crate) fn fills(chart: &Chart) -> Vec<(usize, usize)> {
    let mut all = Vec::new();
    for row in 0..chart.x.len() {
        for (n, series) in chart.series.iter().enumerate() {
            if series.values.get(row).copied().flatten().is_some() {
                all.push((n, row));
            }
        }
    }
    all
}

/// Which way the axes run.
#[derive(Clone, Copy)]
struct Turn {
    /// Categories down the left, values across.
    across: bool,
}

impl Turn {
    /// The rectangle from `(c0, v0)` to `(c1, v1)`, where `c` runs along the categories and `v`
    /// is a coordinate along the values.
    fn rect(self, c0: i32, c1: i32, v0: i32, v1: i32) -> Rect {
        let (v0, v1) = (v0.min(v1), v0.max(v1));
        if self.across {
            Rect {
                x0: v0,
                y0: c0,
                x1: v1,
                y1: c1,
            }
        } else {
            Rect {
                x0: c0,
                y0: v0,
                x1: c1,
                y1: v1,
            }
        }
    }
}

fn corners(r: Rect) -> Vec<Point> {
    [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)]
        .into_iter()
        .map(|(x, y)| Point { x, y })
        .collect()
}

/// The exact sums of a category's parts: those above zero and those below.
fn sums(chart: &Chart, row: usize) -> (i128, i128) {
    let parts = chart.series.iter().filter_map(|s| {
        let v = s.values.get(row).copied().flatten()?;
        Some(v.parts())
    });
    parts.fold((0, 0), |(up, under), v| {
        if v < 0 {
            (up, under.saturating_add(v))
        } else {
            (up.saturating_add(v), under)
        }
    })
}

/// What the values span, zero included.
fn span(chart: &Chart) -> (i128, i128) {
    let (mut low, mut high) = (0_i128, 0_i128);
    for row in 0..chart.x.len() {
        if chart.bars.stack {
            let (above, under) = sums(chart, row);
            (low, high) = (low.min(under), high.max(above));
        } else {
            for v in chart
                .series
                .iter()
                .filter_map(|s| s.values.get(row).copied().flatten())
            {
                (low, high) = (low.min(v.parts()), high.max(v.parts()));
            }
        }
    }
    for level in &chart.lines {
        let v = level.y.value.parts();
        (low, high) = (low.min(v), high.max(v));
    }
    for band in &chart.bands {
        let (a, b) = band.y.value;
        (low, high) = (low.min(a.parts()), high.max(b.parts()));
    }
    (low, high)
}

/// How the series are named.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Naming {
    /// On their bars, each name on one line.
    Direct,
    /// Over standing bars, each name on two lines.
    Wrapped,
    /// In a line of keys.
    Key,
}

/// What one try is made with.
#[derive(Clone, Copy)]
struct Plan {
    /// The value axis and its gridlines are drawn.
    axis: bool,
    naming: Naming,
}

/// What one try could not do.
#[derive(Default)]
struct Missed {
    /// A value was left out.
    value: bool,
    /// A series could not be named on its bars.
    name: bool,
}

/// The total written for a row: of a stack of several series, where it is one end of one pile.
fn total_of(chart: &Chart, row: usize) -> Option<Number> {
    let whole = chart
        .series
        .iter()
        .all(|s| s.values.get(row).copied().flatten().is_some());
    let (above, under) = sums(chart, row);
    (chart.bars.stack && chart.series.len() > 1 && whole && (above == 0 || under == 0))
        .then(|| Number::from_parts(above.saturating_add(under)))
        .flatten()
}

/// The rows that have a total to write.
pub(crate) fn totalled(chart: &Chart) -> Vec<usize> {
    (0..chart.x.len())
        .filter(|&row| total_of(chart, row).is_some())
        .collect()
}

pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    check(figure, chart)?;
    let mut plan = Plan {
        axis: !chart.bars.values,
        naming: Naming::Direct,
    };
    loop {
        let (placed, missed) = drawn(figure, chart, kit, measure, plan)?;
        let standing = !chart.bars.horizontal && !chart.bars.stack;
        let naming = match plan.naming {
            Naming::Direct if missed.name && standing => Naming::Wrapped,
            Naming::Direct | Naming::Wrapped if missed.name => Naming::Key,
            same @ (Naming::Direct | Naming::Wrapped | Naming::Key) => same,
        };
        let next = Plan {
            axis: plan.axis || missed.value,
            naming,
        };
        if next.axis == plan.axis && next.naming == plan.naming {
            return Ok(placed);
        }
        plan = next;
    }
}

/// Where the names over the first group of standing bars go.
struct Over {
    line: i32,
    /// The least clear way between neighbouring names that stand on one level.
    gap: i32,
    zero: i32,
}

/// One name's places, a line each.
type Lines = Vec<(At, i32, i32)>;
/// Whether a name may stand at a place.
type Free<'a> = dyn Fn(&Set, (At, i32, i32)) -> bool + 'a;

impl Over {
    /// Side by side on one level, each over the middle of its bar, where that leaves `gap`
    /// between neighbours; else each at the height of its own bar, where that parts them. No
    /// places at all where neither does, so that the names go to a line of keys.
    fn names(
        &self,
        names: &[Vec<Set>],
        firsts: &[Option<(Bar, i32)>],
        free: &Free<'_>,
    ) -> Vec<Option<Lines>> {
        let none = || names.iter().map(|_| None).collect();
        let Some(bars) = firsts.iter().copied().collect::<Option<Vec<_>>>() else {
            return none();
        };
        let tops: Vec<i32> = bars.iter().map(|(b, end)| (*end).min(b.near)).collect();
        let level = tops.iter().copied().min().unwrap_or(self.zero);
        let wide: Vec<i32> = names
            .iter()
            .map(|rows| rows.iter().map(Set::width).max().unwrap_or(0))
            .collect();
        let tall = names.iter().map(Vec::len).max().unwrap_or(1);
        let apart = self.line.saturating_mul(i32::try_from(tall).unwrap_or(1));
        for own in [false, true] {
            let places: Vec<Lines> = names
                .iter()
                .zip(&bars)
                .zip(&tops)
                .enumerate()
                .map(|(n, ((rows, (bar, _)), &top))| {
                    let top = if own { top } else { level };
                    let at = |side: At, x: i32| -> Lines {
                        (0..rows.len())
                            .rev()
                            .map(|above| {
                                let above = i32::try_from(above).unwrap_or(0);
                                let y = top
                                    .saturating_sub(GAP.saturating_add(8 * U))
                                    .saturating_sub(above.saturating_mul(self.line));
                                (side, x, y)
                            })
                            .collect()
                    };
                    let centred = at(At::Centre, bar.middle());
                    if !own || rows.iter().zip(&centred).all(|(set, &to)| free(set, to)) {
                        return centred;
                    }
                    // At their own heights a pair of names may reach outwards, over the room
                    // between the groups.
                    match (names.len(), n) {
                        (2, 0) => at(At::Right, bar.c1.saturating_sub(3 * U)),
                        (2, _) => at(At::Left, bar.c0.saturating_add(3 * U)),
                        _ => centred,
                    }
                })
                .collect();
            let parted = if own {
                tops.windows(2)
                    .all(|w| matches!(w, [a, b] if a.abs_diff(*b) >= apart.unsigned_abs()))
            } else {
                bars.windows(2).zip(wide.windows(2)).all(|(b, w)| {
                    matches!((b, w), ([(a, _), (b, _)], [wa, wb])
                        if b.middle().saturating_sub(a.middle())
                            >= (wa.saturating_add(*wb) >> 1).saturating_add(self.gap))
                })
            };
            let clear = names
                .iter()
                .zip(&places)
                .all(|(rows, places)| rows.iter().zip(places).all(|(set, &at)| free(set, at)));
            if parted && clear {
                return places.into_iter().map(Some).collect();
            }
        }
        none()
    }
}

/// G015 for bars that would not start at zero; G014 for a stated end that leaves a value out.
fn check(figure: &Figure, chart: &Chart) -> Result<(), Vec<Diagnostic>> {
    if let Some(found) = not_zero(figure, chart) {
        return Err(vec![found]);
    }
    let found: Vec<Diagnostic> = [super::Side::From, super::Side::To]
        .into_iter()
        .filter_map(|side| outside(figure, chart, side))
        .collect();
    if !found.is_empty() {
        return Err(found);
    }
    if !chart.bars.stack {
        return Ok(());
    }
    // A pile past a stated end would be cut.
    let (mut low, mut high) = (0_i128, 0_i128);
    for row in 0..chart.x.len() {
        let (above, under) = sums(chart, row);
        (low, high) = (low.min(under), high.max(above));
    }
    for (end, sum, past) in [
        (
            &chart.y.from,
            low,
            chart.y.from.as_ref().is_some_and(|f| low < f.value.parts()),
        ),
        (
            &chart.y.to,
            high,
            chart.y.to.as_ref().is_some_and(|t| high > t.value.parts()),
        ),
    ] {
        if past
            && let Some(end) = end
            && let Some(sum) = Number::from_parts(sum)
        {
            let mut diagnostic = Diagnostic::new(
                Code::G014,
                format!(
                    "A stack of the chart reaches {}, past {} = {}. Widen it or remove it.",
                    sum.written(sum.places()),
                    end.path,
                    end.value.written(end.value.places())
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &end.path, end.span));
            return Err(vec![diagnostic]);
        }
    }
    Ok(())
}

/// The category names, shaped.
struct Texts {
    /// Each category's name, on one line or two.
    categories: Vec<Vec<Set>>,
    /// The widest of their lines.
    widest: i32,
}

/// `text` on one line when it fits `room`, else on the two that are narrowest at their widest.
fn wrapped(
    sheet: &Sheet<'_>,
    text: &str,
    style: &TextStyle,
    room: i32,
    chart: &Chart,
) -> Result<Vec<Set>, Vec<Diagnostic>> {
    let set = |t: &str| {
        sheet
            .set(t, style, &chart.name.path, chart.span)
            .map_err(|d| vec![d])
    };
    let one = set(text)?;
    if one.width() <= room {
        return Ok(vec![one]);
    }
    let mut best: Option<(i32, Set, Set)> = None;
    for (at, _) in text.match_indices(' ') {
        let (first, second) = text.split_at(at);
        let (first, second) = (set(first.trim())?, set(second.trim())?);
        let wide = first.width().max(second.width());
        if best.as_ref().is_none_or(|b| wide < b.0) {
            best = Some((wide, first, second));
        }
    }
    Ok(match best {
        Some((wide, first, second)) if wide < one.width() => vec![first, second],
        Some(_) | None => vec![one],
    })
}

/// A name in the column at the right: the height it is wanted at, what it says in which colour,
/// what it names, and for a series the end of its part and its number, for a leader.
type Beside = (i32, Set, Rgb8, ChartPart, Option<(Point, usize)>);

/// How far a value reaches from zero along `length`, on whole units.
struct Scale {
    low: i128,
    high: i128,
    /// The coordinate of zero.
    zero: i32,
    length: i32,
    /// Values grow towards smaller coordinates, as they do upwards.
    upward: bool,
}

impl Scale {
    fn at(&self, value: i128) -> i32 {
        let from_low = scale::along(value, self.low, self.high, self.length).unwrap_or(0);
        let of_zero = scale::along(0, self.low, self.high, self.length).unwrap_or(0);
        let from_zero = from_low.saturating_sub(of_zero);
        let place = if self.upward {
            self.zero.saturating_sub(from_zero)
        } else {
            self.zero.saturating_add(from_zero)
        };
        down(place.saturating_add(U >> 1))
    }
}

/// One bar, or one part of a pile.
#[derive(Clone, Copy)]
struct Bar {
    series: usize,
    row: usize,
    value: Number,
    /// Its place along the categories.
    c0: i32,
    c1: i32,
    /// Its ends along the values: the one towards zero first.
    near: i32,
    far: i32,
}

impl Bar {
    fn middle(&self) -> i32 {
        self.c0.saturating_add(self.c1) >> 1
    }
}

/// Whether `block` stands wholly outside every fill.
fn clear_of(fills: &[Rect], block: Rect) -> bool {
    let room = grown(block, stroke::INK_GAP);
    fills.iter().all(|&f| !overlap(room, f))
}

/// Whether `block` stands wholly inside `fill`: with half its height clear on either side of
/// it, and a little above and below.
fn within(fill: Rect, block: Rect) -> bool {
    let side = (block.y1.saturating_sub(block.y0) >> 1).max(2 * U);
    let mut room = grown(block, 2 * U);
    room.x0 = block.x0.saturating_sub(side);
    room.x1 = block.x1.saturating_add(side);
    room.x0 >= fill.x0 && room.x1 <= fill.x1 && room.y0 >= fill.y0 && room.y1 <= fill.y1
}

/// `set` with its left end at `x` and its capitals centred on `y`: the same baseline for every
/// text of one style, whatever its letters.
fn centred<'a>(set: &'a Set, at: At, x: i32, y: i32) -> Spot<'a> {
    Spot {
        set,
        at,
        x,
        y: y.saturating_add(set.cap >> 1),
    }
}

/// One drawing with `plan`.
fn drawn(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
    plan: Plan,
) -> Result<(Placed, Missed), Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let mut missed = Missed::default();
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let margin = kit.spacing.margin;
    let note = tabular(&kit.typography.text.note);
    let edge = kit.typography.text.edge.clone();
    let mut strong = edge.clone();
    strong.weight = 700;
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
    let grid = mix(kit.palette.paper, panel, 55);
    let base = mix(kit.palette.paper, kit.palette.muted, 60);
    let turn = Turn {
        across: chart.bars.horizontal,
    };
    let stack = chart.bars.stack;
    let hues = colors(figure, chart, kit).map_err(one)?;
    let count = i32::try_from(chart.x.len()).unwrap_or(i32::MAX).max(1);
    let series = i32::try_from(chart.series.len()).unwrap_or(1).max(1);
    let beside = if stack { 1 } else { series };
    let inner = if beside > 1 { INNER } else { 0 };
    let inners = beside.saturating_sub(1).saturating_mul(inner);

    let name = chart.name.value.clone();
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
    )?;
    let left = margin.left;
    let width = up(chart.size.as_ref().map_or(SIZE.0, |s| s.value.0));
    let right = left.saturating_add(width);
    let (low, high) = span(chart);
    let negative = low < 0;
    let positive = high > 0 || !negative;
    // A value or total hangs under the lowest bar, except inside a stack that also rises.
    let hangs = chart.bars.values
        && negative
        && (!chart.bars.stack
            || (0..chart.x.len()).any(|row| {
                let mut pile = chart
                    .series
                    .iter()
                    .filter_map(|s| s.values.get(row).copied().flatten());
                pile.clone().all(|v| v.parts() <= 0) && pile.any(|v| v.parts() < 0)
            }));

    // Every text, before any place is chosen.
    let places_of = chart.series.iter().map(places).max().unwrap_or(0);
    // Zero is written `0`, however many decimals the others take.
    let word = |v: Number| {
        if v.parts() == 0 {
            worded(chart, Number::whole(0), 0)
        } else {
            worded(chart, v, places_of)
        }
    };
    let set = |sheet: &Sheet<'_>, text: &str, style: &TextStyle| {
        sheet
            .set(text, style, &chart.name.path, chart.span)
            .map_err(one)
    };
    let mut values: Vec<Set> = Vec::new();
    let mut value_width = 0;
    let bars = fills(chart);
    for &(n, row) in &bars {
        let v = chart
            .series
            .get(n)
            .and_then(|s| s.values.get(row).copied().flatten())
            .unwrap_or_default();
        let written = set(&sheet, &word(v), &edge)?;
        value_width = value_width.max(written.width());
        values.push(written);
    }
    let mut totals: Vec<Option<(Set, bool)>> = Vec::new();
    for row in 0..chart.x.len() {
        let (_, under) = sums(chart, row);
        let total = total_of(chart, row);
        totals.push(match total {
            Some(t) => {
                let written = set(&sheet, &word(t), &strong)?;
                value_width = value_width.max(written.width());
                Some((written, under < 0))
            }
            None => None,
        });
    }
    let mut names = Vec::new();
    let mut name_width = 0;
    for s in &chart.series {
        let shown = series_name(figure, s);
        // No room at all asks for two lines, where the name has a space to break at.
        let room = if plan.naming == Naming::Wrapped {
            0
        } else {
            i32::MAX
        };
        let written = wrapped(&sheet, &shown.value, &strong, room, chart)?;
        name_width = written.iter().map(Set::width).fold(name_width, i32::max);
        names.push(written);
    }
    let named = series > 1;
    let mut levels = Vec::new();
    let mut level_width = 0;
    for (n, level) in chart.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, places_of);
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &value);
        let written = sheet
            .set(&text, &strong, &label.path, label.span)
            .map_err(one)?;
        level_width = level_width.max(written.width());
        levels.push((level.y.value.parts(), written, color, ChartPart::Line(n)));
    }
    for (n, band) in chart.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (a, b) = band.y.value;
        let a_text = styled(a, places_of.max(a.places()));
        let range = format!("{a_text} to {}", worded(chart, b, places_of));
        let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let text = with_level(figure, &label.value, &range);
        let written = sheet
            .set(&text, &strong, &label.path, label.span)
            .map_err(one)?;
        level_width = level_width.max(written.width());
        let middle = a.parts().saturating_add(b.parts()) >> 1;
        levels.push((middle, written, color, ChartPart::Band(n)));
    }
    let mut marked = Vec::new();
    let mut mark_width = 0;
    for (n, mark) in chart.marks.iter().enumerate() {
        let value = chart
            .series
            .get(mark.series)
            .and_then(|s| s.values.get(mark.row).copied().flatten());
        let Some(value) = value else { continue };
        let fill = |t: &str| {
            let (x, y) = (super::along_x(chart, mark.row), word(value));
            let put = |words: &str, x: &str| words.replace("{x}", x).replace("{y}", &y);
            if figure.settings.math {
                outside_math(t, |words| put(words, &literal(&x)))
            } else {
                put(t, &x)
            }
        };
        let label = sheet
            .set(
                &fill(&mark.label.value),
                &strong,
                &mark.label.path,
                mark.label.span,
            )
            .map_err(one)?;
        let second = match &mark.note {
            Some(t) => Some(
                sheet
                    .set(&fill(&t.value), &note, &t.path, t.span)
                    .map_err(one)?,
            ),
            None => None,
        };
        mark_width = mark_width
            .max(label.width())
            .max(second.as_ref().map_or(0, Set::width));
        marked.push((n, mark.series, mark.row, label, second));
    }
    let too_long = |text_width: i32| {
        vec![too_wide(
            figure,
            (&chart.name.path, chart.span),
            text_width,
            width,
            false,
        )]
    };
    if [name_width, level_width, mark_width]
        .iter()
        .any(|&w| w > width >> 1)
    {
        return Err(too_long(name_width.max(level_width).max(mark_width)));
    }

    // Room above the plot.
    let line = up(note.line_height);
    let mut plot_top = top.saturating_add(8 * U);
    // The line of keys belongs to the subtitle: right under it, with the room below.
    let mut keys = Vec::new();
    // Where the chart's box starts: at the keys, when they rise into the gap below the head.
    let mut box_top = top;
    if named && plan.naming == Naming::Key {
        let gap = up(kit.spacing.title_gap);
        // Without a subtitle there is only the title to sit under, whose capitals are large:
        // half the gap stays.
        let under = match &chart.subtitle {
            Some(_) => gap,
            None if top > margin.top => gap >> 1,
            None => 0,
        };
        let (mut x, mut y) = (left, top.saturating_sub(under).saturating_add(4 * U));
        box_top = down(y);
        for set in names.iter().filter_map(|n| n.first()) {
            let wide = set.width().saturating_add(KEY).saturating_add(6 * U);
            if x > left && x.saturating_add(wide) > right {
                x = left;
                y = y.saturating_add(line);
            }
            keys.push((x, y));
            x = x.saturating_add(wide).saturating_add(16 * U);
        }
        plot_top = y
            .saturating_add(line)
            .saturating_add(gap)
            .saturating_add(4 * U);
    }
    if let Some(title) = &chart.y.title {
        let written = sheet
            .set(&title.value, &note, &title.path, title.span)
            .map_err(one)?;
        let y = top.saturating_add(baseline(&written, &note));
        let deep = line_box(&written, &note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        sheet.label(written, At::Left, left, y, kit.palette.muted, Some(0), what);
        plot_top = plot_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    // The title of the category axis heads the names of lying bars and stands under those of
    // standing ones.
    let mut under_title = None;
    let mut title_room = 0;
    if let Some(title) = &chart.x_title {
        let written = sheet
            .set(&title.value, &note, &title.path, title.span)
            .map_err(one)?;
        let deep = up(line_box(&written, &note)).saturating_add(4 * U);
        if turn.across {
            let y = plot_top.saturating_add(baseline(&written, &note));
            let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
            sheet.label(written, At::Left, left, y, kit.palette.muted, Some(0), what);
            plot_top = plot_top.saturating_add(deep);
        } else {
            title_room = deep;
            under_title = Some(written);
        }
    }
    // The category axis's labels.
    let categories: &[String] = match &chart.x {
        XColumn::Names(all) => all,
        XColumn::Numbers(_) | XColumn::Times { .. } => &[],
    };
    // Room at the sides.
    let mut ticks = Vec::new();
    let mut axis = Vec::new();
    let (mut low_end, mut high_end) = (low, high);
    let from = chart.y.from.as_ref().map(|n| n.value.parts());
    let to = chart.y.to.as_ref().map(|n| n.value.parts());
    if plan.axis {
        let step = scale::axis_step(
            low,
            high.max(low.saturating_add(1)),
            from.is_some(),
            to.is_some(),
            6,
            super::steps_that_fit(chart),
        );
        low_end = from.unwrap_or_else(|| low.div_euclid(step.max(1)).saturating_mul(step));
        high_end = to.unwrap_or_else(|| scale::up(high, step).saturating_mul(step));
        let decimals = Number::from_parts(step).map_or(0, Number::places);
        let mut all = scale::multiples(low_end, high_end, step)
            .into_iter()
            .peekable();
        while let Some(tick) = all.next() {
            let text = Number::from_parts(tick)
                .map_or_else(String::new, |v| scale::minus(&v.written(decimals)));
            // A unit is seen at least once: on the last label of the axis.
            let shown = if all.peek().is_none() {
                with_unit(chart, text.clone())
            } else {
                text.clone()
            };
            let mut written = set(&sheet, &shown, &note)?;
            sheet.stacked(&mut written, &shown, &note);
            ticks.push((tick, written));
            axis.push(text);
        }
    } else {
        low_end = from.unwrap_or(low_end);
        high_end = to.unwrap_or(high_end);
    }
    if high_end <= low_end {
        high_end = low_end.saturating_add(Number::ONE.parts());
    }
    let tick_width = ticks.iter().map(|(_, s)| s.width()).max().unwrap_or(0);

    let room_for_names = |w: i32| w.saturating_sub(left).saturating_mul(2).div_euclid(5);
    let category_room = if turn.across {
        room_for_names(right)
    } else {
        width
            .saturating_sub(tick_width)
            .checked_div(count)
            .unwrap_or(0)
            .saturating_sub(8 * U)
    };
    let mut texts = Texts {
        categories: Vec::new(),
        widest: 0,
    };
    for category in categories {
        // A category is data: in a figure with math its dollar sign is still one.
        let category = if figure.settings.math {
            Cow::Owned(literal(category))
        } else {
            Cow::Borrowed(category.as_str())
        };
        let sets = wrapped(&sheet, &category, &note, category_room, chart)?;
        texts.widest = sets.iter().map(Set::width).fold(texts.widest, i32::max);
        texts.categories.push(sets);
    }
    // Category names are never turned, thinned or cut: where they do not fit, say so.
    if !turn.across && texts.widest > category_room {
        let units = |v: i32| v.saturating_add(U - 1).div_euclid(U);
        let message = format!(
            "chart.{name}: the category names are up to {} units wide and each of {count} \
             categories has {}; set `horizontal = true`, shorten them or give a larger `size`.",
            units(texts.widest),
            units(category_room.max(0)),
        );
        let mut diagnostic = Diagnostic::new(Code::G002, message);
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    // Category names are never turned, thinned or cut: where they do not fit, say so.
    if !turn.across && texts.widest > category_room {
        let units = |v: i32| v.saturating_add(U - 1).div_euclid(U);
        let message = format!(
            "chart.{name}: the category names are up to {} units wide and each of {count} \
             categories has {}; set `horizontal = true`, shorten them or give a larger `size`.",
            units(texts.widest),
            units(category_room.max(0)),
        );
        let mut diagnostic = Diagnostic::new(Code::G002, message);
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    let lines_of = if texts.categories.iter().any(|c| c.len() > 1) {
        2
    } else {
        1
    };

    // The column at the right: names of a standing pile, and of lines and bands.
    let right_names = !turn.across && stack && named && plan.naming != Naming::Key;
    let column = if turn.across {
        0
    } else {
        level_width.max(if right_names { name_width } else { 0 })
    };
    let value_room = if chart.bars.values {
        value_width.saturating_add(GAP)
    } else {
        0
    };
    let after_names = if turn.across && named && !stack && plan.naming != Naming::Key {
        name_width.saturating_add(GAP)
    } else {
        0
    };
    let marks_after = if turn.across && !marked.is_empty() {
        mark_width.saturating_add(14 * U)
    } else {
        0
    };

    // The names of spans: in rows over standing bars, in a column beside lying ones.
    let span_names = span::names(&sheet, figure, chart, kit, &strong)?;
    let span_column = span_names.iter().map(|n| n.set.width()).max().unwrap_or(0);
    let mut span_places = Vec::new();
    let mut span_top = 0;
    // What a span's tint covers from top to bottom under standing bars.
    let mut span_bounds = (0, 0);
    let bottom_labels;
    let (c_start, c_end, v_start, v_end, frame_bottom);
    // Where a lying span's tint starts.
    let names_edge = left.saturating_add(texts.widest).saturating_add(4 * U);
    if turn.across {
        if texts.widest > category_room {
            return Err(too_long(texts.widest));
        }
        let names_end = left.saturating_add(texts.widest);
        let mut x0 = names_end.saturating_add(10 * U);
        if negative {
            x0 = x0.saturating_add(value_room);
        }
        let x1 = right
            .saturating_sub(if positive {
                value_room.saturating_add(after_names).max(tick_width >> 1)
            } else {
                // The zero line stands at this end: its ink stays in the chart.
                (tick_width >> 1).max(U)
            })
            .saturating_sub(marks_after)
            .saturating_sub(if span_column > 0 {
                span_column.saturating_add(16 * U)
            } else {
                0
            });
        // Names of the lines stand above the plot, a row each.
        let rows = i32::try_from(levels.len()).unwrap_or(0);
        plot_top = plot_top.saturating_add(rows.saturating_mul(line));
        if stack && named && plan.naming != Naming::Key {
            plot_top = plot_top.saturating_add(line.saturating_add(6 * U));
        }
        bottom_labels = if plan.axis {
            line.saturating_add(6 * U)
        } else {
            0
        };
        let thick = if beside > 1 { THICK_GROUPED } else { THICK };
        let group = beside.saturating_mul(thick).saturating_add(inners);
        let between = group.saturating_mul(2).div_euclid(5).clamp(12 * U, 28 * U);
        let pitch = group.saturating_add(between).max(if lines_of > 1 {
            line.saturating_mul(2).saturating_add(8 * U)
        } else {
            line.saturating_add(8 * U)
        });
        let natural = pitch.saturating_mul(count);
        let foot = match &chart.size {
            Some(size) => top.saturating_add(up(size.value.1)),
            None => plot_top
                .saturating_add(natural)
                .saturating_add(bottom_labels),
        };
        let lowest = foot.saturating_sub(bottom_labels);
        (c_start, c_end, v_start, v_end, frame_bottom) = (plot_top, lowest, x0, x1, foot);
    } else {
        let mut x0 = left;
        if plan.axis {
            x0 = x0.saturating_add(tick_width).saturating_add(10 * U);
        }
        let x1 = right.saturating_sub(if column > 0 {
            column.saturating_add(16 * U)
        } else {
            0
        });
        let height = up(chart.size.as_ref().map_or(SIZE.1, |s| s.value.1));
        let frame_foot = top.saturating_add(height);
        let foot = frame_foot.saturating_sub(title_room);
        bottom_labels = line.saturating_mul(lines_of).saturating_add(6 * U);
        let room = down(x1.saturating_sub(x0).checked_div(count).unwrap_or(0));
        let middle = |n: usize| {
            let (from, to) = chart.spans.get(n).map_or((0, 0), |s| s.x.value);
            let halves = from.saturating_add(to).saturating_add(1);
            let half = i128::from(room >> 1);
            x0.saturating_add(i32::try_from(halves.saturating_mul(half)).unwrap_or(0))
        };
        let (places, rows) = span::rows(figure, chart, &span_names, middle, (x0, x1))?;
        span_places = places;
        span_top = plot_top;
        if rows > 0 {
            let rows = i32::try_from(rows).unwrap_or(0);
            plot_top = plot_top
                .saturating_add(rows.saturating_mul(up(strong.line_height)))
                .saturating_add(8 * U);
        }
        let under_names = plot_top;
        // Names over the first group stand a line above its values.
        if named && !stack && plan.naming != Naming::Key {
            let tall = if plan.naming == Naming::Wrapped { 2 } else { 1 };
            plot_top = plot_top.saturating_add(line.saturating_mul(tall).saturating_add(4 * U));
        }
        if !marked.is_empty() {
            plot_top = plot_top.saturating_add(line.saturating_mul(2));
        }
        let room = if chart.bars.values { 18 * U } else { 0 };
        let head = if positive { room } else { 0 };
        // Below a value that hangs, the names keep the distance they have below the zero line.
        let tail = if hangs { 24 * U } else { 0 };
        let v0 = plot_top.saturating_add(head);
        let mut v1 = foot.saturating_sub(bottom_labels).saturating_sub(tail);
        // With nothing above zero, the names stand over the zero line.
        let mut v0 = v0;
        if !positive {
            v0 = plot_top.saturating_add(bottom_labels);
            // Room under the lowest tick's label, which is centred on the plot's end.
            let under = if plan.axis { line >> 1 } else { U };
            v1 = foot.saturating_sub(tail.max(under));
        }
        (c_start, c_end, v_start, v_end, frame_bottom) = (x0, x1, v0, v1, frame_foot);
        if let Some(written) = under_title.take() {
            let middle = x0.saturating_add(x1) >> 1;
            let y = foot
                .saturating_add(2 * U)
                .saturating_add(baseline(&written, &note));
            let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
            sheet.label(
                written,
                At::Centre,
                middle,
                y,
                kit.palette.muted,
                Some(0),
                what,
            );
        }
        span_bounds = (under_names, v0.max(v1));
    }
    let frame = Rect {
        x0: left,
        y0: box_top,
        x1: right,
        y1: frame_bottom,
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = box_rect(figure, frame, canvas, margin, title_width);
        item.slot = item.rect;
    }

    // Each category's room, and the bars in it.
    let pitch = down(
        c_end
            .saturating_sub(c_start)
            .checked_div(count)
            .unwrap_or(0),
    );
    let widest = if turn.across {
        if beside > 1 { THICK_GROUPED } else { THICK }
    } else if beside > 1 {
        WIDEST_GROUPED
    } else {
        WIDEST
    };
    let parts = if turn.across { 70 } else { 62 };
    let share = pitch.saturating_mul(parts).div_euclid(100);
    let thick = down(
        share
            .saturating_sub(inners)
            .checked_div(beside)
            .unwrap_or(0)
            .min(widest),
    );
    if thick < 2 * U || v_end.saturating_sub(v_start).saturating_abs() < 16 * U {
        let message = format!(
            "chart.{name}: {count} categories of {beside} bars do not fit; give the chart a \\
             larger `size`{}.",
            if turn.across {
                ""
            } else {
                " or set `horizontal = true`"
            }
        );
        let mut diagnostic = Diagnostic::new(Code::G002, message);
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    let group = beside.saturating_mul(thick).saturating_add(inners);
    let lead = down(pitch.saturating_sub(group) >> 1);
    let length = v_end.saturating_sub(v_start).abs();
    let of_zero = scale::along(0, low_end, high_end, length).unwrap_or(0);
    let zero = if turn.across {
        v_start.saturating_add(of_zero)
    } else {
        v_end.saturating_sub(of_zero)
    };
    let values_at = Scale {
        low: low_end,
        high: high_end,
        zero: down(zero.saturating_add(U >> 1)),
        length,
        upward: !turn.across,
    };
    let zero = values_at.zero;

    let mut all: Vec<Bar> = Vec::with_capacity(bars.len());
    let mut piles = (0_i128, 0_i128);
    let mut last_row = usize::MAX;
    for &(n, row) in &bars {
        let Some(value) = chart
            .series
            .get(n)
            .and_then(|s| s.values.get(row).copied().flatten())
        else {
            continue;
        };
        if row != last_row {
            piles = (0, 0);
            last_row = row;
        }
        let at = i32::try_from(row).unwrap_or(0);
        let start = c_start
            .saturating_add(at.saturating_mul(pitch))
            .saturating_add(lead);
        let slot = if stack {
            0
        } else {
            i32::try_from(n).unwrap_or(0)
        };
        let c0 = start.saturating_add(slot.saturating_mul(thick.saturating_add(inner)));
        let (near, far) = if stack {
            // The ends come from the exact sums, so the parts meet and reach the total.
            let pile = if value.parts() < 0 {
                &mut piles.1
            } else {
                &mut piles.0
            };
            let from = *pile;
            *pile = pile.saturating_add(value.parts());
            (values_at.at(from), values_at.at(*pile))
        } else {
            let mut far = values_at.at(value.parts());
            // A value too small to see still has a sliver on its side of zero.
            if far == zero && value.parts() != 0 {
                let outward = if (value.parts() > 0) == values_at.upward {
                    U.saturating_neg()
                } else {
                    U
                };
                far = zero.saturating_add(outward);
            }
            (zero, far)
        };
        all.push(Bar {
            series: n,
            row,
            value,
            c0,
            c1: c0.saturating_add(thick),
            near,
            far,
        });
    }
    // A hairline of paper parts the pieces of a pile. It is taken from the drawing of the
    // piece further out, so that every end stays where its exact sum puts it.
    if stack {
        let mut sides: BTreeSet<(usize, bool)> = BTreeSet::new();
        for bar in &mut all {
            let further = !sides.insert((bar.row, bar.value.parts() < 0));
            let long = bar.far.saturating_sub(bar.near).saturating_abs();
            if further && long > 3 * U {
                let way = if bar.far < bar.near { -2 * U } else { 2 * U };
                bar.near = bar.near.saturating_add(way);
            }
        }
    }
    let shapes: Vec<Rect> = all
        .iter()
        .map(|b| turn.rect(b.c0, b.c1, b.near, b.far))
        .collect();
    let v_rect = |a: i32, b: i32| turn.rect(c_start, c_end, a, b);

    // Bands behind the bars, then the bars, the zero line and the reference lines.
    for (span, fill) in chart.spans.iter().zip(span::tints(figure, chart, kit)?) {
        // Its categories' whole room, less a hair between neighbouring spans.
        let at = |v: i128| {
            let v = i32::try_from(v).unwrap_or(0);
            c_start.saturating_add(v.saturating_mul(pitch))
        };
        let (from, to) = span.x.value;
        let near = at(from).saturating_add(2 * U);
        let far = at(to.saturating_add(1)).saturating_sub(2 * U);
        let shape = if turn.across {
            turn.rect(near, far, names_edge, right)
        } else {
            turn.rect(near, far, span_bounds.0, span_bounds.1)
        };
        sheet.draw(OpKind::Polygon {
            points: corners(shape),
            fill,
        });
    }
    if turn.across {
        for name in span_names {
            let (from, to) = chart.spans.get(name.span).map_or((0, 0), |s| s.x.value);
            let halves = i32::try_from(from.saturating_add(to).saturating_add(1)).unwrap_or(0);
            let middle = c_start.saturating_add(halves.saturating_mul(pitch >> 1));
            let spot = centred(&name.set, At::Right, right.saturating_sub(4 * U), middle);
            let (side, x, y) = (spot.at, spot.x, spot.y);
            let at = chart.bands.len().saturating_add(name.span);
            let what = ItemRef::Chart(chart.name.value.clone(), ChartPart::Band(at));
            sheet.label(name.set, side, x, y, name.color, Some(0), what);
        }
    } else {
        span::label(
            &mut sheet,
            chart,
            span_names,
            &span_places,
            span_top,
            &strong,
            |set| baseline(set, &strong),
        );
    }
    for band in &chart.bands {
        let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let (a, b) = band.y.value;
        sheet.draw(OpKind::Polygon {
            points: corners(v_rect(values_at.at(a.parts()), values_at.at(b.parts()))),
            fill: mix(kit.palette.paper, color.line, 15),
        });
    }
    // Bars and keys are painted in the vivid tone of their lines. A chart that writes a value
    // inside a bar repaints them all in the tone made to hold it.
    let mut painted: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    let mut written_inside = false;
    for (bar, &shape) in all.iter().zip(&shapes) {
        let fill = hues.get(bar.series).map_or(kit.palette.ink, |c| c.line);
        painted.push((sheet.ops.len(), bar.series));
        sheet.draw(OpKind::Polygon {
            points: corners(shape),
            fill,
        });
    }
    let half = U >> 1;
    // Lines stop a unit short of the plot's ends, so that their ink stays in the chart.
    let ends = (c_start.saturating_add(U), c_end.saturating_sub(U));
    let across_line = |v: i32| {
        if turn.across {
            ((v, ends.0), (v, ends.1))
        } else {
            ((ends.0, v), (ends.1, v))
        }
    };
    // Centred on the half unit beyond the bars' feet, so that it fills one pixel.
    let foot_line = if (positive && values_at.upward) || (!positive && !values_at.upward) {
        zero.saturating_add(half)
    } else {
        zero.saturating_sub(half)
    };
    let (from_end, to_end) = across_line(foot_line);
    sheet.rule(from_end, to_end, base);
    for (n, level) in chart.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let ((x0, y0), (x1, y1)) = across_line(values_at.at(level.y.value.parts()));
        sheet.draw(OpKind::Rule {
            from: Point { x: x0, y: y0 },
            to: Point { x: x1, y: y1 },
            width: LEVEL,
            color: color.line,
            group: level_group(chart, n),
            dash: Some(LEVEL_DASH),
        });
    }
    let clearance = kit.spacing.clearance;

    // Keys.
    for (n, (&(x, y), color)) in keys.iter().zip(&hues).enumerate() {
        let middle = y.saturating_add(line >> 1);
        let square = Rect {
            x0: x,
            y0: down(middle.saturating_sub(KEY >> 1)),
            x1: x.saturating_add(KEY),
            y1: down(middle.saturating_sub(KEY >> 1)).saturating_add(KEY),
        };
        painted.push((sheet.ops.len(), n));
        sheet.draw(OpKind::Polygon {
            points: corners(square),
            fill: color.line,
        });
    }

    // Categories.
    let names_above = !turn.across && !positive;
    for (row, sets) in texts.categories.into_iter().enumerate() {
        let at = i32::try_from(row).unwrap_or(0);
        let middle = c_start
            .saturating_add(at.saturating_mul(pitch))
            .saturating_add(pitch >> 1);
        let tall = i32::try_from(sets.len()).unwrap_or(1);
        for (k, written) in sets.into_iter().enumerate() {
            let k = i32::try_from(k).unwrap_or(0);
            let lift = baseline(&written, &note);
            let (side, x, y) = if turn.across {
                let first = middle.saturating_sub(tall.saturating_mul(line) >> 1);
                let y = first.saturating_add(k.saturating_mul(line));
                let x = left.saturating_add(texts.widest);
                (At::Right, x, y.saturating_add(lift))
            } else if names_above {
                let first = zero.saturating_sub(tall.saturating_mul(line).saturating_add(4 * U));
                let y = first.saturating_add(k.saturating_mul(line));
                (At::Centre, middle, y.saturating_add(lift))
            } else {
                // Below the lowest bar and its value.
                let under = if hangs {
                    v_end.saturating_add(24 * U)
                } else {
                    v_end
                };
                let y = under
                    .saturating_add(4 * U)
                    .saturating_add(k.saturating_mul(line));
                (At::Centre, middle, y.saturating_add(lift))
            };
            let what = ItemRef::Chart(name.clone(), ChartPart::XTick(row));
            sheet.label(written, side, x, y, kit.palette.muted, Some(0), what);
        }
    }

    // Value ticks, and a gridline at each.
    let gridded: Vec<i128> = ticks.iter().map(|(tick, _)| *tick).collect();
    for (n, (tick, written)) in ticks.into_iter().enumerate() {
        let at = values_at.at(tick);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTick(n));
        let (side, x, y) = if turn.across {
            let y = c_end
                .saturating_add(4 * U)
                .saturating_add(baseline(&written, &note));
            (At::Centre, at, y)
        } else {
            (
                At::Right,
                c_start.saturating_sub(10 * U),
                at.saturating_add(written.cap >> 1),
            )
        };
        sheet.label(written, side, x, y, kit.palette.muted, Some(0), what);
    }

    // Values: past the bar's end, else just within it; a part of a pile within its own.
    let plot = Rect {
        x0: left,
        y0: top,
        x1: right,
        y1: frame_bottom,
    };
    // The coordinate towards which each bar's end points, along the values.
    let outward = |bar: &Bar| {
        let grows = bar.value.parts() >= 0;
        if grows == values_at.upward { -1 } else { 1 }
    };
    let mut value_ends: Vec<i32> = all.iter().map(|b| b.far).collect();
    if chart.bars.values {
        let lines = Obstacles::of(&sheet.ops, canvas.x1);
        for (k, (bar, written)) in all.iter().zip(values).enumerate() {
            let Some(&shape) = shapes.get(k) else {
                continue;
            };
            let way = outward(bar);
            let past = |off: i32| {
                let edge = bar.far.saturating_add(off.saturating_mul(way));
                if turn.across {
                    let side = if way > 0 { At::Left } else { At::Right };
                    centred(&written, side, edge, bar.middle())
                } else {
                    let y = if way < 0 {
                        edge
                    } else {
                        edge.saturating_add(written.cap)
                    };
                    Spot {
                        set: &written,
                        at: At::Centre,
                        x: bar.middle(),
                        y,
                    }
                }
            };
            // A standing value keeps to its own bar's share of the group.
            let slot = if beside > 1 {
                thick.saturating_add(inner).saturating_sub(U)
            } else {
                pitch.saturating_sub(4 * U)
            };
            let fits_slot = if turn.across {
                true
            } else {
                written.width() <= slot
            };
            let centre = |b: &Bar| {
                let v = b.near.saturating_add(b.far) >> 1;
                if turn.across {
                    centred(&written, At::Centre, v, b.middle())
                } else {
                    centred(&written, At::Centre, b.middle(), v)
                }
            };
            let outside_at = [GAP, GAP.saturating_add(6 * U), GAP.saturating_add(14 * U)]
                .into_iter()
                .map(past)
                .filter(|_| !stack)
                .find(|spot| {
                    fits_slot
                        && clear_of(&shapes, spot.ink())
                        && sheet.free(&lines, std::slice::from_ref(spot), plot, 2 * U)
                });
            let (spot, color) = match outside_at {
                Some(spot) => (Some(spot), kit.palette.ink),
                None => {
                    let inside = if stack {
                        centre(bar)
                    } else {
                        let spot = past(0);
                        let ink = spot.ink();
                        let long = if turn.across {
                            ink.x1.saturating_sub(ink.x0)
                        } else {
                            ink.y1.saturating_sub(ink.y0)
                        };
                        let back = long.saturating_add(GAP);
                        past(back.saturating_neg())
                    };
                    let fits = within(shape, inside.ink())
                        && sheet.free(&lines, std::slice::from_ref(&inside), plot, U);
                    let solid = hues
                        .get(bar.series)
                        .map_or(kit.palette.neutral.solid, |color| color.solid);
                    let ink = tympan_model::contrast::solid_ink(
                        kit.palette.paper,
                        kit.palette.ink,
                        solid,
                    );
                    written_inside |= fits;
                    (fits.then_some(inside), ink)
                }
            };
            let Some(spot) = spot else {
                missed.value = true;
                continue;
            };
            let (at, x, y) = (spot.at, spot.x, spot.y);
            let ink = spot.ink();
            if !within(shape, ink) {
                let end = if turn.across {
                    if way > 0 { ink.x1 } else { ink.x0 }
                } else if way < 0 {
                    ink.y0
                } else {
                    ink.y1
                };
                if let Some(slot) = value_ends.get_mut(k) {
                    *slot = end;
                }
            }
            let what = ItemRef::Chart(name.clone(), ChartPart::Value(bar.series, bar.row));
            sheet.label(written, at, x, y, color, Some(0), what);
        }
        // Totals, past the end of each pile.
        for (row, total) in totals.into_iter().enumerate() {
            let Some((written, under)) = total else {
                continue;
            };
            let ends = all.iter().filter(|b| b.row == row).map(|b| b.far);
            let upward = under != values_at.upward;
            let end = if upward { ends.min() } else { ends.max() };
            let Some((end, bar)) = end.zip(all.iter().find(|b| b.row == row)) else {
                continue;
            };
            let way = if upward { -1 } else { 1 };
            let edge = end.saturating_add(GAP.saturating_mul(way));
            let spot = if turn.across {
                let side = if way > 0 { At::Left } else { At::Right };
                centred(&written, side, edge, bar.middle())
            } else {
                let y = if way < 0 {
                    edge
                } else {
                    edge.saturating_add(written.cap)
                };
                Spot {
                    set: &written,
                    at: At::Centre,
                    x: bar.middle(),
                    y,
                }
            };
            let fits = (turn.across || written.width() <= pitch.saturating_sub(4 * U))
                && clear_of(&shapes, spot.ink())
                && sheet.free(&lines, std::slice::from_ref(&spot), plot, 2 * U);
            if !fits {
                missed.value = true;
                continue;
            }
            let (at, x, y) = (spot.at, spot.x, spot.y);
            let what = ItemRef::Chart(name.clone(), ChartPart::Total(row));
            sheet.label(written, at, x, y, kit.palette.ink, Some(0), what);
        }
    }

    if written_inside {
        for (at, series) in painted {
            if let Some(op) = sheet.ops.get_mut(at)
                && let OpKind::Polygon { fill, .. } = &mut op.kind
                && let Some(color) = hues.get(series)
            {
                *fill = color.solid;
            }
        }
    }

    // Names of the series, on their bars where each has a place, and of the keys.
    if named && plan.naming == Naming::Key {
        for ((n, written), &(x, y)) in names.into_iter().flatten().enumerate().zip(&keys) {
            let color = hues.get(n).map_or(kit.palette.ink, |c| c.text);
            let x = x.saturating_add(KEY).saturating_add(6 * U);
            let spot = centred(&written, At::Left, x, y.saturating_add(line >> 1));
            let (at, x, y) = (spot.at, spot.x, spot.y);
            let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
            sheet.label(written, at, x, y, color, Some(0), what);
        }
    } else if right_names {
        // Beside the parts of the last pile, in one column with the lines' names.
        let last = chart.x.len().saturating_sub(1);
        let x = c_end.saturating_add(16 * U);
        let mut entries: Vec<Beside> = Vec::new();
        for (n, written) in names.into_iter().flatten().enumerate() {
            let part = all.iter().find(|b| b.series == n && b.row == last);
            let Some(part) = part.filter(|p| p.near != p.far) else {
                missed.name = true;
                continue;
            };
            let y = part.near.saturating_add(part.far) >> 1;
            let color = hues.get(n).map_or(kit.palette.ink, |c| c.text);
            let from = Point {
                x: part.c1.saturating_add(3 * U),
                y,
            };
            entries.push((y, written, color, ChartPart::SeriesName(n), Some((from, n))));
        }
        for (value, written, color, what) in levels.drain(..) {
            let y = values_at.at(value);
            entries.push((y, written, color.text, what, None));
        }
        let ends: Vec<i32> = entries.iter().map(|e| e.0).collect();
        let at = spread(&ends, v_start, v_end);
        for ((_, written, color, what, lead), y) in entries.into_iter().zip(at) {
            if let Some((from, n)) = lead {
                let to = Point {
                    x: x.saturating_sub(4 * U),
                    y,
                };
                let line_color = hues.get(n).map_or(kit.palette.ink, |c| c.line);
                // Only the last pile has nothing between it and the column.
                if to.x.saturating_sub(from.x) > 4 * U {
                    sheet.draw(OpKind::Line {
                        points: vec![from, to],
                        width: U,
                        color: line_color,
                        group: series_group(n),
                    });
                }
            }
            let spot = centred(&written, At::Left, x, y);
            let (side, x, y) = (spot.at, spot.x, spot.y);
            sheet.label(
                written,
                side,
                x,
                y,
                color,
                Some(0),
                ItemRef::Chart(name.clone(), what),
            );
        }
    } else if named {
        let lines = Obstacles::of(&sheet.ops, canvas.x1);
        // Each name's bar of the first group, with where its value ends.
        let firsts: Vec<Option<(Bar, i32)>> = (0..names.len())
            .map(|n| {
                let k = all.iter().position(|b| b.series == n && b.row == 0)?;
                let bar = *all.get(k)?;
                Some((bar, value_ends.get(k).copied().unwrap_or(bar.far)))
            })
            .collect();
        let free = |set: &Set, (at, x, y): (At, i32, i32)| {
            let spot = Spot { set, at, x, y };
            clear_of(&shapes, spot.ink())
                && sheet.free(&lines, std::slice::from_ref(&spot), plot, U)
        };
        let spots: Vec<Option<Vec<(At, i32, i32)>>> = if stack {
            // Over its part of the first pile, lying.
            names
                .iter()
                .zip(&firsts)
                .map(|(rows, first)| {
                    let (bar, _) = (*first)?;
                    let x = bar.near.saturating_add(bar.far) >> 1;
                    let y = bar.c0.saturating_sub((line >> 1).saturating_add(6 * U));
                    let wide = bar.far.saturating_sub(bar.near).saturating_abs();
                    rows.iter()
                        .map(|w| {
                            let spot = centred(w, At::Centre, x, y);
                            let at = (spot.at, spot.x, spot.y);
                            (w.width() <= wide && free(w, at)).then_some(at)
                        })
                        .collect()
                })
                .collect()
        } else if turn.across {
            names
                .iter()
                .zip(&firsts)
                .map(|(rows, first)| {
                    let (bar, end) = (*first)?;
                    let x = end.saturating_add(GAP.saturating_mul(outward(&bar)));
                    let side = if outward(&bar) > 0 {
                        At::Left
                    } else {
                        At::Right
                    };
                    rows.iter()
                        .map(|w| {
                            let spot = centred(w, side, x, bar.middle());
                            let at = (spot.at, spot.x, spot.y);
                            free(w, at).then_some(at)
                        })
                        .collect()
                })
                .collect()
        } else {
            let gap = strong.size.saturating_mul(3).div_euclid(2);
            let over = Over { line, gap, zero };
            over.names(&names, &firsts, &free)
        };
        for ((n, rows), spots) in names.into_iter().enumerate().zip(spots) {
            let Some(spots) = spots else {
                missed.name = true;
                continue;
            };
            let color = hues.get(n).map_or(kit.palette.ink, |c| c.text);
            for (written, (at, x, y)) in rows.into_iter().zip(spots) {
                let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
                sheet.label(written, at, x, y, color, Some(0), what);
            }
        }
    }

    // Names of lines and bands left: at the right of standing bars, over lying ones.
    if !levels.is_empty() && !turn.across {
        let x = c_end.saturating_add(16 * U);
        let ends: Vec<i32> = levels.iter().map(|l| values_at.at(l.0)).collect();
        let at = spread(&ends, v_start, v_end);
        for ((_, written, color, part), y) in levels.drain(..).zip(at) {
            let spot = centred(&written, At::Left, x, y);
            let (side, x, y) = (spot.at, spot.x, spot.y);
            let what = ItemRef::Chart(name.clone(), part);
            sheet.label(written, side, x, y, color.text, Some(0), what);
        }
    }
    levels.sort_by_key(|l| l.0);
    let rows = i32::try_from(levels.len()).unwrap_or(0);
    for (row, (value, written, color, part)) in levels.into_iter().enumerate() {
        let row = i32::try_from(row).unwrap_or(0);
        let up_from = rows.saturating_sub(row);
        let pile = if stack && named && plan.naming != Naming::Key {
            line
        } else {
            0
        };
        let y = c_start
            .saturating_sub(pile)
            .saturating_sub(up_from.saturating_mul(line))
            .saturating_add(line >> 1);
        let x = values_at.at(value);
        let side = if x.saturating_add(written.width() >> 1) > right {
            At::Right
        } else {
            At::Centre
        };
        let spot = centred(&written, side, x, y);
        let (side, x, y) = (spot.at, spot.x, spot.y);
        let what = ItemRef::Chart(name.clone(), part);
        sheet.label(written, side, x, y, color.text, Some(0), what);
    }

    // Marked bars: a name past the value, further off with a leader where something is there.
    for (n, series_n, row, label, second) in marked {
        let found = all
            .iter()
            .position(|b| b.series == series_n && b.row == row);
        let Some((k, bar)) = found.and_then(|k| Some((k, all.get(k)?))) else {
            continue;
        };
        let lines = Obstacles::of(&sheet.ops, canvas.x1);
        let end = value_ends.get(k).copied().unwrap_or(bar.far);
        let under = if second.is_some() { line } else { 0 };
        let mut chosen = None;
        let mut first = None;
        for step in 0..12_i32 {
            let off = GAP.saturating_add(step.saturating_mul(6 * U));
            let (side, x, y) = if turn.across {
                let side = if outward(bar) > 0 {
                    At::Left
                } else {
                    At::Right
                };
                let x = end.saturating_add(off.saturating_mul(outward(bar)));
                (
                    side,
                    x,
                    bar.middle()
                        .saturating_sub(under >> 1)
                        .saturating_add(4 * U),
                )
            } else {
                let y = end
                    .saturating_sub(off)
                    .saturating_sub(under)
                    .saturating_sub(2 * U);
                (At::Centre, bar.middle(), y)
            };
            let mut spots = vec![Spot {
                set: &label,
                at: side,
                x,
                y,
            }];
            if let Some(set) = &second {
                spots.push(Spot {
                    set,
                    at: side,
                    x,
                    y: y.saturating_add(under),
                });
            }
            first.get_or_insert((side, x, y));
            let free = spots.iter().all(|s| clear_of(&shapes, s.ink()))
                && sheet.free(&lines, &spots, plot, clearance);
            if free {
                chosen = Some((side, x, y));
                break;
            }
        }
        let Some((side, x, y)) = chosen.or(first) else {
            continue;
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::Mark(n));
        sheet.label(label, side, x, y, kit.palette.ink, Some(0), what);
        if let Some(set) = second {
            let what = ItemRef::Chart(name.clone(), ChartPart::MarkNote(n));
            sheet.label(
                set,
                side,
                x,
                y.saturating_add(under),
                kit.palette.muted,
                Some(0),
                what,
            );
        }
    }

    // Gridlines, under everything and broken where a label stands.
    if plan.axis {
        let lines: Vec<i32> = if turn.across {
            Vec::new()
        } else {
            gridded
                .iter()
                .map(|&v| values_at.at(v))
                .map(|v| down(v).saturating_add(half))
                .filter(|&v| v != foot_line)
                .collect()
        };
        let mut under = sheet.broken(ends, &lines, grid, 3 * U);
        if turn.across {
            let marks: Vec<i32> = gridded.iter().map(|&v| values_at.at(v)).collect();
            for x in marks {
                let x = down(x).saturating_add(half);
                if x == foot_line {
                    continue;
                }
                under.extend(sheet.upright(ends, x, grid));
            }
        }
        let at = chart.bands.len().saturating_add(chart.spans.len());
        sheet.ops.splice(at..at, under);
    }

    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let scene = Scene {
        canvas,
        clearance,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: stroke::of_scene(&drawing),
        groups: Vec::new(),
    };
    let placed = Placed::new(scene, sheet.table, drawing).map_err(|error| {
        vec![Diagnostic::new(
            Code::I001,
            format!("The scene and the drawing of the chart do not fit one another: {error:?}."),
        )]
    })?;
    Ok((placed.with_axis(axis), missed))
}
