//! What a diagnostic is about: each thing as a message names it, and the key that put it there.

mod spelled;

use spelled::{box_override, point, route_override};

use super::*;

/// The label of the edge whose line or arrowhead `item` is.
pub(super) fn own_label(item: &ItemRef) -> ItemRef {
    match item {
        ItemRef::Edge(n) | ItemRef::EdgeMark(n) | ItemRef::EdgeLabel(n) => ItemRef::EdgeLabel(*n),
        ItemRef::Figure(_)
        | ItemRef::EndLabel(..)
        | ItemRef::Box(_)
        | ItemRef::BoxLabel(_)
        | ItemRef::BoxNote(_)
        | ItemRef::Row(..)
        | ItemRef::Chart(..)
        | ItemRef::Step(_)
        | ItemRef::Sequence
        | ItemRef::Key(..) => item.clone(),
    }
}

/// Which keys can be at fault for an item, given the rule.
#[derive(Clone, Copy)]
pub(super) enum Cause {
    /// A box out of place or too big: its offset, or its fixed or least size on the faulted
    /// axes.
    Placement { x: bool, y: bool },
    /// Something in the way: only what moves it.
    Obstacle,
    /// An edge's line: what steers it.
    Route,
}

/// One thing a diagnostic is about.
pub(super) struct Party {
    /// As a message names it: `box 'archive'`.
    pub(super) name: String,
    pub(super) item: ItemRef,
    pub(super) path: String,
    pub(super) span: Span,
    /// The text of an edge's label as quoted; empty for anything else.
    pub(super) quoted: String,
    /// The override the subject points at, as written: `offset = [0, -20] on 'archive'`.
    pub(super) set_here: Option<String>,
}

impl Party {
    pub(super) fn at<T>(&mut self, value: &Located<T>, shown: String) {
        self.path.clone_from(&value.path);
        self.span = value.span;
        self.set_here = Some(shown);
    }
}

/// The overrides named after a sentence, or nothing.
pub(super) fn set_here(parties: &[&Party]) -> String {
    let set: Vec<String> = parties.iter().filter_map(|p| p.set_here.clone()).collect();
    if set.is_empty() {
        String::new()
    } else {
        format!(" (set here: {})", listed(&set))
    }
}

/// The parties of a run's items.
impl Party {
    /// `edge 'replay'`, `edge 'desk>shelf'`, or of a row `the line 'loan.member_id.line'`.
    pub(super) fn edge_id(run: &Run, n: usize) -> Option<String> {
        let decl = run.figure.edges.get(n)?;
        let id = run.figure.report_id(&ItemRef::Edge(n));
        Some(match &decl.id {
            None if decl.by_row => format!("the line '{id}'"),
            Some(_) | None => format!("edge '{id}'"),
        })
    }

    /// An edge with the boxes it joins, which an id made from them already says.
    pub(super) fn edge_name(run: &Run, n: usize) -> Option<String> {
        let decl = run.figure.edges.get(n)?;
        if decl.id.is_none() && !decl.by_row {
            return Party::edge_id(run, n);
        }
        let end = |name: &Name, row: Option<&str>| {
            row.map_or_else(|| name.to_string(), |row| format!("{name}.{row}"))
        };
        Some(format!(
            "{} ('{}' to '{}')",
            Party::edge_id(run, n)?,
            end(&decl.from.value, decl.row(false)),
            end(&decl.to.value, decl.row(true))
        ))
    }

    /// What `item` is, where it was written and what is set on it that bears on `cause`.
    pub(super) fn of(run: &Run, item: &ItemRef, cause: Cause) -> Option<Party> {
        let new = |name: String, path: &str, span: Span| Party {
            name,
            item: item.clone(),
            path: path.to_owned(),
            span,
            quoted: String::new(),
            set_here: None,
        };
        match item {
            ItemRef::Figure(part) => {
                let title = run.figure.text_of(*part)?;
                let what = match part {
                    FigurePart::Title => "the title",
                    FigurePart::Subtitle => "the subtitle",
                    FigurePart::KeyCard => "the key",
                    FigurePart::KeyTitle => "the title of the key",
                };
                let name = format!("{what} {}", quoted(&title.value));
                Some(new(name, &title.path, title.span))
            }
            ItemRef::Step(n) => {
                let step = run.figure.sequence()?.steps.get(*n)?;
                let name = format!("the words of {}", step.id);
                Some(new(name, "sequence.steps", step.span))
            }
            ItemRef::Sequence => Some(new(
                "the sequence".to_owned(),
                "sequence.steps",
                Span::default(),
            )),
            ItemRef::Chart(..) | ItemRef::Box(_) if run.figure.timeline().is_some() => {
                let (name, path, span) = timed(run.figure, item)?;
                Some(new(name, &path, span))
            }
            ItemRef::Chart(chart_name, ..) => {
                let chart = run.figure.charts().named(chart_name)?;
                let name = format!("the label {}", run.figure.report_id(item));
                Some(new(name, &chart.name.path, chart.name.span))
            }
            ItemRef::Box(id) if run.figure.charts().named(id).is_some() => {
                let chart = run.figure.charts().named(id)?;
                let name = format!("chart '{id}'");
                Some(new(name, &chart.name.path, chart.name.span))
            }
            ItemRef::Box(id) => {
                let decl = run.box_decl(id)?;
                let mut party = new(format!("box '{id}'"), &decl.name.path, decl.name.span);
                if !matches!(cause, Cause::Route) {
                    box_override(&mut party, decl, cause);
                }
                Some(party)
            }
            ItemRef::BoxLabel(id) => {
                if let Some(decl) = run.box_decl(id) {
                    let name = format!("the label {} of box '{id}'", quoted(&decl.label.value));
                    let mut party = new(name, &decl.label.path, decl.label.span);
                    // A nudged box takes its texts with it.
                    box_override(&mut party, decl, Cause::Obstacle);
                    return Some(party);
                }
                if let Some(z) = run.figure.decor.zones.iter().find(|z| &z.name.value == id)
                    && let Some(lbl) = &z.label
                {
                    let name = format!("the label {} of zone '{id}'", quoted(&lbl.value));
                    return Some(new(name, &lbl.path, lbl.span));
                }
                None
            }
            ItemRef::BoxNote(id) => {
                if let Some(decl) = run.box_decl(id) {
                    let note = decl.note.as_ref().or(decl.inside.footer.as_ref())?;
                    let name = format!("the note {} of box '{id}'", quoted(&note.value));
                    let mut party = new(name, &note.path, note.span);
                    box_override(&mut party, decl, Cause::Obstacle);
                    return Some(party);
                }
                if let Some(z) = run.figure.decor.zones.iter().find(|z| &z.name.value == id)
                    && let Some(foot) = z.footer.as_ref().or(z.note.as_ref())
                {
                    let name = format!("the footer {} of zone '{id}'", quoted(&foot.value));
                    return Some(new(name, &foot.path, foot.span));
                }
                if let Some(c) = run
                    .figure
                    .decor
                    .callouts
                    .iter()
                    .find(|c| &c.name.value == id)
                {
                    let name =
                        format!("the callout {} on '{}'", quoted(&c.label.value), c.to.value);
                    return Some(new(name, &c.label.path, c.label.span));
                }
                None
            }
            ItemRef::Row(id, row, part) => {
                let decl = run.box_decl(id)?;
                if let Some((said, at)) =
                    decl.inside.table.as_ref().and_then(|t| t.word(row, *part))
                {
                    let name = match part {
                        RowPart::Name => format!("the row {} of box '{id}'", quoted(said)),
                        RowPart::Kind => {
                            format!("the type {} of '{row}' in box '{id}'", quoted(said))
                        }
                        RowPart::Keys => {
                            format!("the key {} of '{row}' in box '{id}'", quoted(said))
                        }
                    };
                    let mut party = new(name, &at.path, at.span);
                    box_override(&mut party, decl, Cause::Obstacle);
                    return Some(party);
                }
                let name = format!("the slot '{row}' of box '{id}'");
                let mut party = new(name, &decl.name.path, decl.name.span);
                box_override(&mut party, decl, Cause::Obstacle);
                Some(party)
            }
            ItemRef::Edge(n) | ItemRef::EdgeMark(n) => {
                let decl = run.figure.edges.get(*n)?;
                let what = if matches!(item, ItemRef::EdgeMark(_)) {
                    "the arrowhead of "
                } else {
                    ""
                };
                let name = format!("{what}{}", Party::edge_name(run, *n)?);
                let mut party = new(name, &run.figure.edge_path(*n), decl.span);
                route_override(&mut party, decl, &Party::edge_id(run, *n)?);
                Some(party)
            }
            ItemRef::EndLabel(n, to) => {
                let decl = run.figure.edges.get(*n)?;
                let label = if *to {
                    decl.labels.to.as_ref()?
                } else {
                    decl.labels.from.as_ref()?
                };
                let key = if *to { "to_label" } else { "from_label" };
                let name = format!(
                    "the {key} {} of {}",
                    quoted(&label.value),
                    Party::edge_name(run, *n)?
                );
                let mut party = new(name, &label.path, label.span);
                party.quoted = quoted(&label.value);
                party.fixed_gap(run, &decl.from.value, &decl.to.value);
                Some(party)
            }
            ItemRef::Key(n, KeyPart::Swatch) => {
                let decl = run.figure.decor.key.get(*n)?;
                let name = format!("key[{n}]");
                Some(new(name.clone(), &name, decl.span))
            }
            ItemRef::Key(n, KeyPart::Label) => {
                let decl = run.figure.decor.key.get(*n)?;
                let name = format!("the label {} of key[{n}]", quoted(&decl.label.value));
                Some(new(name, &decl.label.path, decl.label.span))
            }
            ItemRef::EdgeLabel(n) => {
                let label = run.figure.edges.get(*n)?.labels.main.as_ref()?;
                let name = format!(
                    "the label {} of {}",
                    quoted(&label.value),
                    Party::edge_name(run, *n)?
                );
                let mut party = new(name, &label.path, label.span);
                party.quoted = quoted(&label.value);
                let decl = run.figure.edges.get(*n)?;
                if let Some(offset) = &decl.labels.offset {
                    let id = Party::edge_id(run, *n)?;
                    party.at(
                        offset,
                        format!("label_offset = {} on {id}", point(offset.value)),
                    );
                }
                // A label stands in the gap its edge crosses.
                party.fixed_gap(run, &decl.from.value, &decl.to.value);
                Some(party)
            }
        }
    }

    pub(super) fn at_index(run: &Run, index: usize, cause: Cause) -> Option<Party> {
        let reference = run.reference(index)?;
        let party = Party::of(run, reference, cause)?;
        // A label that goes by its box's name is that container's symbol.
        match (reference, run.item(index)?.role) {
            (ItemRef::Box(id), Role::Label) => Some(party.into_symbol(run, id)),
            _ => Some(party),
        }
    }

    /// The party of a box as its symbol.
    pub(super) fn into_symbol(mut self, run: &Run, id: &Name) -> Party {
        if let Some(symbol) = run.box_decl(id).and_then(|decl| decl.look.symbol.as_ref()) {
            self.name = format!("the symbol of box '{id}'");
            self.path.clone_from(&symbol.path);
            self.span = symbol.span;
        }
        self
    }

    pub(super) fn subject(&self, run: &Run) -> Subject {
        run.figure.subject(Some(&self.item), &self.path, self.span)
    }

    /// Points `party` at a fixed gap between the boxes `a` and `b`, or the boxes that hold
    /// them, when the grid that holds both has one there.
    pub(super) fn fixed_gap(&mut self, run: &Run, a: &Name, b: &Name) {
        let others = run.chain(b);
        let held = run.chain(a).into_iter().find_map(|a| {
            let holder = run.figure.parent_of(a);
            let b = others
                .iter()
                .find(|&&b| run.figure.parent_of(b) == holder)?;
            Some((holder, a, *b))
        });
        let Some((holder, a, b)) = held else { return };
        let container = holder.and_then(|name| run.box_decl(name)?.inside.container.as_ref());
        let grid = container.map_or(&run.figure.grid, |c| &c.grid);
        let areas = grid.areas.value.areas();
        let area = |name: &Name| areas.iter().find(|area| &area.name == name);
        let (Some(a), Some(b)) = (area(a), area(b)) else {
            return;
        };
        let columns = (a.column, a.columns, b.column, b.columns, &grid.column_gaps);
        let rows = (a.row, a.rows, b.row, b.rows, &grid.row_gaps);
        for (at, span, other_at, other_span, specs) in [columns, rows] {
            let (end, other_end) = (at.saturating_add(span), other_at.saturating_add(other_span));
            // The gaps from the end of the nearer box to the start of the farther one.
            let between = if end <= other_at {
                end.saturating_sub(1)..other_at
            } else if other_end <= at {
                other_end.saturating_sub(1)..at
            } else {
                continue;
            };
            let fixed = specs.iter().flatten().enumerate().find_map(|(n, spec)| {
                let TrackSpec::Fixed(size) = spec.value else {
                    return None;
                };
                between.contains(&n).then_some((spec, size))
            });
            if let Some((spec, size)) = fixed {
                let added = format!("{} = {}", spec.path, number(size));
                match &mut self.set_here {
                    Some(set) => *set = format!("{set} and {added}"),
                    None => self.at(spec, added),
                }
                return;
            }
        }
    }

    /// Points `party`, a container, at the padding the figure gives it.
    pub(super) fn fixed_padding(&mut self, run: &Run) {
        let ItemRef::Box(name) = &self.item else {
            return;
        };
        let container = run.box_decl(name).and_then(|d| d.inside.container.as_ref());
        if let Some(padding) = container.and_then(|c| c.grid.padding.as_ref()) {
            let added = format!("padding on '{name}'");
            match &mut self.set_here {
                Some(set) => *set = format!("{set} and {added}"),
                None => self.at(padding, added),
            }
        }
    }

    /// The fixed size of the box that owns a label, on a faulted axis.
    pub(super) fn owner_size(run: &Run, label: &ItemRef, x: bool, y: bool) -> Option<Party> {
        let (ItemRef::BoxLabel(id) | ItemRef::BoxNote(id) | ItemRef::Row(id, ..)) = label else {
            return None;
        };
        let decl = run.box_decl(id)?;
        let item = ItemRef::Box(id.clone());
        let mut party = Party::of(run, &item, Cause::Obstacle)?;
        let sizes = [
            (x, "width", &decl.geometry.width),
            (y, "height", &decl.geometry.height),
        ];
        for (faulted, key, size) in sizes {
            if faulted && let Some(size) = size {
                party.at(size, format!("{key} = {} on '{id}'", number(size.value)));
                return Some(party);
            }
        }
        None
    }
}
