//! The texts of a plan: whose each is, how it is set and where it may grow.

use super::*;

/// Adds texts to their steps.
pub(super) struct Lettering<'r, 'a> {
    pub(super) plan: &'r mut Builder<'a>,
}

impl Lettering<'_, '_> {
    /// All lines of one text, which follow one another.
    pub(super) fn text(&mut self, item: Item, what: &ItemRef, rest: &[Op]) -> Option<usize> {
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
            self.plan.words(name)?;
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
            .and_then(|step| self.plan.steps.get(step))
            .map_or(0, |step| step.texts().len())
            .saturating_add(1);
        let svg = if formula {
            Some(self.plan.art(&ops, ink, part)?)
        } else {
            None
        };
        let (role, align, on) = self.role(what, item)?;
        let text = Text {
            id: self.plan.figure.report_id(what),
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
            Some(step) => match self.plan.steps.get_mut(step)? {
                Step::Container(frame) | Step::Box(frame) => frame.text.push(text),
                Step::Table(table) => {
                    if let ItemRef::Row(name, line, _) = what {
                        let name = ItemRef::Row(name.clone(), line.clone(), RowPart::Name);
                        let id = self.plan.figure.report_id(&name);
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
            None => self.plan.steps.push(Step::Text(Words {
                step: self.plan.next(),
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
        let of = |name: &Name| self.plan.boxes.get(name).map(|&(step, _)| step);
        let edge = |n: usize| {
            let decl = self.plan.figure.edges.get(n)?;
            let kind = decl
                .labels
                .role
                .as_ref()
                .map_or("edge", |t| t.value.as_str());
            Some((decl, kind, *self.plan.lines.get(&n)?))
        };
        match what {
            ItemRef::Figure(part) => {
                let kind = match part {
                    FigurePart::Title => "title",
                    FigurePart::Subtitle => "note",
                    // A framed key has no plan.
                    FigurePart::KeyCard | FigurePart::KeyTitle => return None,
                };
                Some((&self.plan.figure.text_of(*part)?.value, kind, None))
            }
            ItemRef::BoxLabel(name) => {
                let decl = self.plan.figure.box_named(name)?;
                let usual = if decl.inside.table.is_some() {
                    TABLE_HEAD
                } else if decl.inside.container.is_some() {
                    "group"
                } else {
                    "box"
                };
                let kind = decl.look.text.as_ref().map_or(usual, |t| t.value.as_str());
                Some((&decl.label.value, kind, Some(of(name)?)))
            }
            ItemRef::BoxNote(name) => {
                let note = self.plan.figure.box_named(name)?.note.as_ref()?;
                Some((&note.value, "note", Some(of(name)?)))
            }
            ItemRef::Row(name, line, part) => {
                let table = self.plan.figure.box_named(name)?.inside.table.as_ref()?;
                let kind = match (table.line(line)?, part) {
                    (TableLine::Row(_), RowPart::Name) => TABLE_NAME,
                    (TableLine::Row(_), RowPart::Keys) => TABLE_KEY,
                    (TableLine::Rest(_), _) | (_, RowPart::Kind) => TABLE_TYPE,
                };
                Some((table.word(line, *part)?.0, kind, Some(of(name)?)))
            }
            ItemRef::EdgeLabel(n) => {
                let (decl, kind, step) = edge(*n)?;
                Some((&decl.labels.main.as_ref()?.value, kind, Some(step)))
            }
            ItemRef::EndLabel(n, to) => {
                let (decl, kind, step) = edge(*n)?;
                let label = if *to {
                    &decl.labels.to
                } else {
                    &decl.labels.from
                };
                Some((&label.as_ref()?.value, kind, Some(step)))
            }
            ItemRef::Key(n, KeyPart::Label) => Some((
                &self.plan.figure.decor.key.get(*n)?.label.value,
                "note",
                None,
            )),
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
            let decl = self.plan.figure.box_named(name)?;
            let across = decl.geometry.align.as_ref().map(|a| a.value.x);
            let noted = decl.note.as_ref().is_some_and(|n| !n.value.is_empty());
            Some(match &decl.inside.container {
                Some(container) => match container.heading.as_ref().map(|h| h.value) {
                    Some(Heading::N | Heading::S) => "center",
                    Some(Heading::Ne | Heading::Se) => "end",
                    Some(Heading::Nw | Heading::Sw) | None => "start",
                },
                None if decl.inside.table.is_some() => "start",
                None if self.plan.only_words(decl) && across == Some(Align::End) => "end",
                None if self.plan.only_words(decl) && across == Some(Align::Start) => "start",
                None if decl.look.symbol.is_some() && noted && !decl.label.value.is_empty() => {
                    "start"
                }
                None => "center",
            })
        };
        let of_line = |n: &usize, role| {
            let Step::Line(line) = self.plan.steps.get(*self.plan.lines.get(n)?)? else {
                return None;
            };
            let (on, align) = on_line(&line.points, union(item.rect, item.slot))?;
            Some((role, align, Some(on)))
        };
        match what {
            ItemRef::Figure(FigurePart::Title) => Some(("title", "start", None)),
            ItemRef::Figure(FigurePart::Subtitle) => Some(("subtitle", "start", None)),
            ItemRef::Figure(FigurePart::KeyCard | FigurePart::KeyTitle) => None,
            ItemRef::BoxLabel(name) => {
                let decl = self.plan.figure.box_named(name)?;
                let heading = decl.inside.container.is_some() || decl.inside.table.is_some();
                let role = if heading { "heading" } else { "label" };
                Some((role, of_box(name)?, None))
            }
            ItemRef::BoxNote(name) => Some(("note", of_box(name)?, None)),
            ItemRef::Row(name, line, part) => {
                let table = self.plan.figure.box_named(name)?.inside.table.as_ref()?;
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
        let table = &self.plan.kit.boxes.table;
        match kind {
            TABLE_HEAD => Some(&table.head_text),
            TABLE_NAME => Some(&table.name_text),
            TABLE_TYPE => Some(&table.type_text),
            TABLE_KEY => Some(&table.key_text),
            _ => self.plan.kit.text_style(kind),
        }
    }

    /// Whether a line was set with something other than its role's own plain cut (a formula,
    /// inline markup, or a fallback face).
    fn has_formula(&self, line: &Shaped, style: &tympan_model::kit::TextStyle) -> bool {
        let math = self.plan.kit.typography.math.map(|face| face.font);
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
        if self.plan.types.contains_key(kind) {
            return Some(());
        }
        let style = self.style_of(kind)?;
        let font = self.plan.kit.typography.fonts.get(style.font.0)?;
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
        self.plan.types.insert(kind.to_owned(), entry);
        Some(())
    }
}
