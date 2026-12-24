//! What a figure's math is refused or warned for ([math RFC, "Refusals"]), read off the figure
//! before it is laid out, and the repairs worth trying.
//!
//! [math RFC, "Refusals"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md#refusals

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;
use tympan_model::kit::Kit;
use tympan_model::span::{Located, Span};
use tympan_text::math::{self, Fault, Piece, Refusal};

/// A text of a figure that is drawn.
struct Label<'a> {
    text: &'a Located<String>,
    item: Option<ItemRef>,
}

/// One change of a text that may remove a diagnostic.
pub(crate) struct Repair {
    pub(crate) code: Code,
    pub(crate) path: String,
    pub(crate) span: Span,
    /// The new value as TOML.
    pub(crate) value: String,
}

/// Every text of the figure that may hold math.
fn labels<'a>(figure: &'a Figure) -> Vec<Label<'a>> {
    let mut out = Vec::new();
    let mut add = |text: Option<&'a Located<String>>, item| {
        if let Some(text) = text {
            out.push(Label { text, item });
        }
    };
    add(figure.title.as_ref(), None);
    for decl in &figure.boxes {
        let name = &decl.name.value;
        add(Some(&decl.label), Some(ItemRef::BoxLabel(name.clone())));
        add(decl.note.as_ref(), Some(ItemRef::BoxNote(name.clone())));
    }
    for edge in &figure.edges {
        add(edge.label.as_ref(), None);
        add(edge.from_label.as_ref(), None);
        add(edge.to_label.as_ref(), None);
    }
    if let Some(chart) = figure.chart() {
        add(chart.subtitle.as_ref(), None);
        add(chart.x_title.as_ref(), None);
        add(chart.x_unit.as_ref(), None);
        add(chart.y.title.as_ref(), None);
        add(chart.y.unit.as_ref(), None);
        for series in &chart.series {
            add(series.label.as_ref(), None);
        }
        for level in &chart.lines {
            add(level.label.as_ref(), None);
        }
        for band in &chart.bands {
            add(band.label.as_ref(), None);
        }
        for span in &chart.spans {
            add(span.label.as_ref(), None);
        }
        for range in &chart.ranges {
            add(range.label.as_ref(), None);
        }
        for mark in &chart.marks {
            add(Some(&mark.label), None);
            add(mark.note.as_ref(), None);
        }
    }
    out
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
    if figure.math && kit.math.is_none() {
        let mut diagnostic = Diagnostic::new(
            Code::K008,
            format!(
                "The figure says `math = true` and the kit `{}` has no math font.",
                kit.name
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, "figure.math", Span::default()));
        return (vec![diagnostic], repairs);
    }
    for label in labels {
        let Located { value, span, path } = label.text;
        let said = if figure.math {
            read(value)
        } else if value.contains("$\\") {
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
            let mut diagnostic = Diagnostic::new(code, format!("{path}: {message}"));
            diagnostic
                .subjects
                .push(figure.subject(label.item.as_ref(), path, *span));
            found.push(diagnostic);
            repairs.extend(fixed.into_iter().map(|value| Repair {
                code,
                path: path.clone(),
                span: *span,
                value: quoted(&value),
            }));
        }
    }
    (found, repairs)
}
