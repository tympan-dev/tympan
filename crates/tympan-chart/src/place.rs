//! A chart to a placed figure: the title, the plot, its axes, its lines and the names at
//! their ends ([charts RFC, "Axes, labels and looks"]).
//!
//! The scene holds the chart's box and one item for every label. Lines are in the drawing
//! alone, and [`crate::findings`] judges the labels against them.
//!
//! [charts RFC, "Axes, labels and looks"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#axes-labels-and-looks

use std::collections::BTreeSet;

use tympan_kernel::{Item, Role, Scene};
use tympan_model::chart::{Chart, Kind, Mark, Number, Series, XColumn};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Dash, Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Insets, Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, ItemTable, Name};
use tympan_model::kit::{ColorRole, Feature, Kit, Rgb8, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::span::{Located, Span};
use tympan_model::text::{Line, Measure, capitals, literal, outside_math, whole};

use crate::leaders;
use crate::scale::{self, Tick};
use crate::stroke::{self, Stroke};

mod area;
mod bar;
pub(crate) mod cells;
mod panels;
mod range;
pub(crate) mod scatter;
mod span;
pub(crate) mod stack;
mod timeline;

pub use cells::{MIN_STEP_APART, diverging_ramp, pick_text_color, sequential_ramp};
pub use panels::default_size;
pub use range::tints;
pub use scatter::tones;
pub use timeline::{place as place_timeline, timeline_findings, timeline_stroke_finding};

pub(crate) use bar::{fills, totalled};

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
const HUES: [&str; 8] = [
    "blue", "red", "cyan", "orange", "jade", "iris", "pink", "green",
];
/// Between the baselines of two names at line ends, at least.
const NAME_PITCH: i32 = 20 * U;
/// The least radius of an end dot; series whose ends are closer than two of these have none.
const LEAST_DOT: i32 = 2560;
/// From the plot to the names, with one name and with several, whose leaders need room to fan.
const GAP_ONE: i32 = 13 * U;
const GAP_FAN: i32 = 22 * U;
/// A series that ends this far short of the right edge is named beside its last point.
const SHORT: i32 = 24 * U;
/// A line, and a line of a series with many points.
const LINE: i32 = 2560;
const FINE_LINE: i32 = 1792;
/// Past this many rows a series is drawn fine.
const DENSE: usize = 200;
const END_DOT: i32 = 4608;
const GAP_DOT: i32 = 3584;
/// A reference line: its width, its dash and its gap.
const LEVEL: i32 = 2 * U;
const LEVEL_DASH: Dash = Dash {
    on: 6 * U,
    off: 4 * U,
    grid: 1,
};
/// The colour role of a reference line or band that names none.
const QUIET: &str = "slate";
/// Between a label and any line, where there is a choice: more than the rule asks.
const EASE: i32 = 2 * U;

/// The group of the gridlines and tick stubs; series `n` is group `n + 1`.
pub(crate) const GRID: usize = 0;

pub(crate) fn series_group(n: usize) -> usize {
    n.saturating_add(1)
}

/// Reference lines follow the series, and marks follow them.
fn level_group(chart: &Chart, n: usize) -> usize {
    series_group(chart.series.len()).saturating_add(n)
}

fn band_group(chart: &Chart, n: usize) -> usize {
    mark_group(chart, chart.marks.len()).saturating_add(n)
}

fn mark_group(chart: &Chart, n: usize) -> usize {
    level_group(chart, chart.lines.len()).saturating_add(n)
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
    line: Line,
    /// The height of its style's capitals: what text that stands side by side is centred and
    /// spaced by, so that a descender or a comma moves no baseline.
    cap: i32,
}

impl Set {
    fn width(&self) -> i32 {
        self.line.advance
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

/// Whether the edge of a span's tint, at one of `edges`, runs through `block`.
fn crossed(edges: &[i32], block: Rect) -> bool {
    edges.iter().any(|&x| block.x0 < x && x < block.x1)
}

/// The `label_offset` of a chart's label.
fn moved(figure: &Figure, what: &ItemRef) -> Option<Point> {
    let ItemRef::Chart(name, part) = what else {
        return None;
    };
    figure.chart_named(name)?.label_offset(*part)
}

/// Where a label stands against its `x`.
#[derive(Clone, Copy)]
enum At {
    /// Its ink starts at `x`, and not its side bearing: a title, flush with what is under it.
    Ink,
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
        let line = self
            .measure
            .shape(text, style)
            .map_err(|error| error.diagnostic(self.figure, None, path, span, text))?;
        let cap = capitals(self.measure, style);
        Ok(Set { line, cap })
    }

    #[expect(
        clippy::result_large_err,
        reason = "a diagnostic is what a run returns"
    )]
    fn set_lines(
        &self,
        text: &str,
        style: &TextStyle,
        path: &str,
        span: Span,
    ) -> Result<Vec<Set>, Diagnostic> {
        let lines = self
            .measure
            .shape_lines(text, style)
            .map_err(|error| error.diagnostic(self.figure, None, path, span, text))?;
        let cap = capitals(self.measure, style);
        Ok(lines.into_iter().map(|line| Set { line, cap }).collect())
    }

    /// Sets `set`, the number `text`, with figures that line up with its column's.
    fn stacked(&self, set: &mut Set, text: &str, style: &TextStyle) {
        // The same words were shaped just now, so this cannot fail.
        if let Ok(line) = self.measure.shape_figures(text, style) {
            set.line = line;
        }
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
        // `label_offset` moves a name from where it was placed; it is judged where it lands.
        let (x, y) = match moved(self.figure, &what) {
            Some(by) => (x.saturating_add(by.x), y.saturating_add(by.y)),
            None => (x, y),
        };
        let origin = origin(&set, at, x, y);
        let ink = set.line.unfitted;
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
            parts: false,
            kind: OpKind::Glyphs {
                line: set.line,
                origin,
                color,
            },
        });
    }

    /// Whether these labels stay in `area`, keep `clearance` from the labels already placed and
    /// stand clear of every line drawn.
    fn free(&self, lines: &Obstacles, texts: &[Spot<'_>], area: Rect, clearance: i32) -> bool {
        self.free_by(lines, texts, area, (clearance, EASE))
    }

    /// [`Sheet::free`], keeping `ease` from the lines.
    fn free_by(
        &self,
        lines: &Obstacles,
        texts: &[Spot<'_>],
        area: Rect,
        (clearance, ease): (i32, i32),
    ) -> bool {
        texts.iter().map(Spot::ink).all(|r| {
            r.x0 >= area.x0
                && r.y0 >= area.y0
                && r.x1 <= area.x1
                && r.y1 <= area.y1
                && self
                    .items
                    .iter()
                    .filter(|i| i.role == Role::Label)
                    .all(|i| !overlap(grown(r, clearance), i.rect))
                && !lines.meet(grown(r, ease))
        })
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
    fn may_lead(&self, chart: &Chart, from: Point, to: Point, group: usize) -> bool {
        let stroke = Stroke {
            a: from,
            b: to,
            half: U >> 1,
            parent: None,
            group,
        };
        let crossed = scatter::crossed(chart);
        let mut labels = self.items.iter().filter(|i| i.role == Role::Label);
        !labels.any(|i| stroke::meets(stroke, i.rect))
            && !leaders::hits(&self.ops, (from, to), group, crossed)
    }

    fn draw(&mut self, kind: OpKind) {
        // Every line and point belongs to the chart's box, item 0.
        self.ops.push(Op {
            item: 0,
            parts: false,
            kind,
        });
    }

    /// Draws paper that parts what is under it from what is drawn next.
    fn part(&mut self, kind: OpKind) {
        self.ops.push(Op {
            item: 0,
            parts: true,
            kind,
        });
    }

    /// Light lines at `heights`, under everything else and broken where a label stands. They
    /// only show how a log scale is spaced, so they are drawn last and give the labels way.
    fn between(&mut self, x: (i32, i32), heights: &[i32], color: Rgb8, air: i32) {
        let between = self.broken(x, heights, color, air);
        let first = self
            .ops
            .iter()
            .position(|op| matches!(op.kind, OpKind::Rule { group, .. } if group == GRID));
        let first = first.unwrap_or(0);
        self.ops.splice(first..first, between);
    }

    /// The stretches of `from..to` that no label stands in, `taken` being their spans.
    fn open(from: i32, to: i32, mut taken: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
        taken.sort_unstable();
        let mut open = Vec::new();
        let mut at = from;
        for (start, end) in taken.into_iter().chain([(to, to)]) {
            let stop = start.min(to);
            if stop.saturating_sub(at) >= 6 * U {
                open.push((at, stop));
            }
            at = at.max(end);
        }
        open
    }

    /// Level lines at `heights` from `x0` to `x1`, broken where a label is within `air`, not yet
    /// drawn.
    fn broken(&mut self, (x0, x1): (i32, i32), heights: &[i32], color: Rgb8, air: i32) -> Vec<Op> {
        let drawn = self.ops.len();
        for &y in heights {
            let taken = self
                .items
                .iter()
                .filter(|item| {
                    matches!(item.role, Role::Label)
                        && item.rect.y0.saturating_sub(air) < y
                        && y < item.rect.y1.saturating_add(air)
                })
                .map(|item| {
                    let rect = item.rect;
                    (
                        rect.x0.saturating_sub(air.max(4 * U)),
                        rect.x1.saturating_add(air.max(4 * U)),
                    )
                })
                .collect();
            for (from, to) in Sheet::open(x0, x1, taken) {
                self.rule((from, y), (to, y), color);
            }
        }
        self.ops.split_off(drawn)
    }

    /// An upright line at `x` from `y0` to `y1`, broken where a label stands, not yet drawn.
    fn upright(&mut self, (y0, y1): (i32, i32), x: i32, color: Rgb8) -> Vec<Op> {
        let drawn = self.ops.len();
        let taken = self
            .items
            .iter()
            .filter(|item| {
                matches!(item.role, Role::Label)
                    && item.rect.x0.saturating_sub(3 * U) < x
                    && x < item.rect.x1.saturating_add(3 * U)
            })
            .map(|item| {
                let rect = item.rect;
                (rect.y0.saturating_sub(4 * U), rect.y1.saturating_add(4 * U))
            })
            .collect();
        for (from, to) in Sheet::open(y0, y1, taken) {
            self.rule((x, from), (x, to), color);
        }
        self.ops.split_off(drawn)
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
            dash: None,
        });
    }
}

/// What a drawing is given room for beyond its first.
#[derive(Default)]
struct Need {
    /// The lines (`false`) and bands (`true`) whose names stand outside the plot, in the
    /// column of names at the right.
    outside: BTreeSet<(bool, usize)>,
    /// The layers of a stack whose names stand there too.
    layers: BTreeSet<usize>,
    /// Steps added above the data, where `to` is not stated.
    higher: u32,
}

/// What a drawing found no room for.
#[derive(Default)]
struct Short {
    outside: Vec<(bool, usize)>,
    layers: Vec<usize>,
    higher: bool,
}

impl Need {
    /// Makes room for what was short; whether that changes anything.
    fn take(&mut self, short: &Short) -> bool {
        let mut more = false;
        for &name in &short.outside {
            more |= self.outside.insert(name);
        }
        for &layer in &short.layers {
            more |= self.layers.insert(layer);
        }
        if short.higher && self.higher < 2 {
            self.higher = self.higher.saturating_add(1);
            more = true;
        }
        more
    }
}

/// The width of a bin of [`Obstacles`].
const BIN: i32 = 64 * U;

/// The lines of a drawing, binned along x so that a place is tried against those near it.
struct Obstacles {
    bins: Vec<Vec<Stroke>>,
}

impl Obstacles {
    fn of(ops: &[Op], width: i32) -> Obstacles {
        let count = Obstacles::bin(width).saturating_add(1);
        let mut bins = vec![Vec::new(); count];
        for s in stroke::strokes_of(ops) {
            let reach = s.half.saturating_add(2 * U);
            let first = Obstacles::bin(s.a.x.min(s.b.x).saturating_sub(reach));
            let last = Obstacles::bin(s.a.x.max(s.b.x).saturating_add(reach));
            for bin in bins.iter_mut().take(last.saturating_add(1)).skip(first) {
                bin.push(s);
            }
        }
        Obstacles { bins }
    }

    fn bin(x: i32) -> usize {
        usize::try_from(x.max(0).checked_div(BIN).unwrap_or(0)).unwrap_or(0)
    }

    fn meet(&self, room: Rect) -> bool {
        let first = Obstacles::bin(room.x0);
        let last = Obstacles::bin(room.x1);
        let near = self.bins.iter().take(last.saturating_add(1)).skip(first);
        near.flatten().any(|&s| stroke::meets(s, room))
    }
}

/// A name in the column at the right of the plot: of a series with its last value, of a line or
/// of a band.
struct Entry {
    /// Where the plot's part of it ends.
    end: Point,
    line: Rgb8,
    group: usize,
    name: (Set, Rgb8, ItemRef),
    value: Option<(Set, Rgb8, ItemRef)>,
}

/// The most free places weighed for one marked point's name.
const MOST_PLACES: usize = 600;

/// What a marked point's name is weighed against: none of it is wrong to touch, but a name
/// reads worse for each.
struct Surroundings<'a> {
    /// The data lines, segment by segment.
    data: Vec<(Point, Point)>,
    /// The heights of the gridlines, the axis and the reference lines.
    level: Vec<i32>,
    bands: &'a [(i32, i32, ColorRole)],
    /// The other points.
    dots: Vec<Point>,
    own: Point,
    /// In a scatter chart a leader may cross points, and an unnamed one is never far.
    scatter: bool,
}

impl<'a> Surroundings<'a> {
    fn of(
        ops: &[Op],
        bands: &'a [(i32, i32, ColorRole)],
        own: Point,
        scatter: bool,
    ) -> Surroundings<'a> {
        let mut found = Surroundings {
            data: Vec::new(),
            level: Vec::new(),
            bands,
            dots: Vec::new(),
            own,
            scatter,
        };
        for op in ops {
            match &op.kind {
                OpKind::Line { points, width, .. } if *width > U => {
                    for pair in points.windows(2) {
                        if let [a, b] = pair {
                            found.data.push((*a, *b));
                        }
                    }
                }
                OpKind::Rule { from, to, .. } if from.y == to.y => found.level.push(from.y),
                OpKind::Dot { centre, .. } if *centre != own => found.dots.push(*centre),
                OpKind::Line { .. }
                | OpKind::Rect { .. }
                | OpKind::Route { .. }
                | OpKind::Head { .. }
                | OpKind::Polygon { .. }
                | OpKind::Area { .. }
                | OpKind::Glyphs { .. }
                | OpKind::Outline { .. }
                | OpKind::Rule { .. }
                | OpKind::Dot { .. }
                | OpKind::Curve { .. }
                | OpKind::Symbol { .. } => {}
            }
        }
        found
    }

    /// Whether a band's edge runs through `block`.
    fn straddles(bands: &[(i32, i32, ColorRole)], block: Rect) -> bool {
        bands
            .iter()
            .flat_map(|&(top, foot, _)| [top, foot])
            .any(|edge| block.y0 < edge && edge < block.y1)
    }

    /// How much counts against a name at `block` with this leader: most for each line of
    /// data the leader crosses and for a leader lying along a level line, then for a name
    /// nearer to another point than to its own, then for one across a band's edge.
    fn against(&self, block: Rect, lead: Option<(Point, Point)>) -> u32 {
        let mut count = u32::from(Surroundings::straddles(self.bands, block));
        match lead {
            Some((from, to)) => {
                for &line in &self.data {
                    if leaders::cross((from, to), line) {
                        count = count.saturating_add(8);
                    }
                }
                // The fewer points a leader crosses the better, and a name right beside another
                // point reads as that one's.
                for &point in self.dots.iter().filter(|_| self.scatter) {
                    if leaders::on_point((from, to), point, U) {
                        count = count.saturating_add(1);
                    }
                    let room = grown(block, 16 * U);
                    let beside = room.x0 < point.x && point.x < room.x1;
                    if beside && room.y0 < point.y && point.y < room.y1 {
                        count = count.saturating_add(3);
                    }
                }
                let dx = to.x.saturating_sub(from.x).saturating_abs();
                let dy = to.y.saturating_sub(from.y).saturating_abs();
                let flat = dy.saturating_mul(6) < dx;
                let close = |&y: &i32| y.saturating_sub(from.y).saturating_abs() < 10 * U;
                if flat && self.level.iter().any(close) {
                    count = count.saturating_add(8);
                }
            }
            None => {
                let apart = |p: Point| {
                    let past = |v: i32, low: i32, high: i32| {
                        i64::from(low.saturating_sub(v).max(v.saturating_sub(high)).max(0))
                    };
                    let (dx, dy) = (past(p.x, block.x0, block.x1), past(p.y, block.y0, block.y1));
                    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
                };
                let own = apart(self.own);
                if self.dots.iter().any(|&p| apart(p) < own) {
                    count = count.saturating_add(2);
                }
            }
        }
        count
    }
}

/// The name of a line or a band.
struct Level<'a> {
    key: (bool, usize),
    label: &'a Located<String>,
    text: String,
    part: ChartPart,
    color: ColorRole,
}

/// G002 for a label too wide to stand anywhere.
fn too_wide(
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

/// A label where it might stand.
struct Spot<'a> {
    set: &'a Set,
    at: At,
    x: i32,
    y: i32,
}

impl Spot<'_> {
    /// Where the ink would be: as [`Sheet::label`] places it.
    fn ink(&self) -> Rect {
        let origin = origin(self.set, self.at, self.x, self.y);
        let unfitted = self.set.line.unfitted;
        let horizontal = self.set.line.ink;
        Rect {
            x0: origin.x.saturating_add(horizontal.x0),
            y0: origin.y.saturating_add(unfitted.y0),
            x1: origin.x.saturating_add(horizontal.x1),
            y1: origin.y.saturating_add(unfitted.y1),
        }
    }
}

/// Where a label's baseline starts: on whole units, so that the text sits the same at 1x and 2x.
fn origin(set: &Set, at: At, x: i32, y: i32) -> Point {
    let start = match at {
        At::Ink => {
            return Point {
                x: x.saturating_sub(set.line.ink.x0),
                y: whole(y),
            };
        }
        At::Left => x,
        At::Centre => x.saturating_sub(set.width() >> 1),
        At::Right => x.saturating_sub(set.width()),
    };
    Point {
        x: down(start.saturating_add(U >> 1)),
        y: whole(y),
    }
}

fn grown(r: Rect, by: i32) -> Rect {
    Rect {
        x0: r.x0.saturating_sub(by),
        y0: r.y0.saturating_sub(by),
        x1: r.x1.saturating_add(by),
        y1: r.y1.saturating_add(by),
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// How far a mark's label should keep from a line, and its leader stop short of it, on a canvas
/// `width` wide. A mark is tied to its point, so its label is often as near a line as it may be, and an export narrower than the
/// canvas must not bring the two together: rounding takes up to a pixel of the line's place and
/// of the label's, 2.1 units each drawn 400 wide.
fn mark_air(width: i32) -> i32 {
    up(width.div_euclid(400)).saturating_add(2 * U)
}

/// The chart's box: the frame everything is placed in, and around it the room a snap to pixels
/// needs. Text at the frame's edge is exactly as wide as its place, and rounding it to whole
/// pixels moves it by up to one: a pixel is 2.1 units of this canvas when it is drawn 400 wide.
/// The box is not drawn, and the room never reaches past the margin.
fn boxed(frame: Rect, canvas: Rect, margin: Insets) -> Rect {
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
fn box_rect(figure: &Figure, frame: Rect, canvas: Rect, margin: Insets, title_width: i32) -> Rect {
    if figure.chart().is_some() || figure.timeline().is_some() {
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
fn within_box(set: &Set, x: i32, frame: Rect) -> (At, i32) {
    if x.saturating_add(set.width() >> 1) > frame.x1 {
        (At::Right, frame.x1)
    } else if x.saturating_sub(set.width() >> 1) < frame.x0 {
        (At::Left, frame.x0)
    } else {
        (At::Centre, x)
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
    // A formula taller than its line opens the box above and below the words' place in it.
    let ascent = set.line.ascent.saturating_sub(set.line.over);
    let descent = set.line.descent.saturating_sub(set.line.under);
    let leading = style.line_height.saturating_sub(ascent);
    (leading.saturating_sub(descent) >> 1)
        .saturating_add(ascent)
        .saturating_add(set.line.over)
}

/// How high the line box of `set` is.
fn line_box(set: &Set, style: &TextStyle) -> i32 {
    style
        .line_height
        .saturating_add(set.line.over)
        .saturating_add(set.line.under)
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
    /// Places follow the logarithm of a value.
    log: bool,
}

/// An end of a stated range.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    From,
    To,
}

/// Every value the y axis must hold, with what names it in a message: the data, the reference
/// lines, both ends of each band and those of each range at every row.
fn shown(chart: &Chart) -> impl Iterator<Item = (Number, Shown<'_>)> {
    // Of a stack the axis holds each row's sum, which no layer of it is above.
    let stacked = stack::is(chart);
    let sums = stack::totals(chart).enumerate();
    let sums = sums.map(|(row, v)| (v, Shown::Stack(row)));
    let sums = sums.filter(move |_| stacked);
    let data = chart.series.iter().filter(move |_| !stacked).flat_map(|s| {
        let name = s.label.as_ref().unwrap_or(&s.column).value.as_str();
        let rows = s.values.iter().enumerate();
        rows.filter_map(move |(row, v)| Some(((*v)?, Shown::Row(name, row))))
    });
    let lines = chart.lines.iter().map(|l| l.y.value).enumerate();
    let lines = lines.map(|(n, v)| (v, Shown::Line(n)));
    let bands = chart.bands.iter().enumerate().flat_map(|(n, b)| {
        let (low, high) = b.y.value;
        [(low, Shown::Band(n)), (high, Shown::Band(n))]
    });
    let ranges = chart.ranges.iter().flat_map(|r| {
        let rows = r.rows.iter().enumerate();
        rows.filter_map(|(row, ends)| Some((row, (*ends)?)))
            .flat_map(move |(row, (low, high))| {
                let (a, b) = (r.low.value.as_str(), r.high.value.as_str());
                [(low, Shown::Row(a, row)), (high, Shown::Row(b, row))]
            })
    });
    data.chain(sums).chain(lines).chain(bands).chain(ranges)
}

#[derive(Clone, Copy)]
enum Shown<'a> {
    Row(&'a str, usize),
    Stack(usize),
    Line(usize),
    Band(usize),
}

/// The values past one end of the stated range: how many, and the furthest.
struct Past<'a> {
    count: usize,
    value: Number,
    what: Shown<'a>,
}

fn past(chart: &Chart, side: Side) -> Option<Past<'_>> {
    let bound = match side {
        Side::From => chart.y.from.as_ref(),
        Side::To => chart.y.to.as_ref(),
    }?
    .value;
    let mut found: Option<Past<'_>> = None;
    for (value, what) in shown(chart) {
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
            _ => found = Some(Past { count, value, what }),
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
    let what = match past.what {
        Shown::Row(name, row) => format!("{name}, row {}", row.saturating_add(1)),
        Shown::Stack(row) => format!("the stack at row {}", row.saturating_add(1)),
        Shown::Line(n) => format!("lines[{n}]"),
        Shown::Band(n) => format!("bands[{n}]"),
    };
    let (values, are) = if past.count == 1 {
        ("value", "is")
    } else {
        ("values", "are")
    };
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{} {values} of the chart {are} {beyond} {} = {}; the {furthest} is {} ({what}). \
             Every value must be shown: widen `{key}` or remove it.",
            past.count,
            bound.path,
            bound.value.written(bound.value.places()),
            past.value.written(past.value.places()),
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
    let values = || shown(chart).map(|(v, _)| v.parts());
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

/// G014 for the first thing a logarithmic scale has no place for: a value, a reference
/// level, an end of a band or a stated end of the axis that is zero or below.
fn not_positive(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let ends = [&chart.y.from, &chart.y.to].into_iter().flatten();
    let found = shown(chart)
        .find(|(v, _)| v.parts() <= 0)
        .map(|(value, what)| {
            let (path, span) = match what {
                Shown::Row(..) | Shown::Stack(_) => (chart.name.path.as_str(), chart.name.span),
                Shown::Line(n) => chart.lines.get(n).map_or_else(
                    || (chart.name.path.as_str(), chart.name.span),
                    |l| (l.y.path.as_str(), l.y.span),
                ),
                Shown::Band(n) => chart.bands.get(n).map_or_else(
                    || (chart.name.path.as_str(), chart.name.span),
                    |b| (b.y.path.as_str(), b.y.span),
                ),
            };
            let what = match what {
                Shown::Row(name, row) => format!("{name} at {}", scale::moment(&chart.x, row)),
                Shown::Stack(row) => format!("the stack at {}", scale::moment(&chart.x, row)),
                Shown::Line(_) => format!("the reference line {path}"),
                Shown::Band(_) => format!("an end of the band {path}"),
            };
            (value, what, path, span)
        })
        .or_else(|| {
            let end = ends.into_iter().find(|n| n.value.parts() <= 0)?;
            let what = format!("the axis end {}", end.path);
            Some((end.value, what, end.path.as_str(), end.span))
        });
    let (value, what, path, span) = found?;
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{what} is {}, and a log scale has no place for zero or below. Remove it, or use a \
             linear scale.",
            value.written(value.places())
        ),
    );
    diagnostic.subjects.push(figure.subject(None, path, span));
    Some(diagnostic)
}

/// G014 for an x of a logarithmic axis at or below zero.
fn x_not_positive(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let XColumn::Numbers(all) = &chart.x else {
        return None;
    };
    let mut rows = all.iter().enumerate().filter(|_| chart.x_log);
    let (row, value) = rows.find(|(_, v)| v.parts() <= 0)?;
    let named = chart.names.as_ref().and_then(|n| n.get(row));
    let named = named.and_then(Option::as_deref);
    let which = named.map_or_else(
        || format!("in row {}", row.saturating_add(1)),
        |name| format!("at {name}"),
    );
    let column = &chart.x_column;
    let mut diagnostic = Diagnostic::new(
        Code::G014,
        format!(
            "{} {which} is {}, and a log scale has no place for zero or below. Remove the row, \
             or use a linear scale.",
            column.value,
            value.written(value.places())
        ),
    );
    let subject = figure.subject(None, &column.path, column.span);
    diagnostic.subjects.push(subject);
    Some(diagnostic)
}

/// A logarithmic axis: between round numbers, or the stated ends.
fn log_range(chart: &Chart, need: &Need) -> Range {
    let values = || shown(chart).map(|(v, _)| v.parts());
    let (least, greatest) = (values().min().unwrap_or(1), values().max().unwrap_or(1));
    let low = chart.y.from.as_ref().map(|n| n.value.parts());
    // Over a decade or more the axis starts at a power of ten, so that its foot is labelled.
    let low = low.unwrap_or_else(|| {
        if greatest >= least.saturating_mul(10) {
            scale::decade_down(least)
        } else {
            scale::round_down(least)
        }
    });
    let mut high = chart.y.to.as_ref().map(|n| n.value.parts());
    if high.is_none() {
        let mut top = scale::round_up(greatest.max(low.saturating_add(1)));
        for _ in 0..need.higher {
            top = scale::round_up(top.saturating_add(1));
        }
        high = Some(top);
    }
    let high = high.unwrap_or(greatest);
    Range {
        low,
        high,
        ticks: scale::log_ticks(low, high),
        places: 0,
        log: true,
    }
}

/// G015 for bars or an area that would not start at zero: a stated end on the wrong side of it,
/// or a log scale, which has no zero.
fn not_zero(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let from = chart.y.from.as_ref().filter(|n| n.value.parts() > 0);
    let to = chart.y.to.as_ref().filter(|n| n.value.parts() < 0);
    let area = chart.kind == Kind::Area;
    let (message, path, span) = match from.or(to) {
        Some(end) => (
            format!(
                "{} = {} leaves zero out: {}",
                end.path,
                end.value.written(end.value.places()),
                if area {
                    "an area's height is its value, so an area starts at zero. Remove it, or \
                     take `kind` out to draw a line."
                } else {
                    "a bar's length is its value, so bars start at zero. Remove it."
                }
            ),
            &end.path,
            end.span,
        ),
        None if chart.y.log => (
            format!(
                "chart.{}.y: {} at zero and a log scale has none. Use a linear scale, or a line \
                 chart.",
                chart.name.value,
                if area { "an area starts" } else { "bars start" }
            ),
            &chart.name.path,
            chart.name.span,
        ),
        None => return None,
    };
    let mut diagnostic = Diagnostic::new(Code::G015, message);
    diagnostic.subjects.push(figure.subject(None, path, span));
    Some(diagnostic)
}

/// How many steps of a value axis the chart's height has room for, 44 units each.
pub(crate) fn steps_that_fit(chart: &Chart) -> i128 {
    let height = chart.size.as_ref().map_or(SIZE.1, |s| s.value.1);
    i128::from(height.div_euclid(44 * U))
}

/// The range that holds every value, or the stated one when every value is inside it.
fn range(
    figure: &Figure,
    chart: &Chart,
    need: &Need,
    most: i128,
    fit: i128,
) -> Result<Range, Vec<Diagnostic>> {
    let values = || shown(chart).map(|(v, _)| v.parts());
    if chart.y.log
        && let Some(found) = not_positive(figure, chart)
    {
        return Err(vec![found]);
    }
    let (mut low, mut high) = (values().min().unwrap_or(0), values().max().unwrap_or(0));
    if chart.kind == Kind::Area {
        (low, high) = (low.min(0), high.max(0));
    }
    if chart.kind == Kind::Area && low == high {
        high = Number::ONE.parts();
    } else if low == high {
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
    if chart.y.log {
        let range = log_range(chart, need);
        if range.low < range.high {
            return Ok(range);
        }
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
    let step = scale::axis_step(low, high, from.is_some(), to.is_some(), most, fit);
    let below = low.div_euclid(step.max(1)).saturating_mul(step);
    let low = from.unwrap_or(below);
    // A step more where a marked point found no room above it.
    let above = i128::from(need.higher).saturating_mul(step);
    let high = to.unwrap_or_else(|| {
        scale::up(high, step)
            .saturating_mul(step)
            .saturating_add(above)
    });
    Ok(Range {
        low,
        high,
        ticks: scale::multiples(low, high, step),
        places: Number::from_parts(step).map_or(0, Number::places),
        log: false,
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
        kit.palette
            .colors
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
                    Some(name) => no_colour(kit, path, name),
                    None => format!(
                        "{path}: there are {} series colours, all taken; name a `color` for \
                         this series.",
                        HUES.len()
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
/// The colours of a reference line or band.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn role(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    color: Option<&Located<Name>>,
) -> Result<ColorRole, Diagnostic> {
    let name = color.map_or(QUIET, |c| c.value.as_str());
    let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == name);
    found.map(|(_, role)| *role).ok_or_else(|| {
        let (path, span) = color.map_or((chart.name.path.as_str(), chart.span), |c| {
            (c.path.as_str(), c.span)
        });
        let message = no_colour(kit, path, name);
        let mut diagnostic = Diagnostic::new(Code::K003, message);
        diagnostic.subjects.push(figure.subject(None, path, span));
        diagnostic
    })
}

fn no_colour(kit: &Kit, path: &str, name: &str) -> String {
    format!(
        "{path}: the kit has no colour `{name}`{}",
        kit.color_ending(name)
    )
}

/// A series' name as it is written. A column's name is data, so its dollar sign is one.
pub(crate) fn series_name(figure: &Figure, series: &Series) -> Located<String> {
    if let Some(label) = &series.label {
        return label.clone();
    }
    let mut column = series.column.clone();
    if figure.settings.math {
        column.value = literal(&column.value);
    }
    column
}

/// The name of a line or band with `{y}` filled in, outside math only.
pub(crate) fn with_level(figure: &Figure, label: &str, y: &str) -> String {
    if figure.settings.math {
        outside_math(label, |words| words.replace("{y}", y))
    } else {
        label.replace("{y}", y)
    }
}

/// The most decimals any value of a series is written with.
fn places(series: &Series) -> u32 {
    let all = series.values.iter().flatten();
    all.map(|v| v.places()).max().unwrap_or(0)
}

/// A value as a label writes it: with at least `least` decimals and never fewer than it has, so
/// that nothing is rounded, and the unit of the axis.
fn worded(chart: &Chart, value: Number, least: u32) -> String {
    with_unit(chart, styled(value, least.max(value.places())))
}

/// `written`, a number on the y axis, followed by the axis's unit.
fn with_unit(chart: &Chart, written: String) -> String {
    match chart.y.unit.as_ref().map(|u| u.value.as_str()) {
        Some(unit) if unit.starts_with(['%', '\u{b0}']) => format!("{written}{unit}"),
        Some(unit) => format!("{written} {unit}"),
        None => written,
    }
}

/// The x of a row as a label writes it, with the unit of the axis.
pub(crate) fn along_x(chart: &Chart, row: usize) -> String {
    with_x_unit(chart, scale::moment(&chart.x, row))
}

/// `written`, an x, followed by the axis's unit.
fn with_x_unit(chart: &Chart, written: String) -> String {
    match chart.x_unit.as_ref().map(|u| u.value.as_str()) {
        Some(unit) if unit.starts_with(['%', '\u{b0}']) => format!("{written}{unit}"),
        Some(unit) => format!("{written} {unit}"),
        None => written,
    }
}

/// What stands beside a series' name: its last value, with the axis's unit if asked, and where
/// the series ends before the chart's last x, when that value is from.
fn end_value(chart: &Chart, series: &Series, unit: bool) -> Option<String> {
    let rows = series.values.iter().enumerate().rev();
    let (row, value) = rows.filter_map(|(row, v)| Some((row, (*v)?))).next()?;
    let mut written = styled(value, places(series));
    if unit {
        written = with_unit(chart, written);
    }
    if row.saturating_add(1) < series.values.len() {
        written = format!("{written}, {}", along_x(chart, row));
    }
    Some(written)
}

/// A number as a label of a chart writes it.
fn styled(value: Number, places: u32) -> String {
    let mut written = value.written(places);
    scale::group_four(&mut written);
    scale::minus(&written)
}

struct Trace {
    /// The unbroken runs of points.
    runs: Vec<Vec<Point>>,
    color: ColorRole,
    /// The name and the last value, unless the series asks for none.
    end: Option<(Set, Set)>,
}

impl Trace {
    fn last(&self) -> Point {
        self.runs
            .last()
            .and_then(|r| r.last())
            .copied()
            .unwrap_or_default()
    }
}

/// The unbroken runs of a series' points.
fn runs(
    points: &[i128],
    series: &Series,
    place_x: impl Fn(i128) -> i32,
    place_y: impl Fn(i128) -> i32,
) -> Vec<Vec<Point>> {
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
    runs
}

/// Where the names at line ends stand, `NAME_PITCH` apart and within `[low, high]`, in the
/// order of their lines: names that would collide form a group centred on the ends it names,
/// so that no leader leans further than it must and no two cross.
fn spread(ends: &[i32], low: i32, high: i32) -> Vec<i32> {
    let mut order: Vec<usize> = (0..ends.len()).collect();
    order.sort_by_key(|&i| ends.get(i).copied());
    let pitch = i64::from(NAME_PITCH);
    // Each group: how many names, and the sum of the first position each of them asks for.
    let mut groups: Vec<(i64, i64)> = Vec::new();
    let start = |(count, sum): (i64, i64)| {
        let room = i64::from(high).saturating_sub(count.saturating_sub(1).saturating_mul(pitch));
        let mean = sum.checked_div_euclid(count).unwrap_or(0);
        mean.min(room).max(i64::from(low))
    };
    for &i in &order {
        let mut group = (1, ends.get(i).map_or(0, |&y| i64::from(y)));
        while let Some(&above) = groups.last() {
            let foot = start(above).saturating_add(above.0.saturating_mul(pitch));
            if foot <= start(group) {
                break;
            }
            groups.pop();
            let shift = group.0.saturating_mul(above.0).saturating_mul(pitch);
            group = (
                above.0.saturating_add(group.0),
                above.1.saturating_add(group.1).saturating_sub(shift),
            );
        }
        groups.push(group);
    }
    let mut out = vec![0; ends.len()];
    let mut next = order.iter();
    for group in groups {
        let mut y = start(group);
        for _ in 0..group.0 {
            if let Some(slot) = next.next().and_then(|&i| out.get_mut(i)) {
                *slot = i32::try_from(y).unwrap_or(high);
            }
            y = y.saturating_add(pitch);
        }
    }
    out
}

/// The figure's title and the chart's subtitle: where the chart's box starts below them, and
/// how wide they are. For a chart embedded inside a diagram, the figure's title is drawn by the
/// diagram itself and only this chart's subtitle stands at the head of its box.
fn titles(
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
    let standalone = figure.chart().is_some() || figure.timeline().is_some();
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
            ItemRef::Figure,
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
    match chart.kind {
        Kind::Bar => return bar::place(figure, chart, kit, measure),
        Kind::Heatmap | Kind::Waffle => return cells::place(figure, chart, kit, measure),
        Kind::Area => {
            if let Some(found) = not_zero(figure, chart) {
                return Err(vec![found]);
            }
        }
        Kind::Line => {}
        Kind::Scatter => {
            if let Some(found) = x_not_positive(figure, chart) {
                return Err(vec![found]);
            }
        }
    }
    if chart.panels {
        return panels::place(figure, chart, kit, measure);
    }
    let mut need = Need::default();
    loop {
        let (placed, short) = drawn(figure, chart, kit, measure, &need)?;
        if !need.take(&short) {
            return Ok(placed);
        }
    }
}

/// One plot of a chart, as its names are placed in it.
struct Plot<'a> {
    x0: i32,
    x1: i32,
    /// Where a mark's name may stand.
    inner: Rect,
    bands: &'a [(i32, i32, ColorRole)],
    /// Where a span's tint starts or ends inside the plot.
    edges: &'a [i32],
    /// The upper edge of a stack, over which a level's name stands; empty without one.
    stack: &'a [Point],
    /// The width of the canvas, and of the chart's box.
    canvas: i32,
    across: i32,
}

/// A marked point.
struct Marked<'a> {
    n: usize,
    mark: &'a Mark,
    series: &'a Series,
    value: Number,
    at: Point,
    color: Rgb8,
}

/// Places the name of a marked point, and its note; whether it found no place beside its point.
fn name_mark(
    sheet: &mut Sheet<'_>,
    chart: &Chart,
    kit: &Kit,
    plot: &Plot<'_>,
    point: &Marked<'_>,
) -> Result<bool, Vec<Diagnostic>> {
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
    let note = tabular(&kit.typography.text.note);
    let mut strong = tabular(&kit.typography.text.edge);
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
            .then(|| Sheet::leader(at, block, mark_air(plot.canvas)))
            .flatten();
        if lead.is_some_and(|(from, to)| !sheet.may_lead(chart, from, to, group)) {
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
                let moved = lead.and_then(|_| Sheet::leader(at, block, gap));
                let may = moved.is_none_or(|(from, to)| sheet.may_lead(chart, from, to, group));
                (may && surroundings.against(block, moved) <= least.0).then_some((y, moved))
            });
        if let Some(eased) = eased {
            (y, lead) = eased;
        }
    }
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
    Ok(crowded)
}

/// Where the name of a line or band can stand in a plot, at one of the heights `rows`: first at
/// the usual places, then anywhere along.
fn level_place(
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
fn level_rows(band: Option<(i32, i32)>, line: i32) -> Vec<i32> {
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

/// The finished chart: its scene and its drawing.
fn finished(sheet: Sheet<'_>, canvas: Rect, kit: &Kit) -> Result<Placed, Vec<Diagnostic>> {
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let scene = Scene {
        canvas,
        clearance: kit.spacing.clearance,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: stroke::of_scene(&drawing),
        groups: Vec::new(),
    };
    Placed::new(scene, sheet.table, drawing).map_err(|error| {
        vec![Diagnostic::new(
            Code::I001,
            format!("The scene and the drawing of the chart do not fit one another: {error:?}."),
        )]
    })
}

/// One drawing of the chart with the room `need` gives, and what it found no room for.
fn drawn(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
    need: &Need,
) -> Result<(Placed, Short), Vec<Diagnostic>> {
    let mut short = Short::default();
    let one = |d: Diagnostic| vec![d];
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let text = &kit.typography.text;
    let margin = kit.spacing.margin;
    let note = tabular(&text.note);
    let edge = tabular(&text.edge);
    // The approved look: gridlines faint, the line under them all darker, end names bold.
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
    let grid = mix(kit.palette.paper, panel, 55);
    let base = mix(kit.palette.paper, kit.palette.muted, 60);
    let mut strong = edge.clone();
    strong.weight = 700;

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
    let across_chart = up(width);
    let (width, height) = (up(width), up(height));
    let left = margin.left;
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &note,
    )?;
    let hues = colors(figure, chart, kit).map_err(one)?;
    // Points are named in a line of keys right under the subtitle.
    let within = (left, left.saturating_add(width));
    let keys = scatter::keys(&sheet, (figure, chart, kit), (&strong, &note), top, within)?;
    let (box_top, head) = keys.span(top);
    let frame = Rect {
        x0: left,
        y0: box_top,
        x1: left.saturating_add(width),
        // The keys take no height from a plot whose size nobody stated.
        y1: if chart.size.is_none() { head } else { top }.saturating_add(height),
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

    let y = range(figure, chart, need, 6, steps_that_fit(chart))?;
    let axis_places = y.places;
    let points = scale::points(&chart.x);

    // Room to the left for the y labels, to the right for the names, below for the x labels.
    let mut y_labels = Vec::new();
    let mut y_width = 0;
    let mut written: Vec<String> = y
        .ticks
        .iter()
        .map(|&t| {
            let n = Number::from_parts(t);
            n.map_or_else(String::new, |n| {
                n.written(if y.log { n.places() } else { y.places })
            })
        })
        .collect();
    written.iter_mut().for_each(scale::group_four);
    let axis: Vec<String> = written.iter().map(|w| scale::minus(w)).collect();
    let top = y.ticks.len().saturating_sub(1);
    for (n, (&tick, written)) in y.ticks.iter().zip(written).enumerate() {
        let written = scale::minus(&written);
        // A unit is seen at least once: on the topmost label of the axis.
        let written = if n == top {
            with_unit(chart, written)
        } else {
            written
        };
        let mut set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        sheet.stacked(&mut set, &written, &note);
        y_width = y_width.max(set.width());
        y_labels.push((tick, set));
    }
    let mut names = Vec::new();
    let mut end_width = 0;
    let stacked = stack::is(chart);
    for series in &chart.series {
        if !series.end_label || stacked || scatter::is(chart) {
            names.push(None);
            continue;
        }
        let shown = series_name(figure, series);
        let name_set = sheet
            .set(&shown.value, &strong, &shown.path, shown.span)
            .map_err(one)?;
        let written = end_value(chart, series, false).unwrap_or_default();
        // A single number keeps the font's own spacing: only a column of them is evened.
        let value_set = sheet
            .set(&written, &edge, &series.column.path, series.column.span)
            .map_err(one)?;
        let pair = name_set.width().saturating_add(6 * U);
        end_width = end_width.max(pair.saturating_add(value_set.width()));
        names.push(Some((name_set, value_set)));
    }

    // A stack is named in its layers; those with no room there, at the right.
    let mut in_layers = Vec::new();
    let mut beside_layers = Vec::new();
    let layered = chart.series.iter().enumerate();
    for (n, series) in layered.filter(|(_, s)| stacked && s.end_label) {
        let shown = series_name(figure, series);
        let set = sheet
            .set(&shown.value, &strong, &shown.path, shown.span)
            .map_err(one)?;
        if need.layers.contains(&n) {
            end_width = end_width.max(set.width());
            beside_layers.push((n, set));
        } else {
            in_layers.push((n, set));
        }
    }

    // The names of the lines and bands, and those of them that stand outside the plot.
    let mut levels_named = Vec::new();
    for (n, level) in chart.lines.iter().enumerate() {
        let Some(label) = &level.label else { continue };
        let value = worded(chart, level.y.value, axis_places);
        levels_named.push(Level {
            key: (false, n),
            label,
            text: with_level(figure, &label.value, &value),
            part: ChartPart::Line(n),
            color: role(figure, chart, kit, level.color.as_ref()).map_err(one)?,
        });
    }
    for (n, band) in chart.bands.iter().enumerate() {
        let Some(label) = &band.label else { continue };
        let (low, high) = band.y.value;
        let low = styled(low, axis_places.max(low.places()));
        let range = format!("{low} to {}", worded(chart, high, axis_places));
        levels_named.push(Level {
            key: (true, n),
            label,
            text: with_level(figure, &label.value, &range),
            part: ChartPart::Band(n),
            color: role(figure, chart, kit, band.color.as_ref()).map_err(one)?,
        });
    }
    // Ranges between columns are numbered after the bands among names, and after the spans too
    // among the chart's parts.
    let first_range = chart.bands.len();
    for (n, range) in chart.ranges.iter().enumerate() {
        let Some(label) = &range.label else { continue };
        let part = first_range.saturating_add(chart.spans.len());
        levels_named.push(Level {
            key: (true, first_range.saturating_add(n)),
            label,
            text: label.value.clone(),
            part: ChartPart::Band(part.saturating_add(n)),
            color: role(figure, chart, kit, range.color.as_ref()).map_err(one)?,
        });
    }
    let (outside, inside): (Vec<_>, Vec<_>) = levels_named
        .into_iter()
        .partition(|l| need.outside.contains(&l.key));
    let mut outside_sets = Vec::new();
    for level in outside {
        let set = sheet
            .set(&level.text, &strong, &level.label.path, level.label.span)
            .map_err(one)?;
        if set.width() > across_chart >> 1 {
            let at = level.label;
            let found = too_wide(
                figure,
                (&at.path, at.span),
                set.width(),
                across_chart,
                false,
            );
            return Err(vec![found]);
        }
        end_width = end_width.max(set.width());
        outside_sets.push((level, set));
    }
    if end_width > across_chart >> 1 {
        let at = &chart.name;
        let found = too_wide(
            figure,
            (&at.path, chart.span),
            end_width,
            across_chart,
            true,
        );
        return Err(vec![found]);
    }

    let mut plot_top = head.saturating_add(8 * U);
    if let Some(title) = &chart.y.title {
        let set = sheet
            .set(&title.value, &note, &title.path, title.span)
            .map_err(one)?;
        let line = baseline(&set, &note);
        let deep = line_box(&set, &note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        let parent = Some(0);
        sheet.label(
            set,
            At::Left,
            frame.x0,
            head.saturating_add(line),
            kit.palette.muted,
            parent,
            what,
        );
        plot_top = plot_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    // Gridlines are centred on the half unit, so that at 1x one fills one pixel.
    let after = frame.x0.saturating_add(y_width).saturating_add(11 * U - 1);
    let x0 = down(after).saturating_add(U >> 1);
    let entries = if stacked {
        beside_layers.len()
    } else {
        names.iter().flatten().count()
    };
    let gap = if entries.saturating_add(outside_sets.len()) > 1 {
        GAP_FAN
    } else {
        GAP_ONE
    };
    // With no names the plot takes the box, less a dot's radius.
    let beside = if end_width > 0 {
        end_width.saturating_add(gap)
    } else {
        6 * U
    };
    let before = frame.x1.saturating_sub(beside);
    let x1 = down(before).saturating_add(U >> 1);
    let room = x1.saturating_sub(x0).max(U);
    let mut widest = if points.len() > 1 { 72 * U } else { U };
    // The last label carries the x axis's unit, so ticks stand further apart for a long one.
    if chart.x_unit.is_some() {
        let written = along_x(chart, chart.x.len().saturating_sub(1));
        let set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        let need = set.width().saturating_add(set.width() >> 1);
        widest = widest.max(need.saturating_add(8 * U));
    }
    let most = usize::try_from(room.checked_div(widest.max(U)).unwrap_or(1))
        .unwrap_or(1)
        .saturating_add(1);
    // The names of spans stand in rows over the plot.
    let span_names = span::names(&sheet, figure, chart, kit, &strong)?;
    let axis_x = scatter::Axis::of(chart, &points, most);
    let place_x = |v: i128| axis_x.place(v, (x0, x1));
    let middle = |n: usize| {
        let ends = chart.spans.get(n).map(|s| s.x.value);
        let (from, to) = ends.unwrap_or((axis_x.low, axis_x.low));
        place_x(from).saturating_add(place_x(to)) >> 1
    };
    let (span_places, span_rows) = span::rows(figure, chart, &span_names, middle, (x0, x1))?;
    let header = match i32::try_from(span_rows).unwrap_or(0) {
        0 => 0,
        rows => rows
            .saturating_mul(span::row_height(&span_names, &strong))
            .saturating_add(4 * U),
    };
    plot_top = plot_top.saturating_add(header);
    let ticks: &[Tick] = &axis_x.ticks;
    let periods = ticks.iter().any(|t| t.period.is_some());
    // The title of the x axis stands under its labels.
    let titled = match &chart.x_title {
        Some(title) => Some(
            sheet
                .set(&title.value, &note, &title.path, title.span)
                .map_err(one)?,
        ),
        None => None,
    };
    let under = titled
        .as_ref()
        .map_or(0, |set| up(line_box(set, &note)).saturating_add(4 * U));
    let below = if periods { 46 * U } else { 28 * U };
    let below = below.saturating_add(under);
    let bottom = down(frame.y1.saturating_sub(below)).saturating_add(U >> 1);
    // A height of a whole number of units to each step puts every tick on a gridline exactly.
    let steps = i32::try_from(y.ticks.len().saturating_sub(1))
        .unwrap_or(1)
        .max(1);
    let tall = down(bottom.saturating_sub(plot_top)).max(U);
    let each = tall.div_euclid(U).checked_div(steps).unwrap_or(1).max(1);
    // The steps of a log axis are not all of one size.
    let tall = if y.log {
        tall
    } else {
        each.saturating_mul(steps).saturating_mul(U)
    };
    let y0 = bottom.saturating_sub(tall);
    let measured = |v: i128| if y.log { scale::log(v) } else { v };
    let (low, high) = (measured(y.low), measured(y.high));
    let place_y = |v: i128| {
        scale::along(measured(v), low, high, tall).map_or(bottom, |d| bottom.saturating_sub(d))
    };

    // Spans lie under everything, then bands.
    // Where a span's tint starts or ends inside the plot: a name reads better on one side.
    let mut edges = Vec::new();
    for (span, fill) in chart.spans.iter().zip(span::tints(figure, chart, kit)?) {
        let (from, to) = span.x.value;
        let (near, far) = (place_x(from), place_x(to));
        edges.extend([near, far].into_iter().filter(|&x| x0 < x && x < x1));
        let corner = |x: i32, y: i32| Point { x, y };
        sheet.draw(OpKind::Polygon {
            points: vec![
                corner(near, y0),
                corner(far, y0),
                corner(far, bottom),
                corner(near, bottom),
            ],
            fill,
        });
    }
    span::label(
        &mut sheet,
        chart,
        span_names,
        &span_places,
        y0.saturating_sub(header),
        &strong,
        |set| baseline(set, &strong),
    );
    let mut bands = Vec::new();
    for band in &chart.bands {
        let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let (low, high) = band.y.value;
        let (top, foot) = (place_y(high.parts()), place_y(low.parts()));
        let corner = |x: i32, y: i32| Point { x, y };
        sheet.draw(OpKind::Polygon {
            points: vec![
                corner(x0, top),
                corner(x1, top),
                corner(x1, foot),
                corner(x0, foot),
            ],
            fill: mix(kit.palette.paper, color.line, 14),
        });
        bands.push((top, foot, color));
    }

    let mut ranges = Vec::new();
    let mut painted = Vec::new();
    for (n, asked) in chart.ranges.iter().enumerate() {
        let color = role(figure, chart, kit, asked.color.as_ref()).map_err(one)?;
        let runs = range::runs(&points, asked, place_x, place_y);
        let at = first_range.saturating_add(chart.spans.len());
        let group = band_group(chart, at.saturating_add(n));
        let (step, steps) = range::step(&chart.ranges, n);
        let fills = range::tints(kit.palette.paper, color, steps);
        let fill = fills.get(step).copied().unwrap_or(kit.palette.paper);
        let ops: Vec<Op> = runs
            .iter()
            .map(|run| run.op(fill, color.line, group, step))
            .collect();
        painted.push((step, ops));
        ranges.push((runs, group));
    }
    // Of ranges inside one another the widest is painted first.
    painted.sort_by_key(|&(step, _)| step);
    sheet.ops.extend(painted.into_iter().flat_map(|p| p.1));
    // The runs of the ranges that range `n` holds.
    let held_by = |n: usize| -> Vec<&range::Run> {
        let inner = ranges.iter().enumerate();
        inner
            .filter(|(m, _)| range::holders(&chart.ranges, *m).any(|h| h == n))
            .flat_map(|(_, (runs, _))| runs)
            .collect()
    };

    // An area lies under the gridlines, so that its values can be read off them. A stack is
    // solid, and they stop at it.
    let layers = if stacked {
        stack::layers(&points, chart, place_x, place_y)
    } else {
        Vec::new()
    };
    for ((n, layer), hue) in layers.iter().enumerate().zip(&hues) {
        sheet
            .ops
            .push(layer.op(hue.solid, hue.line, series_group(n), 0));
    }
    if chart.kind == Kind::Area && !stacked {
        for ((n, series), hue) in chart.series.iter().enumerate().zip(&hues) {
            let fill = area::tint(kit, hue);
            for run in runs(&points, series, place_x, place_y) {
                sheet
                    .ops
                    .extend(area::under(&run, place_y(0), fill, series_group(n)));
            }
        }
    }
    // The dark line is the foot of an area, zero, and of any other chart the lowest.
    let foot = if chart.kind == Kind::Area {
        place_y(0)
    } else {
        bottom
    };

    if y.log && !y.ticks.contains(&y.low) {
        sheet.rule((x0, bottom), (x1, bottom), base);
    }
    for (n, (tick, set)) in y_labels.into_iter().enumerate() {
        let mut at = place_y(tick);
        // A gridline on a half unit fills one pixel; the data keeps its exact place.
        if y.log && at != bottom {
            at = down(at).saturating_add(U >> 1);
        }
        let color = if at == foot { base } else { grid };
        match layers.last() {
            Some(top) if at != foot => {
                for (from, to) in stack::open(&top.upper, at, (x0, x1)) {
                    sheet.rule((from, at), (to, at), color);
                }
            }
            _ => sheet.rule((x0, at), (x1, at), color),
        }
        let what = ItemRef::Chart(name.clone(), ChartPart::YTick(n));
        let y = at.saturating_add(set.line.unfitted.y0.saturating_abs() >> 1);
        let right = x0.saturating_sub(10 * U);
        sheet.label(set, At::Right, right, y, kit.palette.muted, Some(0), what);
    }
    if let Some(set) = titled {
        let middle = x0.saturating_add(x1) >> 1;
        let top = frame.y1.saturating_sub(under).saturating_add(2 * U);
        let y = top.saturating_add(baseline(&set, &note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
        sheet.label(set, At::Centre, middle, y, kit.palette.muted, Some(0), what);
    }
    for (n, tick) in ticks.iter().enumerate() {
        let at = place_x(tick.at);
        let at = down(at).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(5 * U)), base);
        // A unit is seen at least once: on the last label of the axis.
        let written = if n.saturating_add(1) == ticks.len() {
            with_x_unit(chart, tick.label.clone())
        } else {
            tick.label.clone()
        };
        let set = sheet
            .set(&written, &note, &chart.name.path, chart.span)
            .map_err(one)?;
        let what = ItemRef::Chart(name.clone(), ChartPart::XTick(n));
        let y = bottom.saturating_add(22 * U);
        // A label that would leave the box ends at its edge.
        let (side, x) = within_box(&set, at, frame);
        sheet.label(set, side, x, y, kit.palette.muted, Some(0), what);
        if let Some(period) = &tick.period {
            let set = sheet
                .set(period, &strong, &chart.name.path, chart.span)
                .map_err(one)?;
            let what = ItemRef::Chart(name.clone(), ChartPart::XPeriod(n));
            let y = bottom.saturating_add(40 * U);
            let (side, x) = within_box(&set, at, frame);
            sheet.label(set, side, x, y, kit.palette.ink, Some(0), what);
        }
    }

    for &at in &axis_x.minor {
        let at = down(place_x(at)).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(3 * U)), base);
    }
    keys.draw(&mut sheet, chart, &hues);

    let layer_hues = hues.clone();
    let traces: Vec<Trace> = chart
        .series
        .iter()
        .zip(hues)
        .zip(names)
        // A layer of a stack is its fill alone, and points are joined by nothing.
        .filter(|_| !stacked && !scatter::is(chart))
        .map(|((series, color), end)| {
            let runs = runs(&points, series, place_x, place_y);
            Trace { runs, color, end }
        })
        .collect();

    let mut levels = Vec::new();
    for (n, level) in chart.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let y = place_y(level.y.value.parts());
        if stacked {
            // Any hue may be under it: paper on both sides keeps it apart from all of them.
            sheet.part(OpKind::Rule {
                from: Point { x: x0, y },
                to: Point { x: x1, y },
                width: 2 * LEVEL,
                color: kit.palette.paper,
                group: level_group(chart, n),
                dash: None,
            });
        }
        sheet.draw(OpKind::Rule {
            from: Point { x: x0, y },
            to: Point { x: x1, y },
            width: LEVEL,
            color: color.line,
            group: level_group(chart, n),
            dash: Some(LEVEL_DASH),
        });
        levels.push((y, color));
    }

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
    let look = scatter::is(chart).then(|| {
        let colors = (layer_hues.as_slice(), kit.palette.ink, kit.palette.paper);
        let places = (&place_x, &place_y, bottom);
        scatter::cloud(&mut sheet, chart, &points, places, colors)
    });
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
    // End dots, all of one size: small enough that the closest two stay apart. Ends closer
    // than the smallest dots are one place, and neither is marked.
    let ends: Vec<Point> = traces.iter().map(Trace::last).collect();
    let line_ends = ends.clone();
    let apart = |n: usize, m: usize| {
        let (a, b) = (ends.get(n)?, ends.get(m)?);
        let (dx, dy) = (a.x.saturating_sub(b.x), a.y.saturating_sub(b.y));
        Some(dx.saturating_abs().max(dy.saturating_abs()))
    };
    let others = |n: usize| {
        let count = ends.len();
        (0..count)
            .filter(move |&m| m != n)
            .filter_map(move |m| apart(n, m))
    };
    let closest = (0..ends.len())
        .flat_map(others)
        .filter(|&d| d >= 2 * LEAST_DOT)
        .min();
    let radius = closest.map_or(END_DOT, |d| (d >> 1).min(END_DOT));
    for (n, (trace, end)) in traces.iter().zip(&ends).enumerate() {
        if trace.end.is_some() && others(n).all(|d| d >= 2 * LEAST_DOT) {
            sheet.draw(OpKind::Dot {
                centre: *end,
                radius,
                color: trace.color.line,
                group: series_group(n),
            });
        }
    }
    // A series that stops short is named beside its last point where there is room; the others,
    // and those with none, in a column at the right, with the lines and bands that stand there.
    let area = Rect {
        x0,
        y0: frame.y0,
        x1: frame.x1,
        y1: bottom.saturating_sub(2 * U),
    };
    let clearance = kit.spacing.clearance;
    let mut entries = Vec::new();
    let lines = Obstacles::of(&sheet.ops, canvas.x1);
    for (n, (trace, end)) in traces.into_iter().zip(ends).enumerate() {
        let Some((shown, value)) = trace.end else {
            continue;
        };
        let what = |part| ItemRef::Chart(name.clone(), part);
        if x1.saturating_sub(end.x) > SHORT {
            let wide = shown
                .width()
                .saturating_add(6 * U)
                .saturating_add(value.width());
            let level = end
                .y
                .saturating_add(value.line.unfitted.y0.saturating_abs() >> 1);
            let middle = end.x.saturating_sub(wide >> 1);
            let choices = [
                (end.x.saturating_add(10 * U), level),
                (middle, end.y.saturating_sub(10 * U)),
                (middle, end.y.saturating_add(20 * U)),
                (end.x.saturating_sub(wide.saturating_add(10 * U)), level),
            ];
            let after = |x: i32| x.saturating_add(shown.width()).saturating_add(6 * U);
            let found = choices.iter().copied().find(|&(x, y)| {
                let spot = |set, x| Spot {
                    set,
                    at: At::Left,
                    x,
                    y,
                };
                let pair = [spot(&shown, x), spot(&value, after(x))];
                sheet.free(&lines, &pair, area, clearance)
            });
            if let Some((x, y)) = found {
                let second = after(x);
                let part = what(ChartPart::SeriesName(n));
                sheet.label(shown, At::Left, x, y, trace.color.text, Some(0), part);
                let part = what(ChartPart::SeriesValue(n));
                sheet.label(value, At::Left, second, y, kit.palette.muted, Some(0), part);
                continue;
            }
        }
        entries.push(Entry {
            end,
            line: trace.color.line,
            group: series_group(n),
            name: (shown, trace.color.text, what(ChartPart::SeriesName(n))),
            value: Some((value, kit.palette.muted, what(ChartPart::SeriesValue(n)))),
        });
    }
    for (n, set) in beside_layers {
        let (Some(layer), Some(hue)) = (layers.get(n), layer_hues.get(n)) else {
            continue;
        };
        let part = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        entries.push(Entry {
            end: layer.end().unwrap_or_default(),
            line: hue.solid,
            group: series_group(n),
            name: (set, hue.text, part),
            value: None,
        });
    }
    for (level, set) in outside_sets {
        let (band, n) = level.key;
        let past = n.checked_sub(first_range).filter(|_| band);
        let ended = past.and_then(|n| {
            let (runs, group) = ranges.get(n)?;
            // A range by itself is pointed at in its middle.
            let one = held_by(n).is_empty() && chart.ranges.get(n)?.inside.is_none();
            let end = runs.last()?.end()?;
            let at_end = line_ends
                .iter()
                .filter(|p| !one && p.x == end.x)
                .map(|p| p.y);
            let crossed: Vec<i32> = at_end.collect();
            Some((runs.last()?.open_end(&held_by(n), &crossed)?, *group))
        });
        let (y, group) = if let Some((end, group)) = ended {
            (end.y, group)
        } else if band {
            let middle = bands
                .get(n)
                .map_or(y0, |&(top, foot, _)| top.saturating_add(foot) >> 1);
            (middle, band_group(chart, n))
        } else {
            let at = levels.get(n).map_or(y0, |&(y, _)| y);
            (at, level_group(chart, n))
        };
        let part = ItemRef::Chart(name.clone(), level.part);
        entries.push(Entry {
            end: Point {
                x: ended.map_or(x1, |(end, _)| end.x),
                y,
            },
            line: level.color.line,
            group,
            name: (set, level.color.text, part),
            value: None,
        });
    }
    let rows: Vec<i32> = entries.iter().map(|e| e.end.y).collect();
    let at = spread(&rows, y0, bottom);
    let x = x1.saturating_add(gap).saturating_sub(U);
    for (entry, &y) in entries.iter().zip(&at) {
        // A leader, where the name has left the end of its line.
        let end = entry.end;
        if y.saturating_sub(end.y).saturating_abs() > 3 * U || x1.saturating_sub(end.x) > U {
            let from = Point {
                x: end.x.saturating_add(5 * U),
                y: end.y,
            };
            let bend = Point {
                x: x1.saturating_add(7 * U),
                y: end.y,
            };
            let to = Point {
                x: x.saturating_sub(3 * U),
                y,
            };
            sheet.draw(OpKind::Line {
                points: vec![from, bend, to],
                width: U,
                color: entry.line,
                group: entry.group,
            });
        }
    }
    for (entry, y) in entries.into_iter().zip(at) {
        let (shown, color, what) = entry.name;
        let size = entry.value.as_ref().map_or(&shown, |v| &v.0);
        let baseline = y.saturating_add(size.line.unfitted.y0.saturating_abs() >> 1);
        let after = x.saturating_add(shown.width()).saturating_add(6 * U);
        sheet.label(shown, At::Left, x, baseline, color, Some(0), what);
        if let Some((value, color, what)) = entry.value {
            sheet.label(value, At::Left, after, baseline, color, Some(0), what);
        }
    }

    // Marked points are tied to a place, so they are placed first.
    let inner = Rect {
        x0: x0.saturating_add(2 * U),
        x1: x1.saturating_sub(2 * U),
        ..area
    };
    let hues = colors(figure, chart, kit).map_err(one)?;
    let marked = |mark: &Mark| {
        let series = chart.series.get(mark.series)?;
        let value = series.values.get(mark.row).copied().flatten()?;
        let at = Point {
            x: place_x(*points.get(mark.row)?),
            y: place_y(value.parts()),
        };
        Some((series, value, at))
    };
    // Every marked point first, so that no name or leader is put where another point will be.
    for (n, mark) in chart.marks.iter().enumerate() {
        if let Some((_, _, centre)) = marked(mark) {
            if let Some(look) = look {
                let color = hues.get(mark.series).map_or(kit.palette.ink, |c| c.line);
                let group = mark_group(chart, n);
                let colors = (color, kit.palette.paper);
                look.marked().point(&mut sheet, centre, group, colors);
                continue;
            }
            sheet.draw(OpKind::Dot {
                centre,
                radius: END_DOT,
                color: hues.get(mark.series).map_or(kit.palette.ink, |c| c.line),
                group: mark_group(chart, n),
            });
        }
    }
    let plot = Plot {
        x0,
        x1,
        inner,
        bands: &bands,
        edges: &edges,
        stack: layers.last().map_or(&[], |l| l.upper.as_slice()),
        canvas: canvas.x1,
        across: across_chart,
    };
    for (n, mark) in chart.marks.iter().enumerate() {
        let Some((series, value, at)) = marked(mark) else {
            continue;
        };
        let color = hues.get(mark.series).map_or(kit.palette.ink, |c| c.line);
        let point = Marked {
            n,
            mark,
            series,
            value,
            at,
            color,
        };
        let crowded = name_mark(&mut sheet, chart, kit, &plot, &point)?;
        // A point at the top with no room beside it is given more above.
        if crowded && chart.y.to.is_none() && at.y < y0.saturating_add(60 * U) {
            short.higher = true;
        }
    }

    // The names of a stack's layers, in the paper's colour, which the solid tones are made for.
    let lines = Obstacles::of(&sheet.ops, canvas.x1);
    for (n, set) in in_layers {
        let Some(layer) = layers.get(n) else { continue };
        let whole = Rect {
            x0,
            x1,
            y0,
            y1: bottom,
        };
        let found = stack::name_place(&sheet, &lines, &set, layer, whole, clearance);
        let Some((x, y)) = found else {
            short.layers.push(n);
            continue;
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::SeriesName(n));
        let fill = layer_hues
            .get(n)
            .map_or(kit.palette.neutral.solid, |color| color.solid);
        let text_color =
            tympan_model::contrast::solid_ink(kit.palette.paper, kit.palette.ink, fill);
        sheet.label(set, At::Left, x, y, text_color, Some(0), what);
    }

    // A level's name is along its line, a band's at an edge of its tint: first at the usual
    // places, then anywhere along, and where neither is clear, outside at the right.
    let lines = Obstacles::of(&sheet.ops, canvas.x1);
    let (between, inside): (Vec<_>, Vec<_>) = inside
        .into_iter()
        .partition(|l| l.key.0 && l.key.1 >= first_range);
    for level in inside {
        let (band, n) = level.key;
        let rows = if band {
            let Some(&(top, foot, _)) = bands.get(n) else {
                continue;
            };
            vec![
                top.saturating_sub(9 * U),
                top.saturating_add(18 * U),
                foot.saturating_add(20 * U),
                foot.saturating_sub(9 * U),
            ]
        } else {
            let Some(&(y, _)) = levels.get(n) else {
                continue;
            };
            vec![y.saturating_sub(9 * U), y.saturating_add(20 * U)]
        };
        let set = sheet
            .set(&level.text, &strong, &level.label.path, level.label.span)
            .map_err(one)?;
        let first = rows.first().copied().unwrap_or(y0);
        let found = level_place(
            &sheet,
            &lines,
            &set,
            &rows,
            &plot,
            (clearance, mark_air(plot.canvas)),
        )
        .or_else(|| level_place(&sheet, &lines, &set, &rows, &plot, (clearance, EASE)));
        if found.is_none() {
            short.outside.push(level.key);
        }
        let (side, x, y) = found.unwrap_or((At::Left, x0.saturating_add(8 * U), first));
        let what = ItemRef::Chart(name.clone(), level.part);
        sheet.label(set, side, x, y, level.color.text, Some(0), what);
    }

    // A range's name is inside it, where the gridlines give way to it, or else at the right.
    for level in between {
        let n = level.key.1.saturating_sub(first_range);
        let Some((runs, _)) = ranges.get(n) else {
            continue;
        };
        let set = sheet
            .set(&level.text, &strong, &level.label.path, level.label.span)
            .map_err(one)?;
        let kept: Vec<Op> = sheet
            .ops
            .iter()
            .filter(|op| !range::is_grid(op, bottom))
            .cloned()
            .collect();
        let lines = Obstacles::of(&kept, canvas.x1);
        let area = Rect {
            x0,
            x1,
            ..plot.inner
        };
        let early = |r: &range::Run| r.end().is_some_and(|e| x1.saturating_sub(e.x) > SHORT);
        let within = (runs.as_slice(), &*held_by(n));
        let found =
            range::name_place(&sheet, &lines, &set, within, area, clearance).or_else(|| {
                runs.last().filter(|r| early(r))?;
                let others = ranges.iter().enumerate().filter(|(m, _)| *m != n);
                let others: Vec<&range::Run> = others.flat_map(|(_, (runs, _))| runs).collect();
                range::beside(&sheet, &lines, &set, (runs, &others), area, clearance)
            });
        let Some((x, y)) = found else {
            short.outside.push(level.key);
            continue;
        };
        let what = ItemRef::Chart(name.clone(), level.part);
        sheet.label(set, At::Left, x, y, level.color.text, Some(0), what);
        range::give_way(&mut sheet, bottom, mark_air(canvas.x1));
    }

    if y.log {
        let heights: Vec<i32> = scale::log_minor(y.low, y.high, &y.ticks)
            .into_iter()
            .map(|v| down(place_y(v)).saturating_add(U >> 1))
            .collect();
        let light = mix(kit.palette.paper, panel, 30);
        sheet.between((x0, x1), &heights, light, mark_air(canvas.x1));
    }

    let placed = finished(sheet, canvas, kit)?;
    Ok((placed.with_axis(axis), short))
}

#[cfg(test)]
mod tests {
    use tympan_model::chart::Number;

    use super::styled;

    #[test]
    fn a_number_of_four_digits_or_more_has_its_separators() {
        let written = |n: &str| styled(Number::parse(n).unwrap(), 0);
        assert_eq!(written("7742"), "7,742");
        assert_eq!(written("10250"), "10,250");
        assert_eq!(written("-7742"), "\u{2212}7,742");
        assert_eq!(written("900"), "900");
    }
}
