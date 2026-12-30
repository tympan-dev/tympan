//! The steps of boxes: frames, tables, charts and the swatches of a key.

use super::*;

/// Adds the steps that are shapes.
pub(super) struct Shapes<'r, 'a> {
    pub(super) plan: &'r mut Builder<'a>,
}

impl Shapes<'_, '_> {
    /// A chart embedded in a diagram: one picture step covering its box and all its chart ops.
    pub(super) fn chart_box(
        &mut self,
        name: &Name,
        chart: &tympan_model::chart::Chart,
        rect: Rect,
        rest: &[Op],
    ) -> Option<usize> {
        let owns = |op: &Op| match self.plan.placed.items().get(op.item) {
            Some(ItemRef::Box(n)) => n == name,
            Some(ItemRef::Chart(n, _)) => n == name,
            _ => false,
        };
        let count = rest.iter().take_while(|op| owns(op)).count();
        let chart_ops = rest.get(..count)?;
        let svg = self.plan.art(chart_ops, rect, 0)?;
        let (parent, place) = self.plan.within(name, rect)?;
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
            self.plan.figure.source.name, self.plan.kit.identity.theme
        );
        self.plan
            .boxes
            .insert(name.clone(), (self.plan.steps.len(), rect));
        self.plan.steps.push(Step::Chart(ChartStep {
            step: self.plan.next(),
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

    pub(super) fn frame(
        &mut self,
        name: &Name,
        rect: Rect,
        (shape, radius, svg): (BoxShape, Option<Units>, Option<String>),
        fill: Option<Rgb8>,
        (stroke, dash): (Option<Stroke<Rgb8>>, Option<&Broken>),
    ) -> Option<()> {
        let decl = self.plan.figure.box_named(name)?;
        let (parent, place) = self.plan.within(name, rect)?;
        let color = self.plan.color(decl.look.color.as_ref(), |role| {
            fill.is_none_or(|fill| fill == role.fill)
                && stroke
                    .is_none_or(|stroke| stroke.color == role.line || stroke.color == role.border)
        });
        let said =
            !decl.label.value.is_empty() || decl.note.as_ref().is_some_and(|n| !n.value.is_empty());
        let heading = decl.inside.container.as_ref().filter(|_| said).map(|c| {
            c.heading
                .as_ref()
                .map_or(Heading::default(), |heading| heading.value)
        });
        let frame = Frame {
            step: self.plan.next(),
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
        self.plan
            .boxes
            .insert(name.clone(), (self.plan.steps.len(), rect));
        self.plan.steps.push(if decl.inside.container.is_some() {
            Step::Container(frame)
        } else {
            Step::Box(frame)
        });
        Some(())
    }

    pub(super) fn key_box(
        &mut self,
        index: usize,
        rect: Rect,
        (shape, radius, svg): (BoxShape, Option<Units>, Option<String>),
        fill: Option<Rgb8>,
        (stroke, dash): (Option<Stroke<Rgb8>>, Option<&Broken>),
    ) -> Option<()> {
        let decl = self.plan.figure.decor.key.get(index)?;
        let color = self.plan.color(decl.color.as_ref(), |role| {
            fill.is_none_or(|fill| fill == role.fill)
                && stroke
                    .is_none_or(|stroke| stroke.color == role.line || stroke.color == role.border)
        });
        let frame = Frame {
            step: self.plan.next(),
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
        self.plan.steps.push(Step::Box(frame));
        Some(())
    }

    /// A table: its paper, its head and its border, which follow one another. Its rows are not
    /// painted, and are where the rooms of their names are.
    pub(super) fn table(&mut self, name: &Name, rest: &[Op]) -> Option<usize> {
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
        let decl = self.plan.figure.box_named(name)?;
        let (parent, place) = self.plan.within(name, rect)?;
        let table = Table {
            step: self.plan.next(),
            reveal: None,
            id: name.to_string(),
            parent,
            place,
            radius: Units(paper.radius),
            color: self.plan.color(decl.look.color.as_ref(), |role| {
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
        self.plan
            .boxes
            .insert(name.clone(), (self.plan.steps.len(), rect));
        self.plan.steps.push(Step::Table(Box::new(table)));
        Some(paints.len())
    }

    /// The rows of the table at `rect`, without their words.
    fn rows(&self, name: &Name, rect: Rect) -> Option<Vec<TableRow>> {
        let table = self.plan.figure.box_named(name)?.inside.table.as_ref()?;
        let row = |line: &TableLine| {
            let known = line.name().value.clone();
            let item = ItemRef::Row(name.clone(), known.clone(), RowPart::Name);
            let at = self
                .plan
                .placed
                .items()
                .iter()
                .position(|what| *what == item)?;
            let room = self.plan.placed.scene().items.get(at)?.slot;
            let (row, keys) = match line {
                TableLine::Row(row) => (Some(known), row.keys().split_whitespace().collect()),
                TableLine::Rest(_) => (None, Vec::new()),
            };
            Some(TableRow {
                id: self.plan.figure.report_id(&item),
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
}
