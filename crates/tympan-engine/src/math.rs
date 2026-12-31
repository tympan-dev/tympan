//! What a figure's math is refused or warned for ([math RFC, "Refusals"]), read off the figure
//! before it is laid out, and the repairs worth trying.
//!
//! [math RFC, "Refusals"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md#refusals

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Figure, SlotRow};
use tympan_model::id::ItemRef;
use tympan_model::kit::Kit;
use tympan_model::sequence::StepKind;
use tympan_model::span::{Located, Span};
use tympan_text::math::{self, Fault, Piece, Refusal};

/// A text of a figure that is drawn.
struct Label<'a> {
    value: &'a str,
    span: Span,
    path: &'a str,
    item: Option<ItemRef>,
    repairable: bool,
}

/// One change of a text that may remove a diagnostic.
pub(crate) struct Repair {
    pub(crate) code: Code,
    pub(crate) path: String,
    pub(crate) span: Span,
    /// The new value as TOML.
    pub(crate) value: String,
}

fn push_loc<'a>(
    out: &mut Vec<Label<'a>>,
    text: Option<&'a Located<String>>,
    item: Option<ItemRef>,
    repairable: bool,
) {
    if let Some(text) = text {
        out.push(Label {
            value: &text.value,
            span: text.span,
            path: &text.path,
            item,
            repairable,
        });
    }
}

/// Every text of the figure that may hold math.
fn labels<'a>(figure: &'a Figure) -> Vec<Label<'a>> {
    let mut out = Vec::new();
    push_loc(&mut out, figure.header.title.as_ref(), None, true);
    push_loc(&mut out, figure.header.subtitle.as_ref(), None, true);
    diagram_labels(figure, &mut out);
    chart_labels(figure, &mut out);
    sequence_and_timeline_labels(figure, &mut out);
    out
}

fn diagram_labels<'a>(figure: &'a Figure, out: &mut Vec<Label<'a>>) {
    for decl in &figure.boxes {
        let name = &decl.name.value;
        push_loc(
            out,
            Some(&decl.label),
            Some(ItemRef::BoxLabel(name.clone())),
            true,
        );
        push_loc(
            out,
            decl.note.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            true,
        );
        push_loc(
            out,
            decl.inside.footer.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            true,
        );
        if let Some(slots) = &decl.inside.slots {
            for row in &slots.rows {
                match &row.value {
                    SlotRow::Item { label, meta, .. } => {
                        push_loc(out, Some(label), None, false);
                        push_loc(out, meta.as_ref(), None, false);
                    }
                    SlotRow::Ellipsis(text) => push_loc(out, Some(text), None, false),
                    SlotRow::Divider => {}
                }
            }
        }
    }
    for edge in &figure.edges {
        push_loc(out, edge.labels.main.as_ref(), None, true);
        push_loc(out, edge.labels.from.as_ref(), None, true);
        push_loc(out, edge.labels.to.as_ref(), None, true);
    }
    for zone in &figure.decor.zones {
        let name = &zone.name.value;
        push_loc(
            out,
            zone.label.as_ref(),
            Some(ItemRef::BoxLabel(name.clone())),
            true,
        );
        push_loc(
            out,
            zone.note.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            true,
        );
        push_loc(
            out,
            zone.footer.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            true,
        );
    }
    for callout in &figure.decor.callouts {
        let name = &callout.name.value;
        push_loc(
            out,
            Some(&callout.label),
            Some(ItemRef::BoxNote(name.clone())),
            true,
        );
        push_loc(
            out,
            callout.note.as_ref(),
            Some(ItemRef::BoxNote(name.clone())),
            true,
        );
    }
    push_loc(out, figure.decor.key_card.title.as_ref(), None, true);
    for key in &figure.decor.key {
        push_loc(out, Some(&key.label), None, true);
    }
}

fn chart_labels<'a>(figure: &'a Figure, out: &mut Vec<Label<'a>>) {
    for chart in figure.charts().all() {
        push_loc(out, chart.subtitle.as_ref(), None, true);
        push_loc(out, chart.source.as_ref(), None, true);
        push_loc(out, chart.x.title.as_ref(), None, true);
        push_loc(out, chart.x.unit.as_ref(), None, true);
        push_loc(out, chart.y.title.as_ref(), None, true);
        push_loc(out, chart.y.unit.as_ref(), None, true);
        for series in &chart.series {
            push_loc(out, series.label.as_ref(), None, true);
        }
        for level in &chart.overlays.lines {
            push_loc(out, level.label.as_ref(), None, true);
        }
        for band in &chart.overlays.bands {
            push_loc(out, band.label.as_ref(), None, true);
        }
        for span in &chart.overlays.spans {
            push_loc(out, span.label.as_ref(), None, true);
        }
        for range in &chart.overlays.ranges {
            push_loc(out, range.label.as_ref(), None, true);
        }
        for mark in &chart.overlays.marks {
            push_loc(out, Some(&mark.label), None, true);
            push_loc(out, mark.note.as_ref(), None, true);
        }
        if let Some(waffle) = &chart.waffle {
            for part in &waffle.parts {
                push_loc(out, Some(&part.label), None, true);
            }
        }
    }
}

fn sequence_and_timeline_labels<'a>(figure: &'a Figure, out: &mut Vec<Label<'a>>) {
    if let Some(timeline) = figure.timeline() {
        push_loc(out, timeline.subtitle.as_ref(), None, true);
        push_loc(out, timeline.axis.title.as_ref(), None, true);
        for lane in &timeline.lanes {
            push_loc(out, Some(&lane.name), None, true);
        }
        for item in &timeline.items {
            push_loc(out, Some(&item.label), None, true);
        }
        for day in &timeline.lines {
            push_loc(out, day.label.as_ref(), None, true);
        }
        for band in &timeline.bands {
            push_loc(out, band.label.as_ref(), None, true);
        }
    }
    if let Some(sequence) = figure.sequence() {
        for decl in &sequence.participants {
            let name = &decl.name.value;
            if decl.label.span != decl.name.span {
                push_loc(
                    out,
                    Some(&decl.label),
                    Some(ItemRef::BoxLabel(name.clone())),
                    true,
                );
            }
            push_loc(
                out,
                decl.note.as_ref(),
                Some(ItemRef::BoxNote(name.clone())),
                true,
            );
        }
        for (idx, step) in sequence.steps.iter().enumerate() {
            let words = match &step.kind {
                StepKind::Message(m) => &m.words,
                StepKind::Open { words, .. }
                | StepKind::Else { words }
                | StepKind::Note { words, .. }
                | StepKind::Gap { words } => words,
                StepKind::End => continue,
            };
            if !words.is_empty() {
                out.push(Label {
                    value: words,
                    span: step.words_span.unwrap_or(step.span),
                    path: "sequence.steps",
                    item: Some(ItemRef::Step(idx)),
                    repairable: false,
                });
            }
        }
    }
}

fn code_of(fault: Fault) -> Code {
    match fault {
        Fault::UnknownCommand => Code::T002,
        Fault::Unsupported(_) => Code::T003,
        Fault::Unbalanced
        | Fault::DoubleScript
        | Fault::Argument
        | Fault::TooLarge
        | Fault::Fence
        | Fault::Limits => Code::T004,
        Fault::Bare | Fault::Unpaired | Fault::Display => Code::T005,
        Fault::Control => Code::T006,
    }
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

/// The label a basic TOML string lost its backslashes from: between dollars, each control
/// character an escape makes is written out again.
fn unescaped(label: &str) -> Option<String> {
    let mut out = String::with_capacity(label.len());
    let (mut inside, mut escaped) = (false, false);
    for c in label.chars() {
        if c == '$' && !escaped {
            inside = !inside;
        }
        let written = match c {
            '\u{8}' => Some("\\b"),
            '\t' => Some("\\t"),
            '\n' => Some("\\n"),
            '\u{c}' => Some("\\f"),
            '\r' => Some("\\r"),
            _ => None,
        };
        match written {
            Some(written) if inside => out.push_str(written),
            _ if inside && c.is_control() => return None,
            _ => out.push(c),
        }
        escaped = c == '\\' && !escaped;
    }
    Some(out)
}

/// What one label of a figure with math is refused or warned for, with the repairs.
fn read(label: &str) -> Vec<(Code, String, Vec<String>)> {
    let refused = |refusal: &Refusal, text: &str, fixed: Option<String>| {
        let code = code_of(refusal.fault);
        (code, refusal.message(text), fixed.into_iter().collect())
    };
    let pieces = match math::split(label) {
        Ok(pieces) => pieces,
        Err(refusal) => {
            // The one repair of a control character is the label's, not the parser's.
            let fixed = if refusal.fault == Fault::Control {
                unescaped(label)
            } else {
                refusal.fix(label)
            };
            return vec![refused(&refusal, label, fixed)];
        }
    };
    let mut found = Vec::new();
    for piece in pieces {
        let Piece::Math { at, source } = piece else {
            continue;
        };
        // `label` with the formula replaced.
        let with = |formula: &str| {
            let mut whole = label.to_owned();
            whole.replace_range(at..at.saturating_add(source.len()), formula);
            whole
        };
        match math::words(source) {
            Err(refusal) => {
                let fixed = refusal.fix(source).map(|formula| with(&formula));
                found.push(refused(&refusal, source, fixed));
            }
            Ok(words) if !words.is_empty() => {
                let named: Vec<String> = words
                    .iter()
                    .filter_map(|word| source.get(word.clone()))
                    .map(|word| format!("`{word}`"))
                    .collect();
                let mut upright = source.to_owned();
                for word in words.iter().rev() {
                    if let Some(letters) = source.get(word.clone()) {
                        upright.replace_range(word.clone(), &format!("\\mathrm{{{letters}}}"));
                    }
                }
                let mut fixed = vec![with(&upright), label.replace('$', "\\$")];
                // A formula that ends in a space is most likely two sums of money.
                if source.ends_with(' ') {
                    fixed.reverse();
                }
                found.push((
                    Code::W012,
                    format!(
                        "{} is set as a product of variables; write a word as `\\mathrm{{..}}`, \
                         or `\\$` for a dollar sign that is money.",
                        named.join(" and ")
                    ),
                    fixed,
                ));
            }
            Ok(_) => {}
        }
    }
    found
}

/// The diagnostics of the figure's math under `kit`, and the repairs worth trying.
pub(crate) fn check(figure: &Figure, kit: &Kit) -> (Vec<Diagnostic>, Vec<Repair>) {
    let mut found = Vec::new();
    let mut repairs = Vec::new();
    let labels = labels(figure);
    if figure.settings.math && kit.typography.math.is_none() {
        let mut diagnostic = Diagnostic::new(
            Code::K008,
            format!(
                "The figure says `math = true` and the kit `{}` has no math font.",
                kit.identity.name
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, "figure.math", Span::default()));
        return (vec![diagnostic], repairs);
    }
    for label in labels {
        let said = if figure.settings.math {
            read(label.value)
        } else if label.value.contains("$\\") {
            vec![(
                Code::W013,
                "holds `$\\` and is drawn as written; `math = true` in [figure] sets math."
                    .to_owned(),
                Vec::new(),
            )]
        } else {
            Vec::new()
        };
        for (code, message, fixed) in said {
            let mut diagnostic = Diagnostic::new(code, format!("{}: {message}", label.path));
            diagnostic
                .subjects
                .push(figure.subject(label.item.as_ref(), label.path, label.span));
            found.push(diagnostic);
            if label.repairable {
                repairs.extend(fixed.into_iter().map(|value| Repair {
                    code,
                    path: label.path.to_owned(),
                    span: label.span,
                    value: quoted(&value),
                }));
            }
        }
    }
    (found, repairs)
}
