//! The drawing plan of a figure that passed ([plan RFC]), read off what was placed. Nothing is
//! measured or decided here: every number is one the checker judged or the export paints.
//!
//! The entries of the drawing are taken in their order, and each becomes a step or a part of
//! one. An entry that has no place in a plan refuses the whole of it, by name.
//!
//! [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md

mod lettering;
mod links;
mod shapes;

use lettering::Lettering;
use links::Links;
use shapes::Shapes;

mod checked;
mod measure;
mod refusal;

use refusal::{refusal, unplannable};

use checked::{checked, must_know};
use measure::{
    Paint, at, border, corner, distance, glyphs, head_of, height, lines, on_line, paint_of, place,
    rounded, share, simplest, union, way, width,
};

use std::collections::BTreeMap;

use tympan_export::{artwork_on, hex_color, outline_data};
use tympan_kernel::{INK_GAP, Item, Rect, Role};
use tympan_kit::font_digest;
use tympan_model::border::Broken;
use tympan_model::diag::{Bounds, Code, Diagnostic, KitInfo, Units};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{Align, BoxDecl, EdgeColor, Figure, Frames, Heading};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::head::HeadKind;
use tympan_model::id::{FigurePart, ItemRef, KeyPart, Name, RowPart};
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
    if let Some(why) = unplannable(figure) {
        return Err(Box::new(why));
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
        let frames = Frames::in_figure(self.figure);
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
            figure: self.figure.source.name.clone(),
            kit: KitInfo {
                name: self.kit.identity.name.clone(),
                theme: self.kit.identity.theme.clone(),
                digest: self.kit.identity.digest.clone(),
            },
            title: written(self.figure.header.title.as_ref()),
            alt: written(self.figure.header.alt.as_ref()),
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
            && let Some(chart) = self.figure.charts().named(name)
        {
            return Shapes { plan: self }.chart_box(name, chart, item.rect, rest);
        }
        if let ItemRef::Box(name) = &what
            && self.figure.box_named(name)?.inside.table.is_some()
        {
            return Shapes { plan: self }.table(name, rest);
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
                Shapes { plan: self }.frame(name, *rect, shape, *fill, (*stroke, dash.as_ref()))?;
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
                Shapes { plan: self }.frame(
                    name,
                    *rect,
                    shape,
                    Some(*fill),
                    (*stroke, dash.as_ref()),
                )?;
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
                Shapes { plan: self }.key_box(*n, *rect, shape, *fill, (*stroke, dash.as_ref()))?;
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
                Shapes { plan: self }.key_box(
                    *n,
                    *rect,
                    shape,
                    Some(*fill),
                    (*stroke, dash.as_ref()),
                )?;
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
                let decl = self.figure.decor.key.get(*n)?;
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
            (OpKind::Route { .. }, ItemRef::Edge(number)) => {
                Links { plan: self }.line(op, rest, *number)
            }
            (OpKind::Glyphs { .. }, _) => Lettering { plan: self }.text(item, &what, rest),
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
        let colors = &self.kit.palette.colors;
        let own = written.filter(|name| colors.get(&name.value).is_some_and(&is));
        if let Some(name) = own {
            return Some(name.value.to_string());
        }
        // The colour nobody asked for has no name, whatever else looks like it.
        if is(&self.kit.palette.neutral) {
            return None;
        }
        let same = colors.iter().find(|(_, role)| is(role));
        same.map(|(name, _)| name.to_string())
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

    /// Whether the kit draws nothing round a box's words.
    fn only_words(&self, decl: &BoxDecl) -> bool {
        let style = decl.look.style.as_ref();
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
        let symbol = &self.figure.box_named(name)?.look.symbol.as_ref()?.value;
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
