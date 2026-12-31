//! The words and the boxes, measured.

use std::borrow::Cow;

use tympan_model::breaks;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{BoxDecl, Figure};
use tympan_model::geom::Rect;
use tympan_model::id::{FigurePart, ItemRef, Name};
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Rgb8, Symbol, TextStyle};
use tympan_model::outline::BoxShape;
use tympan_model::sequence::{Sequence, StepKind};
use tympan_model::span::Located;
use tympan_model::text::{Line, Measure, TextError};

use crate::{add, even_up, half, sub};

/// The least width of a participant's box, so that a short name is not a tag.
const LEAST_WIDTH: i32 = 72 * 1024;
/// Between a symbol and its words, at least.
const LEAST_SYMBOL_GAP: i32 = 6 * 1024;

/// Lines of one text, set one under another.
#[derive(Default)]
pub(crate) struct Words {
    pub lines: Vec<(Line, i32)>,
    pub line_height: i32,
    /// The widest line.
    pub width: i32,
    pub height: i32,
}

fn wrapped<'a>(
    text: &'a str,
    math: bool,
    limit: Option<i32>,
    style: &TextStyle,
    measure: &dyn Measure,
) -> Cow<'a, str> {
    let Some(limit) = limit else {
        return Cow::Borrowed(text);
    };
    if text.is_empty() || text.contains('\n') {
        return Cow::Borrowed(text);
    }
    let mut line_width = |line: &str| measure.shape(line, style).ok().map(|l| l.advance);
    Cow::Owned(breaks::wrap_to(text, math, limit, &mut line_width))
}

impl Words {
    fn of(text: &str, style: &TextStyle, measure: &dyn Measure) -> Result<Words, TextError> {
        let shaped = if text.is_empty() {
            Vec::new()
        } else {
            measure.shape_lines(text, style)?
        };
        let mut words = Words {
            lines: Vec::new(),
            line_height: style.line_height,
            width: 0,
            height: 0,
        };
        for line in shaped {
            // A formula taller than its line opens the line box, as in any label.
            let tall = add(style.line_height, add(line.over, line.under));
            words.width = words.width.max(line.advance);
            words.height = add(words.height, tall);
            words.lines.push((line, tall));
        }
        Ok(words)
    }
}

/// A participant's box.
pub(crate) struct Head<'a> {
    pub decl: &'a BoxDecl,
    pub style: &'a BoxStyle,
    pub color: ColorRole,
    /// The colour of the note: quieter where the box states no colour.
    pub quiet: Rgb8,
    pub label: Words,
    pub note: Words,
    pub symbol: Option<&'a Symbol>,
    pub symbol_size: (i32, i32),
    pub symbol_gap: i32,
    pub width: i32,
    pub height: i32,
    pub shape: BoxShape,
}

impl Head<'_> {
    /// The words of the label and the note together.
    pub(crate) fn caption(&self) -> (i32, i32) {
        (
            self.label.width.max(self.note.width),
            add(self.label.height, self.note.height),
        )
    }
}

pub(crate) struct Measured<'a> {
    pub title: Words,
    pub heads: Vec<Head<'a>>,
    /// For each step, its words; none for an `end`.
    pub words: Vec<Option<Words>>,
    /// For each step that opens a group, its kind as a word.
    pub kinds: Vec<Option<Words>>,
}

impl Measured<'_> {
    pub(crate) fn words_of(&self, step: usize) -> Option<&Words> {
        self.words.get(step).and_then(Option::as_ref)
    }

    pub(crate) fn kind_of(&self, step: usize) -> Option<&Words> {
        self.kinds.get(step).and_then(Option::as_ref)
    }
}

fn unknown(
    figure: &Figure,
    kit: &Kit,
    name: &Name,
    kind: &str,
    given: &Located<Name>,
    ending: &str,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(
        Code::K003,
        format!(
            "The kit '{}' has no {kind} '{}'{ending}",
            kit.identity.name, given.value
        ),
    );
    let item = ItemRef::Box(name.clone());
    diagnostic
        .subjects
        .push(figure.subject(Some(&item), &given.path, given.span));
    diagnostic
}

fn text_fault(
    figure: &Figure,
    item: &ItemRef,
    path: &str,
    span: tympan_model::span::Span,
    text: &str,
    error: TextError,
) -> Diagnostic {
    error.diagnostic(figure, Some(item), path, span, text)
}

fn head<'a>(
    figure: &Figure,
    kit: &'a Kit,
    decl: &'a BoxDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<Head<'a>> {
    let name = &decl.name.value;
    let style = match &decl.look.style {
        Some(given) => {
            let style = kit.box_style(given.value.as_str());
            if style.is_none() {
                let ending = kit.box_style_ending(given.value.as_str());
                found.push(unknown(figure, kit, name, "box style", given, &ending));
            }
            style?
        }
        None => &kit.boxes.plain,
    };
    let stated = match &decl.look.color {
        Some(given) => {
            let color = kit.palette.colors.get(&given.value).copied();
            if color.is_none() {
                let ending = kit.color_ending(given.value.as_str());
                found.push(unknown(figure, kit, name, "colour", given, &ending));
            }
            Some(color?)
        }
        None => style.color,
    };
    let symbol = match &decl.look.symbol {
        Some(given) => {
            let symbol = kit.symbols.get(&given.value);
            if symbol.is_none() {
                let names = kit.symbols.keys().map(Name::as_str);
                let ending = tympan_model::near::ending(given.value.as_str(), names);
                found.push(unknown(figure, kit, name, "symbol", given, &ending));
            }
            Some(symbol?)
        }
        None => None,
    };
    let item = ItemRef::Box(name.clone());
    let box_wraps = decl
        .wrap
        .as_ref()
        .map_or_else(|| figure.wraps(), |w| w.value);
    let mut set = |text: &Located<String>, style: &TextStyle| {
        let limit = box_wraps.then_some(style.wrap_width).flatten();
        let text_value = wrapped(&text.value, figure.settings.math, limit, style, measure);
        match Words::of(text_value.as_ref(), style, measure) {
            Ok(words) => Some(words),
            Err(error) => {
                found.push(text_fault(
                    figure,
                    &item,
                    &text.path,
                    text.span,
                    &text.value,
                    error,
                ));
                None
            }
        }
    };
    let label = set(&decl.label, &kit.typography.text.label)?;
    let note = match &decl.note {
        Some(note) => set(note, &kit.typography.text.note)?,
        None => Words {
            lines: Vec::new(),
            line_height: 0,
            width: 0,
            height: 0,
        },
    };
    let color = stated.unwrap_or(kit.palette.neutral);
    let size = |symbol: &Symbol| {
        let bounds: Rect = Rect {
            x0: symbol.bounds.x0,
            y0: symbol.bounds.y0,
            x1: symbol.bounds.x1,
            y1: symbol.bounds.y1,
        };
        (
            sub(bounds.x1, bounds.x0).max(0),
            sub(bounds.y1, bounds.y0).max(0),
        )
    };
    let symbol_size = symbol.map_or((0, 0), size);
    let symbol_gap = if symbol.is_some() {
        half(style.padding.left.max(0)).max(LEAST_SYMBOL_GAP)
    } else {
        0
    };
    let mut head = Head {
        decl,
        style,
        color,
        quiet: stated.map_or(kit.palette.muted, |c| c.text),
        label,
        note,
        symbol,
        symbol_size,
        symbol_gap,
        width: 0,
        height: 0,
        shape: style.shape,
    };
    let (words, lines) = head.caption();
    let border = style.stroke.saturating_mul(2);
    let wide = add(
        add(add(head.symbol_size.0, head.symbol_gap), words),
        add(add(style.padding.left, style.padding.right), border),
    );
    let tall = add(
        lines.max(head.symbol_size.1),
        add(add(style.padding.top, style.padding.bottom), border),
    );
    let (wide, tall) = style.shape.size((i64::from(wide), i64::from(tall)));
    let whole = |v: i64| even_up(i32::try_from(v).unwrap_or(i32::MAX));
    head.width = whole(wide).max(LEAST_WIDTH);
    head.height = whole(tall);
    Some(head)
}

pub(crate) fn measure<'a>(
    figure: &Figure,
    sequence: &'a Sequence,
    kit: &'a Kit,
    measure: &dyn Measure,
) -> Result<Measured<'a>, Vec<Diagnostic>> {
    let mut found = Vec::new();
    let none = || Words {
        lines: Vec::new(),
        line_height: 0,
        width: 0,
        height: 0,
    };
    let title = match &figure.header.title {
        Some(t) => {
            let limit = figure
                .wraps()
                .then_some(kit.typography.text.title.wrap_width)
                .flatten();
            let text = wrapped(
                &t.value,
                figure.settings.math,
                limit,
                &kit.typography.text.title,
                measure,
            );
            match Words::of(text.as_ref(), &kit.typography.text.title, measure) {
                Ok(words) => words,
                Err(error) => {
                    let item = ItemRef::Figure(FigurePart::Title);
                    found.push(text_fault(figure, &item, &t.path, t.span, &t.value, error));
                    none()
                }
            }
        }
        None => none(),
    };
    let heads: Vec<Head<'a>> = sequence
        .participants
        .iter()
        .filter_map(|decl| head(figure, kit, decl, measure, &mut found))
        .collect();
    let mut words = Vec::with_capacity(sequence.steps.len());
    let mut kinds = Vec::with_capacity(sequence.steps.len());
    for (at, step) in sequence.steps.iter().enumerate() {
        let mut set = |text: &str, style: &TextStyle| match Words::of(text, style, measure) {
            Ok(words) => Some(words),
            Err(error) => {
                let item = ItemRef::Step(at);
                let path = "sequence.steps";
                found.push(text_fault(figure, &item, path, step.span, text, error));
                None
            }
        };
        let (said, kind) = match &step.kind {
            StepKind::Message(message) => {
                let limit = figure
                    .wraps()
                    .then_some(kit.typography.text.edge.wrap_width)
                    .flatten();
                let text = wrapped(
                    &message.words,
                    figure.settings.math,
                    limit,
                    &kit.typography.text.edge,
                    measure,
                );
                (set(text.as_ref(), &kit.typography.text.edge), None)
            }
            StepKind::Open { group, words } => (
                set(words, &kit.typography.text.edge),
                set(group.word(), &kit.typography.text.group),
            ),
            StepKind::Else { words } => (
                set(words, &kit.typography.text.edge),
                set("else", &kit.typography.text.group),
            ),
            StepKind::Note { words, .. } | StepKind::Gap { words } => {
                (set(words, &kit.typography.text.edge), None)
            }
            StepKind::End => (None, None),
        };
        words.push(said);
        kinds.push(kind);
    }
    if !found.is_empty() {
        return Err(found);
    }
    Ok(Measured {
        title,
        heads,
        words,
        kinds,
    })
}
