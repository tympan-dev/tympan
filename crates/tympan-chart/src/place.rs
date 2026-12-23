//! A chart to a placed figure: the title, the plot, its axes, its lines and the names at
//! their ends ([charts RFC, "Axes, labels and looks"]).
//!
//! The scene holds the chart's box and one item for every label. Lines are in the drawing
//! alone, and [`crate::findings`] judges the labels against them.
//!
//! [charts RFC, "Axes, labels and looks"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#axes-labels-and-looks

use tympan_kernel::{Item, Role, Scene};
use tympan_model::chart::{Chart, Number};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::kit::{ColorRole, Feature, Kit, Rgb8, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::span::{Located, Span};
use tympan_model::text::{Measure, Run, TextError};

use crate::digits::Digits;
use crate::scale::{self, Tick};

/// An empty rectangle, before the chart's box is measured.
const NOWHERE: Rect = Rect {
    x0: 0,
    y0: 0,
    x1: 0,
    y1: 0,
};
/// Sub-units to a scene unit.
const U: i32 = 1024;
/// The chart box of a figure that states no size: with the kit's margins, 830 wide.
const SIZE: (i32, i32) = (774 * U, 360 * U);
/// Kit colour roles in the order series take them.
const HUES: [&str; 5] = ["blue", "jade", "orange", "iris", "slate"];
/// Between the baselines of two names at line ends, at least.
const NAME_PITCH: i32 = 20 * U;
/// A line, and a line of a series with many points.
const LINE: i32 = 2560;
const FINE_LINE: i32 = 1792;
/// Past this many rows a series is drawn fine.
const DENSE: usize = 200;
const END_DOT: i32 = 4608;
const GAP_DOT: i32 = 3584;

/// The group of the gridlines and tick stubs; series `n` is group `n + 1`.
pub(crate) const GRID: usize = 0;

pub(crate) fn series_group(n: usize) -> usize {
    n.saturating_add(1)
}

/// The nearest whole unit from below, and from above.
fn down(v: i32) -> i32 {
    v.div_euclid(U).saturating_mul(U)
}

fn up(v: i32) -> i32 {
    down(v.saturating_add(U - 1))
}

/// A shaped label, its baseline's start not yet chosen.
struct Set {
    run: Run,
}

impl Set {
    fn width(&self) -> i32 {
        self.run.advance
    }
}

/// What is being built.
struct Sheet<'a> {
    figure: &'a Figure,
    measure: &'a dyn Measure,
    items: Vec<Item>,
    table: ItemTable,
    ops: Vec<Op>,
}

/// Where a label stands against its `x`.
#[derive(Clone, Copy)]
enum At {
    Left,
    Centre,
    Right,
}

impl Sheet<'_> {
    #[expect(
        clippy::result_large_err,
        reason = "a diagnostic is what a run returns"
    )]
    fn set(
        &self,
        text: &str,
        style: &TextStyle,
        path: &str,
        span: Span,
    ) -> Result<Set, Diagnostic> {
        let fail = |code: Code, message: String| {
            let mut diagnostic = Diagnostic::new(code, message);
            diagnostic
                .subjects
                .push(self.figure.subject(None, path, span));
            diagnostic
        };
        let run = self
            .measure
            .shape(text, style)
            .map_err(|error| match error {
                TextError::MissingGlyph { cluster } => fail(
                    Code::T001,
                    format!("The font has no glyph for a character at byte {cluster} of {path}."),
                ),
                TextError::TooLarge => fail(Code::G001, format!("{path} is too large to place.")),
                TextError::UnknownFont(font) | TextError::BadFont(font) => fail(
                    Code::I001,
                    format!("{path} could not be shaped with font {}.", font.0),
                ),
            })?;
        Ok(Set { run })
    }

    /// Places a label with its baseline at `y`, as an item inside `parent`.
    #[expect(
        clippy::too_many_arguments,
        reason = "a label is a text, a place, a colour, a parent and a name"
    )]
    fn label(
        &mut self,
        set: Set,
        at: At,
        x: i32,
        y: i32,
        color: Rgb8,
        parent: Option<usize>,
        what: ItemRef,
    ) {
        let start = match at {
            At::Left => x,
            At::Centre => x.saturating_sub(set.width() >> 1),
            At::Right => x.saturating_sub(set.width()),
        };
        // Whole units, so that the text sits the same at 1x and 2x.
        let origin = Point {
            x: down(start.saturating_add(U >> 1)),
            y: down(y.saturating_add(U >> 1)),
        };
        let ink = set.run.ink;
        if ink.x0 >= ink.x1 || ink.y0 >= ink.y1 {
            return;
        }
        let rect = Rect {
            x0: origin.x.saturating_add(ink.x0),
            y0: origin.y.saturating_add(ink.y0),
            x1: origin.x.saturating_add(ink.x1),
            y1: origin.y.saturating_add(ink.y1),
        };
        let item = self.table.push(what);
        self.items.push(Item {
            role: Role::Label,
            rect,
            slot: rect,
            parent,
            edge: None,
        });
        self.ops.push(Op {
            item,
            kind: OpKind::Glyphs {
                run: set.run,
                origin,
                color,
            },
        });
    }

    fn draw(&mut self, kind: OpKind) {
        // Every line and point belongs to the chart's box, item 0.
        self.ops.push(Op { item: 0, kind });
    }

    fn rule(&mut self, from: (i32, i32), to: (i32, i32), color: Rgb8) {
        self.draw(OpKind::Rule {
            from: Point {
                x: from.0,
                y: from.1,
            },
            to: Point { x: to.0, y: to.1 },
            width: U,
            color,
            group: GRID,
        });
    }
}

/// `style` with figures of one width, so that the numbers of an axis line up.
fn tabular(style: &TextStyle) -> TextStyle {
    let mut style = style.clone();
    style.features.extend(Feature::new("tnum", 1));
    style
}

/// From the top of a line box to its baseline.
fn baseline(set: &Set, style: &TextStyle) -> i32 {
    let leading = style.line_height.saturating_sub(set.run.ascent);
    (leading.saturating_sub(set.run.descent) >> 1).saturating_add(set.run.ascent)
}

/// `percent` of the way from `from` to `to`, channel by channel.
fn mix(from: Rgb8, to: Rgb8, percent: u32) -> Rgb8 {
    let channel = |a: u8, b: u8| {
        let near = u32::from(a).saturating_mul(100_u32.saturating_sub(percent));
        let sum = near.saturating_add(u32::from(b).saturating_mul(percent));
        u8::try_from(sum.saturating_add(50).div_euclid(100)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
    }
}

/// The y axis: its range, its ticks and the decimals they are written with.
struct Range {
    low: i128,
    high: i128,
    ticks: Vec<i128>,
    places: u32,
}

/// An end of a stated range.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    From,
    To,
}

/// The values past one end of the stated range: how many, and the furthest with its series and
/// row.
struct Past {
    count: usize,
    value: Number,
    series: usize,
    row: usize,
}

fn past(chart: &Chart, side: Side) -> Option<Past> {
    let bound = match side {
        Side::From => chart.y.from.as_ref(),
        Side::To => chart.y.to.as_ref(),
    }?
    .value;
    let mut found: Option<Past> = None;
    for (series, s) in chart.series.iter().enumerate() {
        for (row, value) in s.values.iter().enumerate() {
            let Some(value) = *value else { continue };
            let beyond = match side {
                Side::From => value < bound,
                Side::To => value > bound,
            };
            if !beyond {
                continue;
            }
            let count = found.as_ref().map_or(0, |p| p.count).saturating_add(1);
            let further = found.as_ref().is_none_or(|p| match side {
                Side::From => value < p.value,
                Side::To => value > p.value,
            });
            match &mut found {
                Some(p) if !further => p.count = count,
                _ => {
                    found = Some(Past {
                        count,
                        value,
                        series,
                        row,
                    });
                }
            }
        }
    }
    found
}

/// G014 for one end of the range, if values lie past it.
fn outside(figure: &Figure, chart: &Chart, side: Side) -> Option<Diagnostic> {
    let past = past(chart, side)?;
    let (key, bound, beyond, furthest) = match side {
        Side::From => ("from", chart.y.from.as_ref()?, "below", "least"),
        Side::To => ("to", chart.y.to.as_ref()?, "above", "greatest"),
    };
    let series = chart.series.get(past.series)?;
    let name = series.label.as_ref().unwrap_or(&series.column);
    let (values, are) = if past.count == 1 {
        ("value", "is")
    } else {
        ("values", "are")
    };
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{} {values} of the chart {are} {beyond} {} = {}; the {furthest} is {} ({}, row {}). \
             Every value must be shown: widen `{key}` or remove it.",
            past.count,
            bound.path,
            bound.value.written(bound.value.places()),
            past.value.written(past.value.places()),
            name.value,
            past.row.saturating_add(1),
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &bound.path, bound.span));
    Some(diagnostic)
}

/// A wider end for a stated range that leaves values out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Widening {
    /// The key: `chart.sales.y.to`.
    pub path: String,
    /// Where its value was written.
    pub span: Span,
    /// The new value as TOML: the next step past the furthest value.
    pub value: String,
}

/// For each end of the y axis that values lie past, the value that would hold them. It is a
/// candidate: whoever offers it runs it first.
#[must_use]
pub fn widenings(chart: &Chart) -> Vec<Widening> {
    let values = || {
        chart
            .series
            .iter()
            .flat_map(|s| s.values.iter().flatten().map(|v| v.parts()))
    };
    let (Some(least), Some(greatest)) = (values().min(), values().max()) else {
        return Vec::new();
    };
    [Side::From, Side::To]
        .into_iter()
        .filter_map(|side| {
            past(chart, side)?;
            let stated = |n: &Option<Located<Number>>| n.as_ref().map(|n| n.value.parts());
            let (bound, low, high) = match side {
                Side::From => (&chart.y.from, None, stated(&chart.y.to)),
                Side::To => (&chart.y.to, stated(&chart.y.from), None),
            };
            let bound = bound.as_ref()?;
            let step = scale::step(
                low.unwrap_or(least).min(least),
                high.unwrap_or(greatest).max(greatest),
                low.is_none(),
                high.is_none(),
                6,
            );
            let to = match side {
                Side::From => least.div_euclid(step).saturating_mul(step),
                Side::To => scale::up(greatest, step).saturating_mul(step),
            };
            let to = Number::from_parts(to)?;
            Some(Widening {
                path: bound.path.clone(),
                span: bound.span,
                value: to.written(to.places()).replace(',', ""),
            })
        })
        .collect()
}

/// The range that holds every value, or the stated one when every value is inside it.
fn range(figure: &Figure, chart: &Chart) -> Result<Range, Vec<Diagnostic>> {
    let values = || {
        chart
            .series
            .iter()
            .flat_map(|s| s.values.iter().flatten().map(|v| v.parts()))
    };
    let (mut low, mut high) = (values().min().unwrap_or(0), values().max().unwrap_or(0));
    if low == high {
        let one = Number::ONE.parts();
        (low, high) = (low.saturating_sub(one), high.saturating_add(one));
    }
    let from = chart.y.from.as_ref().map(|n| n.value.parts());
    let to = chart.y.to.as_ref().map(|n| n.value.parts());
    let found: Vec<Diagnostic> = [Side::From, Side::To]
        .into_iter()
        .filter_map(|side| outside(figure, chart, side))
        .collect();
    if !found.is_empty() {
        return Err(found);
    }
    let low = from.unwrap_or(low);
    let high = to.unwrap_or(high);
    if low >= high {
        let mut diagnostic = Diagnostic::new(
            Code::G014,
            "The stated end of the y axis leaves no room for the data.",
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    let step = scale::step(low, high, from.is_none(), to.is_none(), 6);
    let below = low.div_euclid(step.max(1)).saturating_mul(step);
    let low = from.unwrap_or(below);
    let high = to.unwrap_or_else(|| scale::up(high, step).saturating_mul(step));
    Ok(Range {
        low,
        high,
        ticks: scale::multiples(low, high, step),
        places: Number::from_parts(step).map_or(0, Number::places),
    })
}

#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
/// The colours of each series: the one it names, else the next of the kit's in a fixed order
/// that no series names.
fn colors(figure: &Figure, chart: &Chart, kit: &Kit) -> Result<Vec<ColorRole>, Diagnostic> {
    let role = |name: &str| {
        kit.colors
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, role)| *role)
    };
    let named: Vec<&str> = chart
        .series
        .iter()
        .filter_map(|s| s.color.as_ref().map(|c| c.value.as_str()))
        .collect();
    let mut free = HUES.iter().filter(|h| !named.contains(h));
    chart
        .series
        .iter()
        .map(|series| {
            let (name, path, span) = match &series.color {
                Some(c) => (Some(c.value.as_str()), c.path.as_str(), c.span),
                None => (
                    free.next().copied(),
                    series.column.path.as_str(),
                    series.column.span,
                ),
            };
            name.and_then(role).ok_or_else(|| {
                let message = match name {
                    Some(name) => format!("{path}: the kit has no colour `{name}`."),
                    None => format!(
                        "{path}: there are more series than colours to give them; name a \
                         `color` for each."
                    ),
                };
                let mut diagnostic = Diagnostic::new(Code::K003, message);
                diagnostic.subjects.push(figure.subject(None, path, span));
                diagnostic
            })
        })
        .collect()
}

/// One series as it will be drawn.
struct Trace {
    /// The unbroken runs of points.
    runs: Vec<Vec<Point>>,
    color: ColorRole,
    name: Set,
    value: Set,
}

impl Trace {
    fn end(&self) -> Point {
        self.runs
            .last()
            .and_then(|r| r.last())
            .copied()
            .unwrap_or_default()
    }
}

/// Where the names at line ends stand: as near their lines as they can be, `NAME_PITCH` apart
/// and within `[low, high]`.
fn spread(ends: &[i32], low: i32, high: i32) -> Vec<i32> {
    let mut order: Vec<usize> = (0..ends.len()).collect();
    order.sort_by_key(|&i| ends.get(i).copied());
    let mut at: Vec<i32> = order.iter().filter_map(|&i| ends.get(i).copied()).collect();
    // Down from the top, then up from the bottom.
    let mut floor = low;
    for y in &mut at {
        *y = (*y).max(floor);
        floor = y.saturating_add(NAME_PITCH);
    }
    let mut ceiling = high;
    for y in at.iter_mut().rev() {
        *y = (*y).min(ceiling);
        ceiling = y.saturating_sub(NAME_PITCH);
    }
    let mut out = vec![0; ends.len()];
    for (&i, &y) in order.iter().zip(&at) {
        if let Some(slot) = out.get_mut(i) {
            *slot = y;
        }
    }
    out
}

/// Places a figure that is one chart.
///
/// # Errors
///
/// A value outside a stated range (G014), a colour the kit lacks (K003) or text that cannot be
/// set.
pub fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let text = &kit.text;
    let margin = kit.spacing.margin;
    let note = tabular(&text.note);
    let edge = tabular(&text.edge);
    // The approved look: gridlines faint, the line under them all darker, end names bold.
    let panel = kit.colors.iter().find(|(n, _)| n.as_str() == "panel");
    let panel = panel.map_or(kit.muted, |(_, role)| role.line);
    let grid = mix(kit.paper, panel, 55);
    let base = mix(kit.paper, kit.muted, 60);
    let mut strong = edge.clone();
    strong.weight = 700;
    let digits = Digits::of(measure, &note);

    // The chart box is item 0; it gets its rectangle once the head is measured.
    let name = chart.name.value.clone();
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });

    let (width, height) = chart.size.as_ref().map_or(SIZE, |s| s.value);
    let (width, height) = (up(width), up(height));
    let left = margin.left;
    let mut top = margin.top;
    let mut title_width = 0;
    if let Some(title) = figure.title.as_ref().filter(|t| !t.value.is_empty()) {
        let set = sheet
            .set(&title.value, &text.title, &title.path, title.span)
            .map_err(one)?;
        // The margin ends at the top of the capitals, as in a diagram.
        let capital = sheet
            .set("H", &text.title, &title.path, title.span)
            .map_err(one)?;
        let reach = baseline(&capital, &text.title).saturating_add(capital.run.ink.y0);
        let lift = down(reach.clamp(0, margin.top));
        let line = margin.top.saturating_sub(lift);
        let y = line.saturating_add(baseline(&set, &text.title));
        title_width = set.width();
        sheet.label(set, At::Left, left, y, kit.ink, None, ItemRef::Figure);
        top = up(line.saturating_add(text.title.line_height));
    }
    if let Some(subtitle) = chart.subtitle.as_ref().filter(|t| !t.value.is_empty()) {
        let set = sheet
            .set(&subtitle.value, &note, &subtitle.path, subtitle.span)
            .map_err(one)?;
        let line = top.saturating_add(4 * U);
        let y = line.saturating_add(baseline(&set, &note));
        title_width = title_width.max(set.width());
        let what = ItemRef::Chart(name.clone(), ChartPart::Subtitle);
        sheet.label(set, At::Left, left, y, kit.muted, None, what);
        top = up(line.saturating_add(note.line_height));
    }
    if top > margin.top {
        top = top.saturating_add(up(kit.spacing.title_gap));
    }
    let frame = Rect {
        x0: left,
        y0: top,
        x1: left.saturating_add(width),
        y1: top.saturating_add(height),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = frame;
        item.slot = frame;
    }
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };

    let y = range(figure, chart)?;
    let points = scale::points(&chart.x);
    let (first, last) = (
        points.first().copied().unwrap_or(0),
        points.last().copied().unwrap_or(0),
    );

    // Room to the left for the y labels, to the right for the names, below for the x labels.
    let mut y_labels = Vec::new();
    let mut y_width = 0;
    for &tick in &y.ticks {
        let written = Number::from_parts(tick).map_or_else(String::new, |n| n.written(y.places));
        let mut set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        digits.even(&mut set.run);
        y_width = y_width.max(set.width());
        y_labels.push((tick, set));
    }
    let hues = colors(figure, chart, kit).map_err(one)?;
    let mut names = Vec::new();
    let mut end_width = 0;
    for series in &chart.series {
        let shown = series.label.as_ref().unwrap_or(&series.column);
        let name_set = sheet
            .set(&shown.value, &strong, &shown.path, shown.span)
            .map_err(one)?;
        let places = series
            .values
            .iter()
            .flatten()
            .map(|v| v.places())
            .max()
            .unwrap_or(0);
        let end = series.values.iter().rev().flatten().next();
        let written = end.map_or_else(String::new, |v| v.written(places));
        // A single number keeps the font's own spacing: only a column of them is evened.
        let value_set = sheet
            .set(&written, &edge, &series.column.path, series.column.span)
            .map_err(one)?;
        let pair = name_set.width().saturating_add(6 * U);
        end_width = end_width.max(pair.saturating_add(value_set.width()));
        names.push((name_set, value_set));
    }

    let mut plot_top = frame.y0.saturating_add(8 * U);
    if let Some(title) = &chart.y.title {
        let set = sheet
            .set(&title.value, &note, &title.path, title.span)
            .map_err(one)?;
        let line = baseline(&set, &note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        let parent = Some(0);
        sheet.label(
            set,
            At::Left,
            frame.x0,
            frame.y0.saturating_add(line),
            kit.muted,
            parent,
            what,
        );
        plot_top = plot_top.saturating_add(up(note.line_height).saturating_add(4 * U));
    }
    // Gridlines are centred on the half unit, so that at 1x one fills one pixel.
    let after = frame.x0.saturating_add(y_width).saturating_add(11 * U - 1);
    let x0 = down(after).saturating_add(U >> 1);
    let before = frame.x1.saturating_sub(end_width).saturating_sub(13 * U);
    let x1 = down(before).saturating_add(U >> 1);
    let room = x1.saturating_sub(x0).max(U);
    let widest = if points.len() > 1 { 56 * U } else { U };
    let most = usize::try_from(room.checked_div(widest.max(U)).unwrap_or(1))
        .unwrap_or(1)
        .saturating_add(1);
    let ticks: Vec<Tick> = scale::x_ticks(&chart.x, most);
    let periods = ticks.iter().any(|t| t.period.is_some());
    let below = if periods { 46 * U } else { 28 * U };
    let bottom = down(frame.y1.saturating_sub(below)).saturating_add(U >> 1);
    // A height of a whole number of units to each step puts every tick on a gridline exactly.
    let steps = i32::try_from(y.ticks.len().saturating_sub(1))
        .unwrap_or(1)
        .max(1);
    let tall = down(bottom.saturating_sub(plot_top)).max(U);
    let each = tall.div_euclid(U).checked_div(steps).unwrap_or(1).max(1);
    let tall = each.saturating_mul(steps).saturating_mul(U);
    let y0 = bottom.saturating_sub(tall);
    let place_y =
        |v: i128| scale::along(v, y.low, y.high, tall).map_or(bottom, |d| bottom.saturating_sub(d));
    let wide = x1.saturating_sub(x0);
    let place_x = |v: i128| scale::along(v, first, last, wide).map_or(x0, |d| x0.saturating_add(d));

    for (n, (tick, set)) in y_labels.into_iter().enumerate() {
        let at = place_y(tick);
        let color = if at == bottom { base } else { grid };
        sheet.rule((x0, at), (x1, at), color);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTick(n));
        let y = at.saturating_add(set.run.ink.y0.saturating_abs() >> 1);
        let right = x0.saturating_sub(10 * U);
        sheet.label(set, At::Right, right, y, kit.muted, Some(0), what);
    }
    for (n, tick) in ticks.iter().enumerate() {
        let at = place_x(tick.at);
        let at = down(at).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(5 * U)), base);
        let set = sheet
            .set(&tick.label, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        let what = ItemRef::Chart(name.clone(), ChartPart::XTick(n));
        let y = bottom.saturating_add(22 * U);
        sheet.label(set, At::Centre, at, y, kit.muted, Some(0), what);
        if let Some(period) = &tick.period {
            let set = sheet
                .set(period, &strong, &chart.name.path, chart.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::XPeriod(n));
            let y = bottom.saturating_add(40 * U);
            sheet.label(set, At::Centre, at, y, kit.ink, Some(0), what);
        }
    }

    let traces: Vec<Trace> = chart
        .series
        .iter()
        .zip(hues)
        .zip(names)
        .map(|((series, color), (name, value))| {
            let mut runs: Vec<Vec<Point>> = vec![Vec::new()];
            for (at, v) in points.iter().zip(&series.values) {
                match v {
                    Some(v) => {
                        let point = Point {
                            x: place_x(*at),
                            y: place_y(v.parts()),
                        };
                        if let Some(run) = runs.last_mut() {
                            run.push(point);
                        }
                    }
                    None => runs.push(Vec::new()),
                }
            }
            runs.retain(|r| !r.is_empty());
            Trace {
                runs,
                color,
                name,
                value,
            }
        })
        .collect();

    let width = if points.len() > DENSE {
        FINE_LINE
    } else {
        LINE
    };
    for (n, trace) in traces.iter().enumerate() {
        for run in &trace.runs {
            if run.len() > 1 {
                sheet.draw(OpKind::Line {
                    points: run.clone(),
                    width,
                    color: trace.color.line,
                    group: series_group(n),
                });
            }
        }
    }
    // Both sides of a gap, and a value between two gaps, are marked; nothing is bridged.
    for (series, trace) in traces.iter().enumerate() {
        let count = trace.runs.len();
        for (n, run) in trace.runs.iter().enumerate() {
            let mut marked = Vec::new();
            if n > 0 {
                marked.extend(run.first().copied());
            }
            if n.saturating_add(1) < count {
                marked.extend(run.last().copied());
            }
            if run.len() == 1 && marked.is_empty() && n.saturating_add(1) < count {
                marked.extend(run.first().copied());
            }
            marked.dedup();
            for centre in marked {
                sheet.draw(OpKind::Dot {
                    centre,
                    radius: GAP_DOT,
                    color: trace.color.line,
                    group: series_group(series),
                });
            }
        }
    }
    // An end dot, unless it would hide or be hidden by another series' end.
    let ends: Vec<Point> = traces.iter().map(Trace::end).collect();
    for (n, (trace, end)) in traces.iter().zip(&ends).enumerate() {
        let near = ends.iter().enumerate().any(|(m, other)| {
            let dx = i64::from(end.x.saturating_sub(other.x));
            let dy = i64::from(end.y.saturating_sub(other.y));
            let reach = i64::from(2 * END_DOT);
            let apart = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
            m != n && apart < reach.saturating_mul(reach)
        });
        if !near {
            sheet.draw(OpKind::Dot {
                centre: *end,
                radius: END_DOT,
                color: trace.color.line,
                group: series_group(n),
            });
        }
    }
    let rows: Vec<i32> = ends.iter().map(|e| e.y).collect();
    let at = spread(&rows, y0, bottom);
    for (n, ((trace, y), end)) in traces.into_iter().zip(at).zip(ends).enumerate() {
        // A leader, where the name has left the end of its line.
        if y.saturating_sub(end.y).saturating_abs() > 3 * U || x1.saturating_sub(end.x) > U {
            let bend = Point {
                x: x1.saturating_add(5 * U),
                y: end.y,
            };
            sheet.draw(OpKind::Line {
                points: vec![
                    Point {
                        x: end.x.saturating_add(5 * U),
                        y: end.y,
                    },
                    bend,
                    Point {
                        x: x1.saturating_add(9 * U),
                        y,
                    },
                ],
                width: U,
                color: trace.color.line,
                group: series_group(n),
            });
        }
        let baseline = y.saturating_add(trace.value.run.ink.y0.saturating_abs() >> 1);
        let x = x1.saturating_add(12 * U);
        let after = x.saturating_add(trace.name.width()).saturating_add(6 * U);
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        sheet.label(
            trace.name,
            At::Left,
            x,
            baseline,
            trace.color.text,
            Some(0),
            what,
        );
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesValue(n));
        sheet.label(
            trace.value,
            At::Left,
            after,
            baseline,
            kit.muted,
            Some(0),
            what,
        );
    }

    let scene = Scene {
        canvas,
        clearance: kit.spacing.clearance,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
    };
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.paper,
        ops: sheet.ops,
    };
    Placed::new(scene, sheet.table, drawing).map_err(|error| {
        vec![Diagnostic::new(
            Code::I001,
            format!("The scene and the drawing of the chart do not fit one another: {error:?}."),
        )]
    })
}
