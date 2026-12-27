//! The labels of a figure as a fix may break them into lines, and the search for the fewest
//! breaks that cure a finding. Nothing here runs the figure: the caller says of each candidate
//! whether it cures (hard rule 8). The words do not change: a space becomes a break.

use std::collections::BTreeSet;

use tympan_model::breaks;
use tympan_model::figure::{BoxDecl, Figure};
use tympan_model::kit::{Kit, TextStyle};
use tympan_model::sequence::StepKind;
use tympan_model::span::Span;
use tympan_model::text::Measure;

/// The most lines a fix adds to one label.
pub(crate) const MORE: usize = 3;
/// The most labels, the widest, that one fix looks at.
pub(crate) const MOST: usize = 16;

/// A label of the figure as it stands, not yet measured.
struct Said<'a> {
    path: &'a str,
    span: Span,
    written: Written<'a>,
    style: &'a TextStyle,
}

/// A label that can be broken.
pub(crate) struct Label {
    pub(crate) path: String,
    /// The bytes of the source that a fix replaces.
    pub(crate) span: Span,
    /// What takes their place with one more line, with two more, and so on.
    pub(crate) broken: Vec<String>,
}

/// What a label is, as text of the source.
#[derive(Clone, Copy)]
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

/// `said` broken, `None` where it cannot be.
fn label(said: &Said<'_>, math: bool, fonts: &dyn Measure, source: &str) -> Option<Label> {
    let mut width = |line: &str| width(fonts, line, said.style);
    let there = source.get(said.span.start()..said.span.end())?;
    // A line of `steps` ends with its words as written; a value is a string.
    let (text, head) = match said.written {
        Written::Value(text) => (text, there.starts_with(['"', '\'']).then_some("")?),
        Written::Words(words) => (words, there.strip_suffix(&words.replace('\n', "\\n"))?),
    };
    let broken: Vec<String> = breaks::balanced(text, math, MORE, &mut width)
        .into_iter()
        .map(|at| {
            let new = with_breaks(text, &at);
            match said.written {
                Written::Value(_) => quoted(&new),
                Written::Words(_) => format!("{head}{}", new.replace('\n', "\\n")),
            }
        })
        .collect();
    (!broken.is_empty()).then(|| Label {
        path: said.path.to_owned(),
        span: said.span,
        broken,
    })
}

fn width(fonts: &dyn Measure, line: &str, style: &TextStyle) -> Option<i32> {
    fonts.shape(line, style).ok().map(|line| line.advance)
}

/// Every label of the figure. A chart's are placed by Tympan and are not here.
fn said<'a>(figure: &'a Figure, kit: &'a Kit) -> Vec<Said<'a>> {
    if figure.chart().is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut add = |path: &'a str, span: Span, written: Written<'a>, style: &'a TextStyle| {
        out.push(Said {
            path,
            span,
            written,
            style,
        });
    };
    if let Some(title) = &figure.title {
        let written = Written::Value(&title.value);
        add(&title.path, title.span, written, &kit.text.title);
    }
    let named = |name: Option<&str>, default: &'a TextStyle| {
        name.and_then(|n| kit.text_style(n)).unwrap_or(default)
    };
    let sequence = figure.sequence();
    let boxes: &'a [BoxDecl] = sequence.map_or(&figure.boxes, |s| &s.participants);
    for decl in boxes {
        if decl.is_chart {
            continue;
        }
        let default = if decl.container.is_some() {
            &kit.text.group
        } else if decl.table.is_some() {
            &kit.table.head_text
        } else {
            &kit.text.label
        };
        let style = named(decl.text.as_ref().map(|t| t.value.as_str()), default);
        if decl.label.span != decl.name.span {
            let written = Written::Value(&decl.label.value);
            add(&decl.label.path, decl.label.span, written, style);
        }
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
    out
}

/// The labels of a timeline. They are broken only where one is too long for its place: they
/// decide nothing of how wide it is drawn.
fn timed<'a>(figure: &'a Figure, kit: &'a Kit) -> Vec<Said<'a>> {
    let Some(timeline) = figure.timeline() else {
        return Vec::new();
    };
    let items = timeline.items.iter().map(|item| &item.label);
    let lines = timeline.lines.iter().filter_map(|l| l.label.as_ref());
    let bands = timeline.bands.iter().filter_map(|b| b.label.as_ref());
    items
        .chain(lines)
        .chain(bands)
        .map(|label| Said {
            path: &label.path,
            span: label.span,
            written: Written::Value(&label.value),
            // The names of lines and bands are bold, which moves no break worth the name.
            style: &kit.text.edge,
        })
        .collect()
}

/// The labels a fix may break, broken, the widest first as they stand: of those at the paths
/// `only` names, or of all, the [`MOST`] widest. Only these are broken, so the work is bounded
/// whatever the figure holds. More than [`MOST`] named are not all reached by one fix, so then
/// there are none.
pub(crate) fn labels(
    figure: &Figure,
    kit: &Kit,
    fonts: &dyn Measure,
    source: &str,
    only: Option<&BTreeSet<&str>>,
) -> Vec<Label> {
    if only.is_some_and(|only| only.len() > MOST) {
        return Vec::new();
    }
    let timed = only.map_or_else(Vec::new, |_| timed(figure, kit));
    let mut widest: Vec<(i32, Said<'_>)> = said(figure, kit)
        .into_iter()
        .chain(timed)
        .filter(|said| only.is_none_or(|only| only.contains(said.path)))
        .map(|said| {
            let (Written::Value(text) | Written::Words(text)) = said.written;
            let lines = text.split('\n');
            let wide = lines
                .filter_map(|line| width(fonts, line, said.style))
                .max();
            (wide.unwrap_or(0), said)
        })
        .collect();
    widest.sort_by(|(a, x), (b, y)| b.cmp(a).then(x.span.cmp(&y.span)));
    widest
        .iter()
        .take(MOST)
        .filter_map(|(_, said)| label(said, figure.math, fonts, source))
        .collect()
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
