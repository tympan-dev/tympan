//! The labels of a figure as a fix may break them into lines, and the search for the fewest
//! breaks that cure a finding. Nothing here runs the figure: the caller says of each candidate
//! whether it cures (hard rule 8). The words do not change: a space becomes a break.

use tympan_model::breaks;
use tympan_model::figure::{BoxDecl, Figure};
use tympan_model::kit::{Kit, TextStyle};
use tympan_model::sequence::StepKind;
use tympan_model::span::Span;
use tympan_model::text::Measure;

/// The most lines a fix adds to one label.
const MORE: usize = 3;
/// The most labels, the widest, that one fix looks at.
const MOST: usize = 16;

/// A label that can be broken.
pub(crate) struct Label {
    pub(crate) path: String,
    /// The bytes of the source that a fix replaces.
    pub(crate) span: Span,
    /// What takes their place with one more line, with two more, and so on.
    pub(crate) broken: Vec<String>,
    /// Its widest line.
    width: i32,
}

/// What a label is, as text of the source.
enum Written<'a> {
    /// The value of a key.
    Value(&'a str),
    /// The words at the end of a line of a sequence's `steps`.
    Words(&'a str),
}

/// `value` as a TOML basic string.
fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\t' => out.push('\t'),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `text` with a break at each of the offsets, a space each.
fn with_breaks(text: &str, at: &[usize]) -> String {
    text.char_indices()
        .map(|(i, c)| if at.contains(&i) { '\n' } else { c })
        .collect()
}

/// What measuring a label takes.
struct Of<'a> {
    math: bool,
    fonts: &'a dyn Measure,
    source: &'a str,
}

fn label(
    of: &Of<'_>,
    path: &str,
    span: Span,
    written: &Written<'_>,
    style: &TextStyle,
) -> Option<Label> {
    let Of {
        math,
        fonts,
        source,
    } = *of;
    let mut width = |line: &str| fonts.shape(line, style).ok().map(|line| line.advance);
    let text = match written {
        Written::Value(text) | Written::Words(text) => *text,
    };
    let there = source.get(span.start()..span.end())?;
    // A line of `steps` ends with its words as written; a value is a string.
    let head = match written {
        Written::Value(_) => there.starts_with(['"', '\'']).then_some("")?,
        Written::Words(words) => there.strip_suffix(&words.replace('\n', "\\n"))?,
    };
    let mut broken = Vec::new();
    for more in 1..=MORE {
        let Some(at) = breaks::balanced(text, math, more, &mut width) else {
            break;
        };
        let new = with_breaks(text, &at);
        broken.push(match written {
            Written::Value(_) => quoted(&new),
            Written::Words(_) => format!("{head}{}", new.replace('\n', "\\n")),
        });
    }
    let widest = text
        .split('\n')
        .map(|line| width(line).unwrap_or(0))
        .max()?;
    (!broken.is_empty()).then(|| Label {
        path: path.to_owned(),
        span,
        broken,
        width: widest,
    })
}

/// The labels of `figure` that hold a space to break at, the widest first. A chart's are placed
/// by Tympan and are not here.
pub(crate) fn labels(figure: &Figure, kit: &Kit, fonts: &dyn Measure, source: &str) -> Vec<Label> {
    if figure.chart().is_some() {
        return Vec::new();
    }
    let of = Of {
        math: figure.math,
        fonts,
        source,
    };
    let mut out = Vec::new();
    let mut add = |path: &str, span: Span, written: Written<'_>, style: &TextStyle| {
        out.extend(label(&of, path, span, &written, style));
    };
    if let Some(title) = &figure.title {
        let written = Written::Value(&title.value);
        add(&title.path, title.span, written, &kit.text.title);
    }
    let named =
        |name: Option<&str>, default| name.and_then(|n| kit.text_style(n)).unwrap_or(default);
    let sequence = figure.sequence();
    let boxes: &[BoxDecl] = sequence.map_or(&figure.boxes, |s| &s.participants);
    for decl in boxes {
        let default = if decl.container.is_some() {
            &kit.text.group
        } else if decl.table.is_some() {
            &kit.table.head_text
        } else {
            &kit.text.label
        };
        let style = named(decl.text.as_ref().map(|t| t.value.as_str()), default);
        let written = Written::Value(&decl.label.value);
        add(&decl.label.path, decl.label.span, written, style);
        if let Some(note) = &decl.note {
            add(
                &note.path,
                note.span,
                Written::Value(&note.value),
                &kit.text.note,
            );
        }
    }
    for edge in &figure.edges {
        let style = named(edge.text.as_ref().map(|t| t.value.as_str()), &kit.text.edge);
        for said in [&edge.label, &edge.from_label, &edge.to_label]
            .into_iter()
            .flatten()
        {
            add(&said.path, said.span, Written::Value(&said.value), style);
        }
    }
    for step in sequence.iter().flat_map(|s| &s.steps) {
        let words = match &step.kind {
            StepKind::Message(message) => &message.words,
            StepKind::Open { words, .. }
            | StepKind::Else { words }
            | StepKind::Note { words, .. }
            | StepKind::Gap { words } => words,
            StepKind::End => continue,
        };
        add(
            "sequence.steps",
            step.span,
            Written::Words(words),
            &kit.text.edge,
        );
    }
    out.sort_by(|a, b| b.width.cmp(&a.width).then(a.span.cmp(&b.span)));
    out
}

/// Labels, and how many lines each gets.
pub(crate) type Chosen<'a> = Vec<(&'a Label, usize)>;

/// The fewest labels, the widest, and the fewest lines of each, that `cures` accepts. `cures`
/// runs one candidate and is `None` when no more may be run: then nothing is offered, so that no
/// label is named that need not be. The last candidate it accepted is the one returned.
pub(crate) fn search<'a>(
    labels: &[&'a Label],
    cures: &mut dyn FnMut(&Chosen<'a>) -> Option<bool>,
) -> Option<Chosen<'a>> {
    let widest: Chosen<'a> = labels.iter().take(MOST).map(|&l| (l, 1)).collect();
    for more in 1..=MORE {
        let all: Chosen<'a> = widest
            .iter()
            .map(|&(l, _)| (l, more.min(l.broken.len())))
            .collect();
        if all.is_empty() || !cures(&all)? {
            continue;
        }
        // The fewest of the widest.
        let first = |n| all.iter().take(n).copied().collect::<Chosen<'a>>();
        let (mut low, mut high) = (1, all.len());
        while low < high {
            let mid = low.midpoint(high);
            if cures(&first(mid))? {
                high = mid;
            } else {
                low = mid.saturating_add(1);
            }
        }
        let mut chosen = first(high);
        // Of those, any that the others do without.
        for n in (0..high.saturating_sub(1)).rev() {
            let mut without = chosen.clone();
            without.remove(n);
            if cures(&without)? {
                chosen = without;
            }
        }
        // And no more lines than each needs.
        for n in (0..chosen.len()).rev() {
            loop {
                let mut less = chosen.clone();
                let Some((_, lines)) = less.get_mut(n).filter(|(_, lines)| *lines > 1) else {
                    break;
                };
                *lines = lines.saturating_sub(1);
                if !cures(&less)? {
                    break;
                }
                chosen = less;
            }
        }
        return Some(chosen);
    }
    None
}
