//! What is being built: the items, their table and the drawing, and how a label is set and
//! placed on it.

pub(super) mod obstacles;

use tympan_kernel::{Item, Role, Scene};
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ItemRef, ItemTable};
use tympan_model::kit::{Kit, Rgb8, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::span::Span;
use tympan_model::text::{Line, Measure, capitals, whole};

use crate::leaders;
use crate::place::geometry::{EASE, U, down, grown, overlap};
use crate::place::groups::GRID;
use crate::place::scatter;
use crate::place::sheet::obstacles::Obstacles;
use crate::stroke;
use crate::stroke::Stroke;

/// A shaped label, its baseline's start not yet chosen.
pub(super) struct Set {
    pub(super) line: Line,
    /// The height of its style's capitals: what text that stands side by side is centred and
    /// spaced by, so that a descender or a comma moves no baseline.
    pub(super) cap: i32,
}

impl Set {
    pub(super) fn width(&self) -> i32 {
        self.line.advance
    }
}

/// What is being built.
pub(super) struct Sheet<'a> {
    pub(super) figure: &'a Figure,
    pub(super) measure: &'a dyn Measure,
    pub(super) items: Vec<Item>,
    pub(super) table: ItemTable,
    pub(super) ops: Vec<Op>,
}

/// The `label_offset` of a chart's label.
pub(super) fn moved(figure: &Figure, what: &ItemRef) -> Option<Point> {
    let ItemRef::Chart(name, part) = what else {
        return None;
    };
    figure.chart_named(name)?.label_offset(*part)
}

/// Where a label stands against its `x`.
#[derive(Clone, Copy)]
pub(super) enum At {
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
    pub(super) fn set(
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
    pub(super) fn set_lines(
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
    pub(super) fn stacked(&self, set: &mut Set, text: &str, style: &TextStyle) {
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
    pub(super) fn label(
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
    pub(super) fn free(
        &self,
        lines: &Obstacles,
        texts: &[Spot<'_>],
        area: Rect,
        clearance: i32,
    ) -> bool {
        self.free_by(lines, texts, area, (clearance, EASE))
    }

    /// [`Sheet::free`], keeping `ease` from the lines.
    pub(super) fn free_by(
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
    pub(super) fn leader(point: Point, block: Rect, gap: i32) -> Option<(Point, Point)> {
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
    pub(super) fn may_lead(&self, chart: &Chart, from: Point, to: Point, group: usize) -> bool {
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

    pub(super) fn draw(&mut self, kind: OpKind) {
        // Every line and point belongs to the chart's box, item 0.
        self.ops.push(Op {
            item: 0,
            parts: false,
            kind,
        });
    }

    /// Draws paper that parts what is under it from what is drawn next.
    pub(super) fn part(&mut self, kind: OpKind) {
        self.ops.push(Op {
            item: 0,
            parts: true,
            kind,
        });
    }

    /// Light lines at `heights`, under everything else and broken where a label stands. They
    /// only show how a log scale is spaced, so they are drawn last and give the labels way.
    pub(super) fn between(&mut self, x: (i32, i32), heights: &[i32], color: Rgb8, air: i32) {
        let between = self.broken(x, heights, color, air);
        let first = self
            .ops
            .iter()
            .position(|op| matches!(op.kind, OpKind::Rule { group, .. } if group == GRID));
        let first = first.unwrap_or(0);
        self.ops.splice(first..first, between);
    }

    /// The stretches of `from..to` that no label stands in, `taken` being their spans.
    pub(super) fn open(from: i32, to: i32, mut taken: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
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
    pub(super) fn broken(
        &mut self,
        (x0, x1): (i32, i32),
        heights: &[i32],
        color: Rgb8,
        air: i32,
    ) -> Vec<Op> {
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
    pub(super) fn upright(&mut self, (y0, y1): (i32, i32), x: i32, color: Rgb8) -> Vec<Op> {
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

    pub(super) fn rule(&mut self, from: (i32, i32), to: (i32, i32), color: Rgb8) {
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

/// A label where it might stand.
pub(super) struct Spot<'a> {
    pub(super) set: &'a Set,
    pub(super) at: At,
    pub(super) x: i32,
    pub(super) y: i32,
}

impl Spot<'_> {
    /// Where the ink would be: as [`Sheet::label`] places it.
    pub(super) fn ink(&self) -> Rect {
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
pub(super) fn origin(set: &Set, at: At, x: i32, y: i32) -> Point {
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

/// The finished chart: its scene and its drawing.
pub(super) fn finished(
    sheet: Sheet<'_>,
    canvas: Rect,
    kit: &Kit,
) -> Result<Placed, Vec<Diagnostic>> {
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.paper,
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
