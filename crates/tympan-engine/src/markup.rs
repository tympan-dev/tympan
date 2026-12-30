//! Inline markup checks before layout ([code and bold RFC]): unpaired backticks (T007) and
//! `*italic*` in roles without an `italic` font (T008), with repairs worth trying.
//!
//! [code and bold RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-code-and-bold.md

use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{BoxDecl, Figure, SlotRow};
use tympan_model::id::ItemRef;
use tympan_model::kit::{Kit, TextStyle};
use tympan_model::sequence::{Sequence, StepKind};
use tympan_model::span::{Located, Span};
use tympan_model::timeline::Timeline;
use tympan_text::markup::{Fault, check_label, fix_no_italic, fix_unpaired_backticks};

use crate::math::Repair;

/// How a label appears in the TOML source, so a repair formats the replacement accurately.
#[derive(Clone, Copy)]
enum Written {
    /// A TOML string value (quoted).
    Value,
    /// The words at the end of a line in `sequence.steps` (unquoted).
    Words,
    /// Embedded inside a multiline block (e.g. `slots`) where automatic repair is skipped.
    None,
}

/// One label of a figure that recognises inline markup.
struct Label<'a> {
    value: &'a str,
    span: Span,
    path: &'a str,
    item: Option<ItemRef>,
    role: &'a str,
    style: &'a TextStyle,
    written: Written,
}

/// Every label of `figure` that parses inline markup (table row definitions are excluded).
fn labels<'a>(figure: &'a Figure, kit: &'a Kit) -> Vec<Label<'a>> {
    let mut found = Sites {
        out: Vec::new(),
        kit,
    };
    found.add(
        figure.header.title.as_ref(),
        None,
        "title",
        &kit.typography.text.title,
    );
    found.add(
        figure.header.subtitle.as_ref(),
        None,
        "note",
        &kit.typography.text.note,
    );
    found.boxes(figure);
    found.edges(figure);
    for key in &figure.decor.key {
        found.add(Some(&key.label), None, "note", &kit.typography.text.note);
    }
    if let Some(timeline) = figure.timeline() {
        found.timeline(timeline);
    }
    for chart in figure.charts().all() {
        found.chart(chart);
    }
    if let Some(sequence) = figure.sequence() {
        found.sequence(sequence);
    }
    push_surface_v2_labels(figure, kit, &mut found.out);
    found.out
}

/// The labels collected so far.
struct Sites<'a> {
    out: Vec<Label<'a>>,
    kit: &'a Kit,
}

impl<'a> Sites<'a> {
    fn add(
        &mut self,
        text: Option<&'a Located<String>>,
        item: Option<ItemRef>,
        role: &'a str,
        style: &'a TextStyle,
    ) {
        if let Some(text) = text {
            self.out.push(Label {
                value: &text.value,
                span: text.span,
                path: &text.path,
                item,
                role,
                style,
                written: Written::Value,
            });
        }
    }

    /// The kit's role `name` where it has one, else the fallback.
    fn named(
        &self,
        name: Option<&'a str>,
        fallback_role: &'a str,
        fallback: &'a TextStyle,
    ) -> (&'a str, &'a TextStyle) {
        name.and_then(|n| self.kit.text_style(n).map(|s| (n, s)))
            .unwrap_or((fallback_role, fallback))
    }

    fn boxes(&mut self, figure: &'a Figure) {
        let kit = self.kit;
        let sequence = figure.sequence();
        let boxes: &'a [BoxDecl] = sequence.map_or(&figure.boxes, |s| &s.participants);
        for decl in boxes {
            if decl.is_chart {
                continue;
            }
            let name = &decl.name.value;
            let (default_role, default_style) = if decl.inside.container.is_some() {
                ("group", &kit.typography.text.group)
            } else if decl.inside.table.is_some() {
                ("box", &kit.boxes.table.head_text)
            } else {
                ("box", &kit.typography.text.label)
            };
            let (role, style) = self.named(
                decl.look.text.as_ref().map(|t| t.value.as_str()),
                default_role,
                default_style,
            );
            if decl.label.span != decl.name.span {
                self.add(
                    Some(&decl.label),
                    Some(ItemRef::BoxLabel(name.clone())),
                    role,
                    style,
                );
            }
            self.add(
                decl.note.as_ref(),
                Some(ItemRef::BoxNote(name.clone())),
                "note",
                &kit.typography.text.note,
            );
        }
    }

    fn edges(&mut self, figure: &'a Figure) {
        let kit = self.kit;
        for edge in &figure.edges {
            let (role, style) = self.named(
                edge.labels.role.as_ref().map(|t| t.value.as_str()),
                "edge",
                &kit.typography.text.edge,
            );
            self.add(edge.labels.main.as_ref(), None, role, style);
            self.add(edge.labels.from.as_ref(), None, role, style);
            self.add(edge.labels.to.as_ref(), None, role, style);
        }
    }

    fn timeline(&mut self, timeline: &'a Timeline) {
        let kit = self.kit;
        self.add(
            timeline.subtitle.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        self.add(
            timeline.axis.title.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        for lane in &timeline.lanes {
            self.add(Some(&lane.name), None, "edge", &kit.typography.text.edge);
        }
        for item in &timeline.items {
            self.add(Some(&item.label), None, "edge", &kit.typography.text.edge);
        }
        for day in &timeline.lines {
            self.add(day.label.as_ref(), None, "edge", &kit.typography.text.edge);
        }
        for band in &timeline.bands {
            self.add(band.label.as_ref(), None, "edge", &kit.typography.text.edge);
        }
    }

    fn chart(&mut self, chart: &'a Chart) {
        let kit = self.kit;
        self.add(
            chart.subtitle.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        self.add(
            chart.x.title.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        self.add(
            chart.x.unit.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        self.add(
            chart.y.title.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        self.add(
            chart.y.unit.as_ref(),
            None,
            "note",
            &kit.typography.text.note,
        );
        for series in &chart.series {
            self.add(
                series.label.as_ref(),
                None,
                "edge",
                &kit.typography.text.edge,
            );
        }
        for level in &chart.overlays.lines {
            self.add(
                level.label.as_ref(),
                None,
                "note",
                &kit.typography.text.note,
            );
        }
        for band in &chart.overlays.bands {
            self.add(band.label.as_ref(), None, "note", &kit.typography.text.note);
        }
        for span in &chart.overlays.spans {
            self.add(span.label.as_ref(), None, "note", &kit.typography.text.note);
        }
        for range in &chart.overlays.ranges {
            self.add(
                range.label.as_ref(),
                None,
                "note",
                &kit.typography.text.note,
            );
        }
        for mark in &chart.overlays.marks {
            self.add(Some(&mark.label), None, "edge", &kit.typography.text.edge);
            self.add(mark.note.as_ref(), None, "note", &kit.typography.text.note);
        }
        if let Some(waffle) = &chart.waffle {
            for part in &waffle.parts {
                self.add(Some(&part.label), None, "note", &kit.typography.text.note);
            }
        }
    }

    fn sequence(&mut self, sequence: &'a Sequence) {
        let kit = self.kit;
        for (idx, step) in sequence.steps.iter().enumerate() {
            let words = match &step.kind {
                StepKind::Message(message) => &message.words,
                StepKind::Open { words, .. }
                | StepKind::Else { words }
                | StepKind::Note { words, .. }
                | StepKind::Gap { words } => words,
                StepKind::End => continue,
            };
            self.out.push(Label {
                value: words,
                span: step.span,
                path: "sequence.steps",
                item: Some(ItemRef::Step(idx)),
                role: "edge",
                style: &kit.typography.text.edge,
                written: Written::Words,
            });
        }
    }
}

/// Adds Surface v2 text sites (`box.footer`, `slots`, `zones`, `callouts`, `key_card.title`).
fn push_surface_v2_labels<'a>(figure: &'a Figure, kit: &'a Kit, out: &mut Vec<Label<'a>>) {
    let mut add = |text: Option<&'a Located<String>>,
                   item: Option<ItemRef>,
                   role: &'a str,
                   style: &'a TextStyle,
                   written: Written| {
        if let Some(text) = text {
            out.push(Label {
                value: &text.value,
                span: text.span,
                path: &text.path,
                item,
                role,
                style,
                written,
            });
        }
    };
    for decl in &figure.boxes {
        let name = &decl.name.value;
        add(
            decl.inside.footer.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            "note",
            &kit.typography.text.note,
            Written::Value,
        );
        if let Some(slots) = &decl.inside.slots {
            for row in &slots.rows {
                match &row.value {
                    SlotRow::Item { label, meta, .. } => {
                        add(
                            Some(label),
                            None,
                            "box",
                            &kit.typography.text.label,
                            Written::None,
                        );
                        add(
                            meta.as_ref(),
                            None,
                            "note",
                            &kit.typography.text.note,
                            Written::None,
                        );
                    }
                    SlotRow::Ellipsis(text) => {
                        add(
                            Some(text),
                            None,
                            "note",
                            &kit.typography.text.note,
                            Written::None,
                        );
                    }
                    SlotRow::Divider => {}
                }
            }
        }
    }
    for zone in &figure.decor.zones {
        let name = &zone.name.value;
        add(
            zone.label.as_ref(),
            Some(ItemRef::BoxLabel(name.clone())),
            "group",
            &kit.typography.text.group,
            Written::Value,
        );
        add(
            zone.note.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            "note",
            &kit.typography.text.note,
            Written::Value,
        );
        add(
            zone.footer.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            "note",
            &kit.typography.text.note,
            Written::Value,
        );
    }
    for callout in &figure.decor.callouts {
        let name = &callout.name.value;
        add(
            Some(&callout.label),
            Some(ItemRef::BoxNote(name.clone())),
            "note",
            &kit.typography.text.note,
            Written::Value,
        );
        add(
            callout.note.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            "note",
            &kit.typography.text.note,
            Written::Value,
        );
    }
    add(
        figure.decor.key_card.title.as_ref(),
        None,
        "group",
        &kit.typography.text.group,
        Written::Value,
    );
}

/// `value` as a TOML string: literal where it can be, so that a backslash stays one.
fn quoted(value: &str) -> String {
    if !value.contains('\'') && !value.chars().any(char::is_control) {
        return format!("'{value}'");
    }
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Formats `fixed` as the replacement text for `label`'s span in `source`.
fn replacement(source: &str, label: &Label<'_>, fixed: &str) -> Option<String> {
    match label.written {
        Written::Value => Some(quoted(fixed)),
        Written::Words => {
            let there = source.get(label.span.start()..label.span.end())?;
            let head = there.strip_suffix(&label.value.replace('\n', "\\n"))?;
            Some(format!("{head}{}", fixed.replace('\n', "\\n")))
        }
        Written::None => None,
    }
}

/// The diagnostics of the figure's inline markup under `kit`, and the repairs worth trying.
pub(crate) fn check(figure: &Figure, kit: &Kit) -> (Vec<Diagnostic>, Vec<Repair>) {
    let mut found = Vec::new();
    let mut repairs = Vec::new();
    let source = figure.source.lines.source();
    for label in labels(figure, kit) {
        let faults = check_label(
            label.value,
            figure.settings.math,
            label.style.italic.is_some(),
        );
        if faults.is_empty() {
            continue;
        }
        let mut backticks = Vec::new();
        let mut italics = Vec::new();
        for fault in faults {
            match fault {
                Fault::UnpairedBacktick { at } => backticks.push(at),
                Fault::NoItalicFont {
                    start,
                    end,
                    inside_bold,
                } => italics.push((start, end, inside_bold)),
            }
        }
        if !backticks.is_empty() {
            let mut diagnostic = Diagnostic::new(
                Code::T007,
                format!(
                    "{}: unpaired backtick '`'; close the code span on the same line, or \
                     write `\\`` for a literal backtick.",
                    label.path
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(label.item.as_ref(), label.path, label.span));
            found.push(diagnostic);
            let fixed = fix_unpaired_backticks(label.value, &backticks);
            if let Some(value) = replacement(source, &label, &fixed) {
                repairs.push(Repair {
                    code: Code::T007,
                    path: label.path.to_owned(),
                    span: label.span,
                    value,
                });
            }
        }
        if !italics.is_empty() {
            let mut diagnostic = Diagnostic::new(
                Code::T008,
                format!(
                    "{}: inline italic `*...*` cannot be set because text role `{}` has no \
                     `italic` font; use `**...**` for bold or `\\*` for a literal asterisk.",
                    label.path, label.role
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(label.item.as_ref(), label.path, label.span));
            found.push(diagnostic);
            let fixed = fix_no_italic(label.value, &italics);
            if let Some(value) = replacement(source, &label, &fixed) {
                repairs.push(Repair {
                    code: Code::T008,
                    path: label.path.to_owned(),
                    span: label.span,
                    value,
                });
            }
        }
    }
    (found, repairs)
}
