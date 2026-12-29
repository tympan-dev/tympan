//! The drawing plan of a figure that passed ([plan RFC]), read off what was placed. Nothing is
//! measured or decided here: every number is one the checker judged or the export paints.
//!
//! The entries of the drawing are taken in their order, and each becomes a step or a part of
//! one. An entry that has no place in a plan refuses the whole of it, by name.
//!
//! [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md

use std::collections::BTreeMap;

use tympan_export::{artwork_on, hex_color, outline_data};
use tympan_kernel::{INK_GAP, Item, Rect, Role};
use tympan_kit::font_digest;
use tympan_model::border::Broken;
use tympan_model::diag::{Bounds, Code, Diagnostic, KitInfo, Units};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{Align, BoxDecl, EdgeColor, Figure, Heading};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::head::HeadKind;
use tympan_model::id::{ItemRef, KeyPart, Name, RowPart};
use tympan_model::kit::{ColorRole, Kit, Rgb8, Stroke};
use tympan_model::outline::BoxShape;
use tympan_model::placed::Placed;
use tympan_model::plan::{
    Allowed, At, Border, ChartStep, Checked, Crossing, End, Frame, Halves, Head, Line, MustKnow,
    OnLine, Paper, Pen, Picture, Place, Plan, SCHEMA, Share, Shared, Step, Table, TableHead,
    TableRow, Text, TextLine, Type, Within, Words,
};
use tympan_model::span::Located;
use tympan_model::table::TableLine;
use tympan_model::text::{Line as Shaped, Part};
use tympan_text::{Fonts, family};

use crate::changes::crossed;

/// Ink and room are given to an eighth of a unit.
const GRAIN: i32 = 128;

/// The entries of `type` for the words of a table, which a kit sizes under `[table]`. No role of
/// text a kit names has a dot in it.
const TABLE_HEAD: &str = "table.head";
const TABLE_NAME: &str = "table.name";
const TABLE_TYPE: &str = "table.type";
const TABLE_KEY: &str = "table.key";

/// The plan of a figure without an error.
///
/// # Errors
///
/// X004, naming what the figure holds that has no plan.
pub(crate) fn build(
    figure: &Figure,
    kit: &Kit,
    placed: &Placed,
    fonts: &Fonts,
    version: &str,
) -> Result<Plan, Box<Diagnostic>> {
    // A sequence is drawn, and a plan has no kind of step for it yet.
    if figure.sequence().is_some() {
        return Err(Box::new(refusal("a sequence is")));
    }
    if !figure.zones.is_empty()
        || !figure.callouts.is_empty()
        || figure
            .edges
            .iter()
            .any(|e| e.route.is_some() || e.join.is_some())
        || figure.boxes.iter().any(|b| {
            b.slots.is_some()
                || b.custom_shape.is_some()
                || b.is_key
                || b.kind == tympan_model::figure::BoxContentKind::Ellipsis
        })
    {
        return Err(Box::new(refusal(
            "an editorial figure with zones, callouts, curves, or slots is",
        )));
    }
    let chart = figure.chart().map(|c| (&c.name, c.span, "a chart"));
    let timeline = figure.timeline();
    let timeline = timeline.map(|t| (&t.name, t.span, "a timeline"));
    if let Some((name, span, kind)) = chart.or(timeline) {
        let mut diagnostic = Diagnostic::new(
            Code::X004,
            format!(
                "The figure passed its checks, but it has no drawing plan: '{}' is {kind}, \
                 which an app shows as a picture. Write that with tympan render.",
                name.value
            ),
        );
        let item = ItemRef::Box(name.value.clone());
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), "chart", span));
        return Err(Box::new(diagnostic));
    }
    let builder = Builder {
        figure,
        kit,
        placed,
        fonts,
        steps: Vec::new(),
        types: BTreeMap::new(),
        boxes: BTreeMap::new(),
        lines: BTreeMap::new(),
    };
    builder.whole(version)
}

/// X004 for something a plan has no step for.
fn refusal(what: &str) -> Diagnostic {
    Diagnostic::new(
        Code::X004,
        format!(
            "The figure passed its checks, but it has no drawing plan: {what} of a kind a plan \
             has no step for yet. Write a picture of the figure with tympan render."
        ),
    )
}

struct Builder<'a> {
    figure: &'a Figure,
    kit: &'a Kit,
    placed: &'a Placed,
    fonts: &'a Fonts,
    steps: Vec<Step>,
    types: BTreeMap<String, Type>,
    /// The step and the rectangle of each box.
    boxes: BTreeMap<Name, (usize, Rect)>,
    /// The step of each edge, by its number.
    lines: BTreeMap<usize, usize>,
}

impl Builder<'_> {
    fn whole(mut self, version: &str) -> Result<Plan, Box<Diagnostic>> {
        let ops = &self.placed.drawing().ops;
        let frames = self.figure.frames();
        let mut at = 0_usize;
        while let Some(op) = ops.get(at) {
            let made = self.steps.len();
            let rest = ops.get(at..).unwrap_or_default();
            // How many entries went into what was just made: one, or all lines of a text, or a
            // line and its heads.
            let taken = self
                .step(op, rest)
                .ok_or_else(|| Box::new(self.refused(op.item)))?;
            at = at.saturating_add(taken.max(1));
            if let Some(frames) = &frames
                && let Some(what) = self.placed.items().get(op.item)
            {
                for step in self.steps.iter_mut().skip(made) {
                    step.set_reveal(frames.of(what));
                }
            }
        }
        let written = |text: Option<&Located<String>>| text.map(|t| t.value.clone());
        let drawing = self.placed.drawing();
        Ok(Plan {
            schema: SCHEMA,
            tympan: version.to_owned(),
            figure: self.figure.file.clone(),
            kit: KitInfo {
                name: self.kit.name.clone(),
                theme: self.kit.theme.clone(),
                digest: self.kit.digest.clone(),
            },
            title: written(self.figure.title.as_ref()),
            alt: written(self.figure.alt.as_ref()),
            canvas: Paper {
                width: Units(drawing.width),
                height: Units(drawing.height),
                paper: hex_color(drawing.background),
            },
            must_know: must_know(&self.steps),
            types: self.types,
            checked: checked(self.figure, self.placed, &self.steps, &self.lines),
            steps: self.steps,
        })
    }

    /// An entry of the drawing that no step can hold.
    fn refused(&self, item: usize) -> Diagnostic {
        let Some(what) = self.placed.items().get(item) else {
            return refusal("something in it is");
        };
        let mut diagnostic = refusal(&format!("'{}' is", self.figure.report_id(what)));
        if let ItemRef::Box(name) = what
            && let Some(decl) = self.figure.box_named(name)
        {
            let at = &decl.name;
            diagnostic
                .subjects
                .push(self.figure.subject(Some(what), &at.path, at.span));
        }
        diagnostic
    }

    /// Takes the entry `op`, the first of `rest`, and those that belong with it, and says how
    /// many they are; `None` when a plan has no place for it.
    fn step(&mut self, op: &Op, rest: &[Op]) -> Option<usize> {
        let what = self.placed.items().get(op.item)?.clone();
        let item = *self.placed.scene().items.get(op.item)?;
        if let ItemRef::Box(name) = &what
            && let Some(chart) = self.figure.chart_named(name)
        {
            return self.chart_box(name, chart, item.rect, rest);
        }
        if let ItemRef::Box(name) = &what
            && self.figure.box_named(name)?.table.is_some()
        {
            return self.table(name, rest);
        }
        match (&op.kind, &what) {
            (
                OpKind::Rect {
                    rect,
                    radius,
                    fill,
                    stroke,
                    dash,
                    ..
                },
                ItemRef::Box(name),
            ) => {
                let least = width(*rect).min(height(*rect));
                let radius = (*radius).min(least >> 1).max(0);
                let shape = (BoxShape::Rectangle, Some(Units(radius)), None);
                self.frame(name, *rect, shape, *fill, (*stroke, dash.as_ref()))?;
                Some(1)
            }
            (
                OpKind::Outline {
                    rect,
                    shape,
                    fill,
                    stroke,
                    dash,
                    ..
                },
                ItemRef::Box(name),
            ) => {
                let svg = self.art(std::slice::from_ref(op), *rect, 0)?;
                let shape = (*shape, None, Some(svg));
                self.frame(name, *rect, shape, Some(*fill), (*stroke, dash.as_ref()))?;
                Some(1)
            }
            (OpKind::Symbol { origin, .. }, ItemRef::Box(name)) => {
                self.symbol(op, name, *origin)?;
                Some(1)
            }
            (
                OpKind::Rect {
                    rect,
                    radius,
                    fill,
                    stroke,
                    dash,
                    ..
                },
                ItemRef::Key(n, KeyPart::Swatch),
            ) => {
                let least = width(*rect).min(height(*rect));
                let radius = (*radius).min(least >> 1).max(0);
                let shape = (BoxShape::Rectangle, Some(Units(radius)), None);
                self.key_box(*n, *rect, shape, *fill, (*stroke, dash.as_ref()))?;
                Some(1)
            }
            (
                OpKind::Outline {
                    rect,
                    shape,
                    fill,
                    stroke,
                    dash,
                    ..
                },
                ItemRef::Key(n, KeyPart::Swatch),
            ) => {
                let svg = self.art(std::slice::from_ref(op), *rect, 0)?;
                let shape = (*shape, None, Some(svg));
                self.key_box(*n, *rect, shape, Some(*fill), (*stroke, dash.as_ref()))?;
                Some(1)
            }
            (
                OpKind::Rule {
                    from,
                    to,
                    width,
                    color,
                    dash,
                    ..
                },
                ItemRef::Key(n, KeyPart::Swatch),
            ) => {
                let decl = self.figure.key.get(*n)?;
                let line = Line {
                    step: self.next(),
                    reveal: None,
                    id: format!("key[{n}]"),
                    positional: false,
                    from: None,
                    to: None,
                    points: vec![at(*from), at(*to)],
                    legs: way(*from, *to)?.to_owned(),
                    corner: Units(0),
                    color: self.color(decl.color.as_ref(), |role| role.line == *color),
                    stroke: Pen {
                        color: hex_color(*color),
                        width: Units(*width),
                        dash: dash.map(|d| [Units(d.on), Units(d.off)]),
                    },
                    shared: Vec::new(),
                    text: Vec::new(),
                };
                self.steps.push(Step::Line(Box::new(line)));
                Some(1)
            }
            (OpKind::Route { .. }, ItemRef::Edge(number)) => self.line(op, rest, *number),
            (OpKind::Glyphs { .. }, _) => self.text(item, &what, rest),
            (
                OpKind::Rect { .. }
                | OpKind::Outline { .. }
                | OpKind::Symbol { .. }
                | OpKind::Route { .. }
                | OpKind::Curve { .. }
                | OpKind::Head { .. }
                | OpKind::Polygon { .. }
                | OpKind::Rule { .. }
                | OpKind::Line { .. }
                | OpKind::Area { .. }
                | OpKind::Dot { .. },
                _,
            ) => None,
        }
    }

    fn next(&self) -> usize {
        self.steps.len().saturating_add(1)
    }

    /// Entries as a small SVG at `view`; `part` tells the pictures of one step apart.
    fn art(&self, ops: &[Op], view: Rect, part: usize) -> Option<String> {
        let ids = format!("s{}-{part}-", self.next());
        artwork_on(
            ops,
            view,
            self.placed.drawing().background,
            self.fonts,
            &ids,
        )
        .ok()
    }

    /// The kit's name of a colour with these tints; the one the author wrote, if it is one.
    fn color(
        &self,
        written: Option<&Located<Name>>,
        is: impl Fn(&ColorRole) -> bool,
    ) -> Option<String> {
        let colors = &self.kit.colors;
        let own = written.filter(|name| colors.get(&name.value).is_some_and(&is));
        if let Some(name) = own {
            return Some(name.value.to_string());
        }
        // The colour nobody asked for has no name, whatever else looks like it.
        if is(&self.kit.neutral) {
            return None;
        }
        let same = colors.iter().find(|(_, role)| is(role));
        same.map(|(name, _)| name.to_string())
    }

    /// A chart embedded in a diagram: one picture step covering its box and all its chart ops.
    fn chart_box(
        &mut self,
        name: &Name,
        chart: &tympan_model::chart::Chart,
        rect: Rect,
        rest: &[Op],
    ) -> Option<usize> {
        let owns = |op: &Op| match self.placed.items().get(op.item) {
            Some(ItemRef::Box(n)) => n == name,
            Some(ItemRef::Chart(n, _)) => n == name,
            _ => false,
        };
        let count = rest.iter().take_while(|op| owns(op)).count();
        let chart_ops = rest.get(..count)?;
        let svg = self.art(chart_ops, rect, 0)?;
        let (parent, place) = self.within(name, rect)?;
        let kind = match chart.kind {
            tympan_model::chart::Kind::Line => "line",
            tympan_model::chart::Kind::Bar => "bar",
            tympan_model::chart::Kind::Area => "area",
            tympan_model::chart::Kind::Scatter => "scatter",
            tympan_model::chart::Kind::Heatmap => "heatmap",
            tympan_model::chart::Kind::Waffle => "waffle",
        };
        let command = format!(
            "tympan render {} --theme {} -o {name}.svg",
            self.figure.file, self.kit.theme
        );
        self.boxes.insert(name.clone(), (self.steps.len(), rect));
        self.steps.push(Step::Chart(ChartStep {
            step: self.next(),
            reveal: None,
            id: name.to_string(),
            parent,
            kind,
            place,
            command,
            svg,
        }));
        Some(count)
    }

    fn frame(
        &mut self,
        name: &Name,
        rect: Rect,
        (shape, radius, svg): (BoxShape, Option<Units>, Option<String>),
        fill: Option<Rgb8>,
        (stroke, dash): (Option<Stroke<Rgb8>>, Option<&Broken>),
    ) -> Option<()> {
        let decl = self.figure.box_named(name)?;
        let (parent, place) = self.within(name, rect)?;
        let color = self.color(decl.color.as_ref(), |role| {
            fill.is_none_or(|fill| fill == role.fill)
                && stroke
                    .is_none_or(|stroke| stroke.color == role.line || stroke.color == role.border)
        });
        let said =
            !decl.label.value.is_empty() || decl.note.as_ref().is_some_and(|n| !n.value.is_empty());
        let heading = decl.container.as_ref().filter(|_| said).map(|c| {
            c.heading
                .as_ref()
                .map_or(Heading::default(), |heading| heading.value)
        });
        let frame = Frame {
            step: self.next(),
            reveal: None,
            id: name.to_string(),
            parent,
            shape: shape.name(),
            place,
            radius,
            color,
            fill: fill.map(hex_color),
            border: stroke.map(|stroke| border(stroke, dash)),
            heading: heading.map(corner),
            svg,
            text: Vec::new(),
        };
        self.boxes.insert(name.clone(), (self.steps.len(), rect));
        self.steps.push(if decl.container.is_some() {
            Step::Container(frame)
        } else {
            Step::Box(frame)
        });
        Some(())
    }

    fn key_box(
        &mut self,
        index: usize,
        rect: Rect,
        (shape, radius, svg): (BoxShape, Option<Units>, Option<String>),
        fill: Option<Rgb8>,
        (stroke, dash): (Option<Stroke<Rgb8>>, Option<&Broken>),
    ) -> Option<()> {
        let decl = self.figure.key.get(index)?;
        let color = self.color(decl.color.as_ref(), |role| {
            fill.is_none_or(|fill| fill == role.fill)
                && stroke
                    .is_none_or(|stroke| stroke.color == role.line || stroke.color == role.border)
        });
        let frame = Frame {
            step: self.next(),
            reveal: None,
            id: format!("key[{index}]"),
            parent: None,
            shape: shape.name(),
            place: place(rect, None),
            radius,
            color,
            fill: fill.map(hex_color),
            border: stroke.map(|stroke| border(stroke, dash)),
            heading: None,
            svg,
            text: Vec::new(),
        };
        self.steps.push(Step::Box(frame));
        Some(())
    }

    /// The container a box is in, and its place there and on the canvas.
    fn within(&self, name: &Name, rect: Rect) -> Option<(Option<String>, Place)> {
        let parent = self.figure.parent_of(name);
        let around = match parent {
            Some(parent) => Some(self.boxes.get(parent)?.1),
            None => None,
        };
        Some((parent.map(Name::to_string), place(rect, around)))
    }

    /// A table: its paper, its head and its border, which follow one another. Its rows are not
    /// painted, and are where the rooms of their names are.
    fn table(&mut self, name: &Name, rest: &[Op]) -> Option<usize> {
        let first = rest.first()?.item;
        let paints: Vec<Paint<'_>> = rest
            .iter()
            .take_while(|op| op.item == first)
            .map(paint_of)
            .collect::<Option<_>>()?;
        let (paper, over) = paints.split_first()?;
        let (head, over) = over.split_first()?;
        // The lower corners of a round head are made square by a strip over them.
        let over = if head.radius > 0 {
            let (foot, over) = over.split_first()?;
            let square = Rect {
                y0: head.rect.y1.saturating_sub(head.radius).max(head.rect.y0),
                ..head.rect
            };
            let plain = foot.radius == 0 && foot.stroke.is_none();
            (plain && foot.rect == square && foot.fill == head.fill).then_some(over)?
        } else {
            over
        };
        // The border is painted last. A solid one is under the head as well.
        let last = match over {
            [] => None,
            [last] => Some(last),
            _ => return None,
        };
        let stroke = last.and_then(|last| last.stroke);
        let dash = last.and_then(|last| last.dash);
        let known = last.is_none_or(|last| {
            last.fill.is_none() && last.rect == paper.rect && last.radius == paper.radius
        }) && last.is_some() == stroke.is_some()
            && paper.stroke == stroke.filter(|_| dash.is_none())
            && paper.dash.is_none()
            && head.stroke.is_none();
        if !known {
            return None;
        }
        let (rect, solid) = (paper.rect, head.fill?);
        let decl = self.figure.box_named(name)?;
        let (parent, place) = self.within(name, rect)?;
        let table = Table {
            step: self.next(),
            reveal: None,
            id: name.to_string(),
            parent,
            place,
            radius: Units(paper.radius),
            color: self.color(decl.color.as_ref(), |role| {
                role.solid == solid
                    && stroke.is_none_or(|stroke| {
                        stroke.color == role.line || stroke.color == role.border
                    })
            }),
            fill: hex_color(paper.fill?),
            border: stroke.map(|stroke| border(stroke, dash)),
            head: TableHead {
                rect: Bounds::from(head.rect),
                radius: Units(head.radius),
                fill: hex_color(solid),
            },
            text: Vec::new(),
            rows: self.rows(name, rect)?,
        };
        self.boxes.insert(name.clone(), (self.steps.len(), rect));
        self.steps.push(Step::Table(Box::new(table)));
        Some(paints.len())
    }

    /// The rows of the table at `rect`, without their words.
    fn rows(&self, name: &Name, rect: Rect) -> Option<Vec<TableRow>> {
        let table = self.figure.box_named(name)?.table.as_ref()?;
        let row = |line: &TableLine| {
            let known = line.name().value.clone();
            let item = ItemRef::Row(name.clone(), known.clone(), RowPart::Name);
            let at = self.placed.items().iter().position(|what| *what == item)?;
            let room = self.placed.scene().items.get(at)?.slot;
            let (row, keys) = match line {
                TableLine::Row(row) => (Some(known), row.keys().split_whitespace().collect()),
                TableLine::Rest(_) => (None, Vec::new()),
            };
            Some(TableRow {
                id: self.figure.report_id(&item),
                row,
                rect: Bounds::from(Rect {
                    y0: room.y0,
                    y1: room.y1,
                    ..rect
                }),
                keys,
                text: Vec::new(),
            })
        };
        table.lines.iter().map(row).collect()
    }

    /// Whether the kit draws nothing round a box's words.
    fn only_words(&self, decl: &BoxDecl) -> bool {
        let style = decl.style.as_ref();
        style
            .and_then(|name| self.kit.box_style(name.value.as_str()))
            .is_some_and(|style| style.shape == BoxShape::Text)
    }

    /// The step of words without a box, which no frame opened: made when the first of its
    /// symbol, label and note comes.
    fn words(&mut self, name: &Name) -> Option<()> {
        if self.boxes.contains_key(name) || !self.only_words(self.figure.box_named(name)?) {
            return Some(());
        }
        let item = ItemRef::Box(name.clone());
        let at = self.placed.items().iter().position(|what| *what == item)?;
        let rect = self.placed.scene().items.get(at)?.rect;
        self.boxes.insert(name.clone(), (self.steps.len(), rect));
        self.steps.push(Step::Text(Words {
            step: self.next(),
            reveal: None,
            id: name.to_string(),
            text: Vec::new(),
        }));
        Some(())
    }

    fn symbol(&mut self, op: &Op, name: &Name, origin: Point) -> Option<()> {
        self.words(name)?;
        let symbol = &self.figure.box_named(name)?.symbol.as_ref()?.value;
        let bounds = self.kit.symbols.get(symbol)?.bounds;
        let rect = Rect {
            x0: origin.x.saturating_add(bounds.x0),
            y0: origin.y.saturating_add(bounds.y0),
            x1: origin.x.saturating_add(bounds.x1),
            y1: origin.y.saturating_add(bounds.y1),
        };
        let svg = self.art(std::slice::from_ref(op), rect, 0)?;
        self.steps.push(Step::Symbol(Picture {
            step: self.next(),
            reveal: None,
            id: format!("{name}.symbol"),
            parent: name.to_string(),
            name: symbol.to_string(),
            place: place(rect, Some(self.boxes.get(name)?.1)),
            svg,
        }));
        Some(())
    }

    /// A line and its heads, which follow it.
    fn line(&mut self, op: &Op, rest: &[Op], number: usize) -> Option<usize> {
        let OpKind::Route {
            points,
            radius,
            width,
            color,
            dash,
            stem,
            ..
        } = &op.kind
        else {
            return None;
        };
        let decl = self.figure.edges.get(number)?;
        let heads: Vec<&Op> = rest
            .iter()
            .skip(1)
            .take_while(|next| {
                matches!(next.kind, OpKind::Head { .. } | OpKind::Polygon { .. })
                    && self.placed.items().get(next.item) == Some(&ItemRef::EdgeMark(number))
            })
            .collect();
        let stops = [*points.first()?, *points.last()?];
        let mut ends: [Option<(Point, Head)>; 2] = [None, None];
        for head in &heads {
            let (tip, kind, path, paint) = head_of(&head.kind)?;
            let far = |stop: Point| distance(stop, tip);
            let end = usize::from(far(stops[0]) >= far(stops[1]));
            let bounds = self.placed.scene().items.get(head.item)?.rect;
            let slot = ends.get_mut(end).filter(|slot| slot.is_none())?;
            *slot = Some((
                tip,
                Head {
                    kind: kind.name(),
                    color: hex_color(paint),
                    bounds: Bounds::from(bounds),
                    path: outline_data(&path),
                    line_to: at(*stops.get(end)?),
                },
            ));
        }
        let mut whole = points.clone();
        if let (Some((tip, _)), Some(first)) = (&ends[0], whole.first_mut()) {
            *first = *tip;
        }
        if let (Some((tip, _)), Some(last)) = (&ends[1], whole.last_mut()) {
            *last = *tip;
        }
        let legs: Vec<&'static str> = whole
            .iter()
            .zip(whole.iter().skip(1))
            .map(|(&a, &b)| way(a, b))
            .collect::<Option<_>>()?;
        let [from, to] = ends;
        let mut back = whole.iter().rev();
        let last = (*back.next()?, *back.next()?);
        let first = (*whole.first()?, *whole.get(1)?);
        let from = self.end((&decl.from.value, decl.row(false)), first, from)?;
        let to = self.end((&decl.to.value, decl.row(true)), last, to)?;
        let named = decl.color.as_ref().or_else(|| {
            let mode = self
                .figure
                .edge_color
                .as_ref()
                .map_or(EdgeColor::Neutral, |c| c.value);
            match mode {
                EdgeColor::Neutral => None,
                EdgeColor::Target => self
                    .figure
                    .box_named(&decl.to.value)
                    .and_then(|b| b.color.as_ref()),
                EdgeColor::Source => self
                    .figure
                    .box_named(&decl.from.value)
                    .and_then(|b| b.color.as_ref()),
            }
        });
        let line = Line {
            step: self.next(),
            reveal: None,
            id: self.figure.report_id(&ItemRef::Edge(number)),
            positional: self.figure.edge_id(number).is_some_and(|id| id.positional),
            from: Some(from),
            to: Some(to),
            points: whole.iter().map(|&p| at(p)).collect(),
            legs: legs.concat(),
            corner: Units(*radius),
            color: self.color(named, |role| role.line == *color),
            stroke: Pen {
                color: hex_color(*color),
                width: Units(*width),
                dash: dash.map(|d| [Units(d.on), Units(d.off)]),
            },
            shared: self.shared(
                op.item,
                stem.map(|s| (s.at_end, at(s.until), hex_color(s.color))),
            ),
            text: Vec::new(),
        };
        self.lines.insert(number, self.steps.len());
        self.steps.push(Step::Line(Box::new(line)));
        Some(heads.len().saturating_add(1))
    }

    /// The end of a line at `name`, or at a row of it, on the border at `tip`, whose first leg
    /// from there goes towards `next`.
    fn end(
        &self,
        (name, row): (&Name, Option<&str>),
        (tip, next): (Point, Point),
        head: Option<(Point, Head)>,
    ) -> Option<End> {
        let rect = self.boxes.get(name)?.1;
        let on = |side: &str| match side {
            "n" => tip.y == rect.y0,
            "e" => tip.x == rect.x1,
            "s" => tip.y == rect.y1,
            _ => tip.x == rect.x0,
        };
        let away = way(tip, next)?;
        let side = [away, "n", "e", "s", "w"].into_iter().find(|s| on(s))?;
        let (offset, length) = if matches!(side, "n" | "s") {
            (tip.x.saturating_sub(rect.x0), width(rect))
        } else {
            (tip.y.saturating_sub(rect.y0), height(rect))
        };
        Some(End {
            id: name.to_string(),
            row: row.map(str::to_owned),
            side,
            at: share(i64::from(offset), i64::from(length)),
            fraction: simplest(offset, length)?,
            point: at(tip),
            head: head.map(|(_, head)| head),
        })
    }

    /// The other lines of a line's trunk, at each end where they have a box in common.
    fn shared(&self, item: usize, stem: Option<(bool, At, String)>) -> Vec<Shared> {
        let edges = &self.placed.scene().edges;
        let Some(own) = edges.iter().find(|edge| edge.first == item) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (at_end, end) in [(false, "from"), (true, "to")] {
            let with: Vec<String> = edges
                .iter()
                .filter(|other| {
                    other.first != own.first
                        && own.trunk.is_some()
                        && other.trunk == own.trunk
                        && if at_end {
                            other.to == own.to
                        } else {
                            other.from == own.from
                        }
                })
                .filter_map(|other| self.placed.items().get(other.first))
                .map(|what| self.figure.report_id(what))
                .collect();
            if with.is_empty() {
                continue;
            }
            let paint = stem.as_ref().filter(|(at, ..)| *at == at_end);
            found.push(Shared {
                end,
                with,
                until: paint.map(|(_, until, _)| *until),
                color: paint.map(|(.., color)| color.clone()),
            });
        }
        found
    }

    /// All lines of one text, which follow one another.
    fn text(&mut self, item: Item, what: &ItemRef, rest: &[Op]) -> Option<usize> {
        let first = rest.first()?.item;
        let ops: Vec<Op> = rest
            .iter()
            .take_while(|op| op.item == first && matches!(op.kind, OpKind::Glyphs { .. }))
            .cloned()
            .collect();
        if item.role != Role::Label {
            return None;
        }
        if let ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) = what {
            self.words(name)?;
        }
        let (source, kind, step) = self.said(what)?;
        let source = source.to_owned();
        let kind = kind.to_owned();
        self.learn(&kind)?;
        let color = ops.iter().find_map(glyphs)?.2;
        let (ink, room) = rounded(item.rect, union(item.rect, item.slot));
        let style = self.style_of(&kind)?;
        let mut shaped = ops.iter().filter_map(glyphs);
        let formula = shaped.any(|(line, ..)| self.has_formula(line, style));
        let (text, lines) = lines(&source, &ops, formula);
        let part = step
            .and_then(|step| self.steps.get(step))
            .map_or(0, |step| step.texts().len())
            .saturating_add(1);
        let svg = if formula {
            Some(self.art(&ops, ink, part)?)
        } else {
            None
        };
        let (role, align, on) = self.role(what, item)?;
        let text = Text {
            id: self.figure.report_id(what),
            role,
            kind,
            written: (text != source).then_some(source),
            text,
            color: hex_color(color),
            align,
            room: Bounds::from(room),
            ink: Bounds::from(ink),
            lines,
            svg,
            on,
        };
        match step {
            Some(step) => match self.steps.get_mut(step)? {
                Step::Container(frame) | Step::Box(frame) => frame.text.push(text),
                Step::Table(table) => {
                    if let ItemRef::Row(name, line, _) = what {
                        let name = ItemRef::Row(name.clone(), line.clone(), RowPart::Name);
                        let id = self.figure.report_id(&name);
                        let row = table.rows.iter_mut().find(|row| row.id == id)?;
                        row.text.push(text);
                    } else {
                        table.text.push(text);
                    }
                }
                Step::Line(line) => line.text.push(text),
                Step::Text(words) => words.text.push(text),
                Step::Symbol(_) | Step::Chart(_) => return None,
            },
            None => self.steps.push(Step::Text(Words {
                step: self.next(),
                reveal: None,
                id: text.id.clone(),
                text: vec![text],
            })),
        }
        Some(ops.len())
    }

    /// The source of a text, its role in the kit, and the step it belongs to; the title is one
    /// of its own.
    fn said(&self, what: &ItemRef) -> Option<(&str, &str, Option<usize>)> {
        let of = |name: &Name| self.boxes.get(name).map(|&(step, _)| step);
        let edge = |n: usize| {
            let decl = self.figure.edges.get(n)?;
            let kind = decl.text.as_ref().map_or("edge", |t| t.value.as_str());
            Some((decl, kind, *self.lines.get(&n)?))
        };
        match what {
            ItemRef::Figure => Some((&self.figure.title.as_ref()?.value, "title", None)),
            ItemRef::BoxLabel(name) => {
                let decl = self.figure.box_named(name)?;
                let usual = if decl.table.is_some() {
                    TABLE_HEAD
                } else if decl.container.is_some() {
                    "group"
                } else {
                    "box"
                };
                let kind = decl.text.as_ref().map_or(usual, |t| t.value.as_str());
                Some((&decl.label.value, kind, Some(of(name)?)))
            }
            ItemRef::BoxNote(name) => {
                let note = self.figure.box_named(name)?.note.as_ref()?;
                Some((&note.value, "note", Some(of(name)?)))
            }
            ItemRef::Row(name, line, part) => {
                let table = self.figure.box_named(name)?.table.as_ref()?;
                let kind = match (table.line(line)?, part) {
                    (TableLine::Row(_), RowPart::Name) => TABLE_NAME,
                    (TableLine::Row(_), RowPart::Keys) => TABLE_KEY,
                    (TableLine::Rest(_), _) | (_, RowPart::Kind) => TABLE_TYPE,
                };
                Some((table.word(line, *part)?.0, kind, Some(of(name)?)))
            }
            ItemRef::EdgeLabel(n) => {
                let (decl, kind, step) = edge(*n)?;
                Some((&decl.label.as_ref()?.value, kind, Some(step)))
            }
            ItemRef::EndLabel(n, to) => {
                let (decl, kind, step) = edge(*n)?;
                let label = if *to {
                    &decl.to_label
                } else {
                    &decl.from_label
                };
                Some((&label.as_ref()?.value, kind, Some(step)))
            }
            ItemRef::Key(n, KeyPart::Label) => {
                Some((&self.figure.key.get(*n)?.label.value, "note", None))
            }
            ItemRef::Box(_)
            | ItemRef::Edge(_)
            | ItemRef::EdgeMark(_)
            | ItemRef::Chart(..)
            | ItemRef::Step(_)
            | ItemRef::Sequence
            | ItemRef::Key(_, KeyPart::Swatch) => None,
        }
    }

    /// The role of a text in its step, which way text of another width grows, and where it is
    /// on its line.
    fn role(
        &self,
        what: &ItemRef,
        item: Item,
    ) -> Option<(&'static str, &'static str, Option<OnLine>)> {
        let of_box = |name: &Name| {
            let decl = self.figure.box_named(name)?;
            let across = decl.align.as_ref().map(|a| a.value.x);
            let noted = decl.note.as_ref().is_some_and(|n| !n.value.is_empty());
            Some(match &decl.container {
                Some(container) => match container.heading.as_ref().map(|h| h.value) {
                    Some(Heading::N | Heading::S) => "center",
                    Some(Heading::Ne | Heading::Se) => "end",
                    Some(Heading::Nw | Heading::Sw) | None => "start",
                },
                None if decl.table.is_some() => "start",
                None if self.only_words(decl) && across == Some(Align::End) => "end",
                None if self.only_words(decl) && across == Some(Align::Start) => "start",
                None if decl.symbol.is_some() && noted && !decl.label.value.is_empty() => "start",
                None => "center",
            })
        };
        let of_line = |n: &usize, role| {
            let Step::Line(line) = self.steps.get(*self.lines.get(n)?)? else {
                return None;
            };
            let (on, align) = on_line(&line.points, union(item.rect, item.slot))?;
            Some((role, align, Some(on)))
        };
        match what {
            ItemRef::Figure => Some(("title", "start", None)),
            ItemRef::BoxLabel(name) => {
                let decl = self.figure.box_named(name)?;
                let heading = decl.container.is_some() || decl.table.is_some();
                let role = if heading { "heading" } else { "label" };
                Some((role, of_box(name)?, None))
            }
            ItemRef::BoxNote(name) => Some(("note", of_box(name)?, None)),
            ItemRef::Row(name, line, part) => {
                let table = self.figure.box_named(name)?.table.as_ref()?;
                let role = match (table.line(line)?, part) {
                    (TableLine::Rest(_), _) => "rest",
                    (TableLine::Row(_), RowPart::Name) => "name",
                    (TableLine::Row(_), RowPart::Kind) => "type",
                    (TableLine::Row(_), RowPart::Keys) => "keys",
                };
                Some((role, "start", None))
            }
            ItemRef::EdgeLabel(n) => of_line(n, "label"),
            ItemRef::EndLabel(n, false) => of_line(n, "from_label"),
            ItemRef::EndLabel(n, true) => of_line(n, "to_label"),
            ItemRef::Key(_, KeyPart::Label) => Some(("label", "start", None)),
            ItemRef::Box(_)
            | ItemRef::Edge(_)
            | ItemRef::EdgeMark(_)
            | ItemRef::Chart(..)
            | ItemRef::Step(_)
            | ItemRef::Sequence
            | ItemRef::Key(_, KeyPart::Swatch) => None,
        }
    }

    /// The kit style of one plan text role.
    fn style_of(&self, kind: &str) -> Option<&tympan_model::kit::TextStyle> {
        let table = &self.kit.table;
        match kind {
            TABLE_HEAD => Some(&table.head_text),
            TABLE_NAME => Some(&table.name_text),
            TABLE_TYPE => Some(&table.type_text),
            TABLE_KEY => Some(&table.key_text),
            _ => self.kit.text_style(kind),
        }
    }

    /// Whether a line was set with something other than its role's own plain cut (a formula,
    /// inline markup, or a fallback face).
    fn has_formula(&self, line: &Shaped, style: &tympan_model::kit::TextStyle) -> bool {
        let math = self.kit.math.map(|face| face.font);
        line.parts.len() != 1
            || line.parts.iter().any(|part| match part {
                Part::Run { run, .. } => {
                    Some(run.instance.font) == math
                        || run.instance.font != style.font
                        || run.size != style.size
                        || run.instance.weight != style.weight
                }
                Part::Rule { .. } => true,
            })
    }

    /// Enters a role of text in the table.
    fn learn(&mut self, kind: &str) -> Option<()> {
        if self.types.contains_key(kind) {
            return Some(());
        }
        let style = self.style_of(kind)?;
        let font = self.kit.fonts.get(style.font.0)?;
        let features = style.features.iter().map(|f| {
            let tag: String = f.tag().iter().map(|&b| char::from(b)).collect();
            (tag, f.value())
        });
        let entry = Type {
            family: family(&font.bytes),
            font_sha256: font_digest(&font.bytes),
            size: Units(style.size),
            weight: style.weight,
            optical_size: style.optical_size.map(Units),
            line_height: Units(style.line_height),
            tracking: Units(style.tracking),
            uppercase: style.uppercase,
            features: features.collect(),
        };
        self.types.insert(kind.to_owned(), entry);
        Some(())
    }
}

/// An entry that is a rectangle.
struct Paint<'a> {
    rect: Rect,
    radius: i32,
    fill: Option<Rgb8>,
    stroke: Option<Stroke<Rgb8>>,
    dash: Option<&'a Broken>,
}

fn paint_of(op: &Op) -> Option<Paint<'_>> {
    let OpKind::Rect {
        rect,
        radius,
        fill,
        stroke,
        dash,
        ..
    } = &op.kind
    else {
        return None;
    };
    let least = width(*rect).min(height(*rect));
    Some(Paint {
        rect: *rect,
        radius: (*radius).min(least >> 1).max(0),
        fill: *fill,
        stroke: *stroke,
        dash: dash.as_ref(),
    })
}

fn border(stroke: Stroke<Rgb8>, dash: Option<&Broken>) -> Border {
    Border {
        color: hex_color(stroke.color),
        width: Units(stroke.width),
        dash: dash.map(|b| [Units(b.dash.on), Units(b.dash.off)]),
        solid_to: dash.and_then(|b| b.solid_to).map(Units),
    }
}

fn width(r: Rect) -> i32 {
    r.x1.saturating_sub(r.x0)
}

fn height(r: Rect) -> i32 {
    r.y1.saturating_sub(r.y0)
}

fn at(p: Point) -> At {
    [Units(p.x), Units(p.y)]
}

fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

fn distance(a: Point, b: Point) -> u64 {
    let across = i64::from(a.x).abs_diff(i64::from(b.x));
    across.saturating_add(i64::from(a.y).abs_diff(i64::from(b.y)))
}

/// The way from one point to another on a level or upright line.
fn way(a: Point, b: Point) -> Option<&'static str> {
    match (b.x.cmp(&a.x), b.y.cmp(&a.y)) {
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Equal) => Some("e"),
        (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => Some("w"),
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Greater) => Some("s"),
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => Some("n"),
        _ => None,
    }
}

fn corner(heading: Heading) -> &'static str {
    match heading {
        Heading::Nw => "nw",
        Heading::N => "n",
        Heading::Ne => "ne",
        Heading::Sw => "sw",
        Heading::S => "s",
        Heading::Se => "se",
    }
}

/// The middle of a rectangle, which is exact in halves of a sub-unit.
fn middle(r: Rect) -> [Halves; 2] {
    [
        Halves(r.x0.saturating_add(r.x1)),
        Halves(r.y0.saturating_add(r.y1)),
    ]
}

fn place(rect: Rect, parent: Option<Rect>) -> Place {
    Place {
        rect: Bounds::from(rect),
        center: middle(rect),
        in_parent: parent.map(|parent| {
            let from = Rect {
                x0: rect.x0.saturating_sub(parent.x0),
                y0: rect.y0.saturating_sub(parent.y0),
                x1: rect.x1.saturating_sub(parent.x0),
                y1: rect.y1.saturating_sub(parent.y0),
            };
            Within {
                x: Units(from.x0),
                y: Units(from.y0),
                center: middle(from),
            }
        }),
    }
}

/// The tip, kind, outline and colour of an entry that is an arrowhead.
fn head_of(kind: &OpKind) -> Option<(Point, HeadKind, Vec<PathCommand>, Rgb8)> {
    if let OpKind::Head {
        kind,
        tip,
        direction,
        size,
        color,
    } = kind
    {
        return Some((*tip, *kind, kind.path(*tip, *direction, *size), *color));
    }
    let OpKind::Polygon { points, fill } = kind else {
        return None;
    };
    let (&tip, others) = points.split_first()?;
    let mut path = vec![PathCommand::MoveTo(tip)];
    path.extend(others.iter().map(|&p| PathCommand::LineTo(p)));
    path.push(PathCommand::Close);
    Some((tip, HeadKind::Triangle, path, *fill))
}

/// The line, the start of its baseline and the colour of an entry that is text.
fn glyphs(op: &Op) -> Option<(&Shaped, Point, Rgb8)> {
    if let OpKind::Glyphs {
        line,
        origin,
        color,
    } = &op.kind
    {
        Some((line, *origin, *color))
    } else {
        None
    }
}

/// `part` of `whole` in ten-thousandths, to the nearest.
fn share(part: i64, whole: i64) -> Share {
    let twice = part.saturating_mul(20_000).saturating_add(whole);
    let nearest = twice
        .checked_div_euclid(whole.saturating_mul(2))
        .unwrap_or(0);
    Share(i32::try_from(nearest).unwrap_or(0))
}

/// The fraction with the least denominator that is within a sub-unit of `offset` on a side
/// `length` long.
fn simplest(offset: i32, length: i32) -> Option<[u32; 2]> {
    let (offset, length) = (i64::from(offset), i64::from(length));
    if offset < 0 || offset > length || length == 0 {
        return None;
    }
    // The length itself is such a denominator, so the search ends.
    (1..=length).find_map(|below| {
        let scaled = offset.saturating_mul(below);
        let above = scaled
            .saturating_mul(2)
            .saturating_add(length)
            .checked_div(length.saturating_mul(2))?;
        let off = above.saturating_mul(length).abs_diff(scaled);
        (off <= below.unsigned_abs())
            .then(|| Some([u32::try_from(above).ok()?, u32::try_from(below).ok()?]))?
    })
}

/// Ink rounded outward and the room that holds it inward, each to an eighth of a unit. A side
/// where the two would then pass each other keeps both as they are.
fn rounded(ink: Rect, room: Rect) -> (Rect, Rect) {
    let down = |v: i32| v.div_euclid(GRAIN).saturating_mul(GRAIN);
    let up = |v: i32| down(v.saturating_add(GRAIN.saturating_sub(1)));
    let low = |ink: i32, room: i32| {
        let (i, r) = (down(ink), up(room));
        if r <= i { (i, r) } else { (ink, room) }
    };
    let high = |ink: i32, room: i32| {
        let (i, r) = (up(ink), down(room));
        if i <= r { (i, r) } else { (ink, room) }
    };
    let (x0, y0) = (low(ink.x0, room.x0), low(ink.y0, room.y0));
    let (x1, y1) = (high(ink.x1, room.x1), high(ink.y1, room.y1));
    (
        Rect {
            x0: x0.0,
            y0: y0.0,
            x1: x1.0,
            y1: y1.0,
        },
        Rect {
            x0: x0.1,
            y0: y0.1,
            x1: x1.1,
            y1: y1.1,
        },
    )
}

/// What a text says as painted, and its lines. A text with a formula is given as its source.
fn lines(source: &str, ops: &[Op], formula: bool) -> (String, Vec<TextLine>) {
    // A line with nothing on it has no entry; the others are in order.
    let written: Vec<&str> = source.split('\n').collect();
    let painted: Vec<(String, Point)> = ops
        .iter()
        .filter_map(glyphs)
        .map(|(line, origin, _)| {
            let said: String = line.runs().map(|run| run.text.as_str()).collect();
            (said, origin)
        })
        .collect();
    let kept: Vec<&str> = written.iter().copied().filter(|l| !l.is_empty()).collect();
    let fits = kept.len() == painted.len();
    let lines: Vec<TextLine> = painted
        .iter()
        .enumerate()
        .map(|(n, (said, origin))| TextLine {
            text: kept
                .get(n)
                .filter(|_| formula && fits)
                .map_or_else(|| said.clone(), |&line| line.to_owned()),
            x: Units(origin.x),
            baseline: Units(origin.y),
        })
        .collect();
    let text = if formula {
        source.to_owned()
    } else if fits {
        let mut said = painted.iter().map(|(said, _)| said.as_str());
        let all: Vec<&str> = written
            .iter()
            .map(|line| {
                if line.is_empty() {
                    ""
                } else {
                    said.next().unwrap_or("")
                }
            })
            .collect();
        all.join("\n")
    } else {
        let said: Vec<&str> = painted.iter().map(|(said, _)| said.as_str()).collect();
        said.join("\n")
    };
    (text, lines)
}

/// Where a room is on a line: beside the leg it is nearest to, and of two as near, the one its
/// middle is nearest to. With it, which way text there grows: away from an upright leg.
fn on_line(points: &[At], room: Rect) -> Option<(OnLine, &'static str)> {
    let [Halves(cx), Halves(cy)] = middle(room);
    // Everything here is in halves of a sub-unit.
    let twice = |v: i32| v.saturating_mul(2);
    let gap = |low: i32, high: i32, from: i32, to: i32| {
        let apart = low.saturating_sub(to).max(from.saturating_sub(high)).max(0);
        i64::from(apart)
    };
    let square = |a: i64, b: i64| a.saturating_mul(a).saturating_add(b.saturating_mul(b));
    let mut before = 0_i64;
    let mut best: Option<((i64, i64), OnLine, bool, i64)> = None;
    for (n, (a, b)) in points.iter().zip(points.iter().skip(1)).enumerate() {
        let ([Units(ax), Units(ay)], [Units(bx), Units(by)]) = (a, b);
        let (x0, x1) = (twice(*ax.min(bx)), twice(*ax.max(bx)));
        let (y0, y1) = (twice(*ay.min(by)), twice(*ay.max(by)));
        let near = (cx.clamp(x0, x1), cy.clamp(y0, y1));
        let beside = square(
            gap(twice(room.x0), twice(room.x1), x0, x1),
            gap(twice(room.y0), twice(room.y1), y0, y1),
        );
        let off = (cx.saturating_sub(near.0), cy.saturating_sub(near.1));
        let middle = square(i64::from(off.0), i64::from(off.1));
        let along = i64::from(near.0.abs_diff(twice(*ax)))
            .saturating_add(i64::from(near.1.abs_diff(twice(*ay))));
        let length = i64::from(x1.abs_diff(x0)).saturating_add(i64::from(y1.abs_diff(y0)));
        let found = OnLine {
            leg: n.saturating_add(1),
            share: Share(0),
            point: [Halves(near.0), Halves(near.1)],
            offset: [Halves(off.0), Halves(off.1)],
        };
        if best.is_none_or(|(least, ..)| (beside, middle) < least) {
            let level = y0 == y1;
            best = Some(((beside, middle), found, level, before.saturating_add(along)));
        }
        before = before.saturating_add(length);
    }
    let (_, mut on, level, along) = best?;
    on.share = share(along, before);
    let align = match (level, on.offset[0].0) {
        (true, _) => "center",
        (false, across) if across > 0 => "start",
        (false, _) => "end",
    };
    Some((on, align))
}

/// Every word in the steps that a reader may not skip.
fn must_know(steps: &[Step]) -> MustKnow {
    let mut all = MustKnow::default();
    for step in steps {
        all.draw.insert(step.kind());
        match step {
            Step::Container(frame) | Step::Box(frame) => {
                all.shape.insert(frame.shape);
            }
            Step::Line(line) => {
                let heads = [line.from.as_ref(), line.to.as_ref()];
                all.head.extend(
                    heads
                        .into_iter()
                        .flatten()
                        .filter_map(|e| e.head.as_ref())
                        .map(|h| h.kind),
                );
            }
            Step::Text(_) | Step::Table(_) | Step::Symbol(_) | Step::Chart(_) => {}
        }
    }
    all
}

fn checked(
    figure: &Figure,
    placed: &Placed,
    steps: &[Step],
    lines: &BTreeMap<usize, usize>,
) -> Checked {
    let geometry = figure.allows.iter().map(|allow| {
        let second = allow.second.as_ref().map(|s| &s.value);
        let items = std::iter::once(&allow.first.value).chain(second);
        let allowed = Allowed {
            rule: Code::of_rule(allow.rule.value.rule()).to_string(),
            ids: items.map(|item| figure.report_id(item)).collect(),
            reason: allow.reason.value.clone(),
        };
        (allow.index, allowed)
    });
    let warnings = figure.warning_allows.iter().map(|allow| {
        let allowed = Allowed {
            rule: allow.code.value.to_string(),
            ids: allow.items.iter().map(|item| item.value.clone()).collect(),
            reason: allow.reason.value.clone(),
        };
        (allow.index, allowed)
    });
    let mut allowed: Vec<(usize, Allowed)> = geometry.chain(warnings).collect();
    allowed.sort_by_key(|&(index, _)| index);
    let line = |number: usize| {
        let Step::Line(line) = steps.get(*lines.get(&number)?)? else {
            return None;
        };
        Some(line)
    };
    let crossings = crossed(placed).into_iter().filter_map(|(a, b)| {
        let (a, b) = (line(a)?, line(b)?);
        Some(Crossing {
            ids: [a.id.clone(), b.id.clone()],
            at: meetings(&a.points, &b.points),
        })
    });
    Checked {
        clearance: Units(placed.scene().clearance),
        line_gap: Units(INK_GAP),
        allowed: allowed.into_iter().map(|(_, a)| a).collect(),
        crossings: crossings.collect(),
    }
}

/// The points where a level leg of one line meets an upright leg of the other.
fn meetings(a: &[At], b: &[At]) -> Vec<At> {
    fn legs(points: &[At]) -> impl Iterator<Item = (&At, &At)> {
        points.iter().zip(points.iter().skip(1))
    }
    let holds = |a: Units, b: Units, v: Units| a.0.min(b.0) <= v.0 && v.0 <= a.0.max(b.0);
    let mut found = Vec::new();
    for one in legs(a) {
        for two in legs(b) {
            let (level, upright) = if one.0[1] == one.1[1] {
                (one, two)
            } else {
                (two, one)
            };
            let (x, y) = (upright.0[0], level.0[1]);
            if level.0[1] == level.1[1]
                && upright.0[0] == upright.1[0]
                && holds(level.0[0], level.1[0], x)
                && holds(upright.0[1], upright.1[1], y)
                && !found.contains(&[x, y])
            {
                found.push([x, y]);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{GRAIN, on_line, rounded, share, simplest};
    use tympan_kernel::Rect;
    use tympan_kernel::geom::contains;
    use tympan_model::diag::Units;
    use tympan_model::plan::Share;

    #[test]
    fn written_ink_holds_the_ink_and_written_room_is_in_the_room() {
        // Every place of two near sides about a multiple of the grain, on all four sides.
        let near = (-GRAIN - 2)..=(GRAIN + 2);
        for ink in near.clone() {
            for apart in 0..=(2 * GRAIN + 2) {
                let one = Rect {
                    x0: ink,
                    y0: ink,
                    x1: 9000 + ink,
                    y1: 9000 + ink,
                };
                let room = Rect {
                    x0: ink - apart,
                    y0: ink - apart,
                    x1: 9000 + ink + apart,
                    y1: 9000 + ink + apart,
                };
                let (i, r) = rounded(one, room);
                assert!(contains(i, one) && contains(r, i) && contains(room, r));
            }
        }
    }

    #[test]
    fn a_place_on_a_side_is_the_simplest_fraction_that_gives_it() {
        assert_eq!(simplest(0, 84 * 1024), Some([0, 1]));
        assert_eq!(simplest(42 * 1024, 84 * 1024), Some([1, 2]));
        assert_eq!(simplest(28 * 1024, 84 * 1024), Some([1, 3]));
        // A third of a side that has none in sub-units.
        assert_eq!(simplest(341, 1024), Some([1, 3]));
        assert_eq!(simplest(1024, 1024), Some([1, 1]));
        assert_eq!(simplest(5, 0), None);
        for offset in 0..=977 {
            let [above, below] = simplest(offset, 977).unwrap();
            let off = i64::from(above) * 977 - i64::from(offset) * i64::from(below);
            assert!(off.abs() <= i64::from(below), "{offset}");
        }
    }

    #[test]
    fn a_text_is_on_the_leg_it_is_beside() {
        let at = |x: i32, y: i32| [Units(x * 1024), Units(y * 1024)];
        let rect = |x0: i32, y0: i32, x1: i32, y1: i32| Rect {
            x0: x0 * 1024,
            y0: y0 * 1024,
            x1: x1 * 1024,
            y1: y1 * 1024,
        };
        let line = [at(0, 0), at(100, 0), at(100, 50)];
        let (on, align) = on_line(&line, rect(30, -20, 70, -6)).unwrap();
        assert_eq!((on.leg, on.share, align), (1, Share(3333), "center"));
        // A wide text beside the upright leg, whose middle is nearer the level one.
        let (on, align) = on_line(&line, rect(8, 20, 94, 34)).unwrap();
        assert_eq!((on.leg, align), (2, "end"));
        assert_eq!(on_line(&line, rect(106, 20, 190, 34)).unwrap().1, "start");
        assert_eq!(share(1, 0), Share(0));
    }
}
