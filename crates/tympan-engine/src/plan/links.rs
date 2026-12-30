//! The steps of lines: their ends, their heads and what they share with others.

use super::*;

/// Adds the steps that are lines.
pub(super) struct Links<'r, 'a> {
    pub(super) plan: &'r mut Builder<'a>,
}

impl Links<'_, '_> {
    /// A line and its heads, which follow it.
    pub(super) fn line(&mut self, op: &Op, rest: &[Op], number: usize) -> Option<usize> {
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
        let decl = self.plan.figure.edges.get(number)?;
        let heads: Vec<&Op> = rest
            .iter()
            .skip(1)
            .take_while(|next| {
                matches!(next.kind, OpKind::Head { .. } | OpKind::Polygon { .. })
                    && self.plan.placed.items().get(next.item) == Some(&ItemRef::EdgeMark(number))
            })
            .collect();
        let stops = [*points.first()?, *points.last()?];
        let mut ends: [Option<(Point, Head)>; 2] = [None, None];
        for head in &heads {
            let (tip, kind, path, paint) = head_of(&head.kind)?;
            let far = |stop: Point| distance(stop, tip);
            let end = usize::from(far(stops[0]) >= far(stops[1]));
            let bounds = self.plan.placed.scene().items.get(head.item)?.rect;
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
        let named = decl.look.color.as_ref().or_else(|| {
            let mode = self
                .plan
                .figure
                .style
                .edge_color
                .as_ref()
                .map_or(EdgeColor::Neutral, |c| c.value);
            match mode {
                EdgeColor::Neutral => None,
                EdgeColor::Target => self
                    .plan
                    .figure
                    .box_named(&decl.to.value)
                    .and_then(|b| b.look.color.as_ref()),
                EdgeColor::Source => self
                    .plan
                    .figure
                    .box_named(&decl.from.value)
                    .and_then(|b| b.look.color.as_ref()),
            }
        });
        let line = Line {
            step: self.plan.next(),
            reveal: None,
            id: self.plan.figure.report_id(&ItemRef::Edge(number)),
            positional: self
                .plan
                .figure
                .edge_id(number)
                .is_some_and(|id| id.positional),
            from: Some(from),
            to: Some(to),
            points: whole.iter().map(|&p| at(p)).collect(),
            legs: legs.concat(),
            corner: Units(*radius),
            color: self.plan.color(named, |role| role.line == *color),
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
        self.plan.lines.insert(number, self.plan.steps.len());
        self.plan.steps.push(Step::Line(Box::new(line)));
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
        let rect = self.plan.boxes.get(name)?.1;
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
        let edges = &self.plan.placed.scene().edges;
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
                .filter_map(|other| self.plan.placed.items().get(other.first))
                .map(|what| self.plan.figure.report_id(what))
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
}
