//! A box that is a table: its rows measured in three columns, and drawn under a solid head
//! ([tables RFC, "What is measured"]).
//!
//! Every length down the box is a whole number of units, so that the head's edge, the edges of
//! the rows and every baseline fall on whole pixels at one and two pixels to a unit.
//!
//! [tables RFC, "What is measured"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#what-is-measured

use tympan_kernel::Rect;
use tympan_model::border::Broken;
use tympan_model::contrast::solid_ink;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{BoxDecl, Figure};
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::kit::{Kit, Rgb8, Stroke, TextStyle};
use tympan_model::span::Located;
use tympan_model::table::{Table, TableLine};
use tympan_model::text::{Measure, centred};

use crate::block::{Block, Caption, Flush, add, half, rect, sub, to_i32, up_whole};
use crate::place::{MeasuredBox, text_fault};
use crate::scene::{Out, Spot, within_border};

/// A column: how far its words reach left and right of where they start.
#[derive(Clone, Copy, Default)]
struct Column {
    left: i64,
    /// A whole number of units.
    right: i64,
}

impl Column {
    /// The column that holds what this one does, and `word`.
    fn holding(self, word: &Block) -> Column {
        Column {
            left: self.left.max(word.left),
            right: self.right.max(up_whole(word.right)),
        }
    }
}

/// A word as it is written, and the type it is set in.
type Said<'a> = (RowPart, Located<String>, &'a TextStyle);

/// One word of a line, and which one it is.
struct Word {
    part: RowPart,
    block: Block,
}

struct SetLine {
    /// The name of the row, or the words of a line without one.
    name: String,
    /// Whether it is a line that says what is left out.
    rest: bool,
    words: Vec<Word>,
}

/// The rows of one table, shaped and measured.
pub(crate) struct SetTable {
    lines: Vec<SetLine>,
    names: Column,
    kinds: Column,
    keys: Column,
    /// The least width that holds the head and every row.
    pub width: i64,
    pub height: i64,
}

/// The lengths of the kit's table that place its rows.
#[derive(Clone, Copy)]
struct Lengths {
    head: i64,
    row: i64,
    padding: i64,
    inset: i64,
    column_gap: i64,
    key_gap: i64,
}

impl Lengths {
    fn of(kit: &Kit) -> Lengths {
        let t = &kit.boxes.table;
        let length = |v: i32| i64::from(v).max(0);
        Lengths {
            head: length(t.head),
            row: length(t.row),
            padding: length(t.padding),
            inset: length(t.inset),
            column_gap: length(t.column_gap),
            key_gap: length(t.key_gap),
        }
    }
}

/// Shapes the words of one line; those that cannot be are reported, and `None` is returned.
fn set_line(
    figure: &Figure,
    kit: &Kit,
    decl: &BoxDecl,
    line: &TableLine,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<SetLine> {
    let name = line.name();
    let style = &kit.boxes.table;
    let (rest, words): (bool, Vec<Said<'_>>) = match line {
        TableLine::Row(row) => {
            let keys = Located::new(row.keys().to_owned(), name.span, name.path.clone());
            let words = vec![
                (RowPart::Name, name.clone(), &style.name_text),
                (RowPart::Kind, row.kind.clone(), &style.type_text),
                (RowPart::Keys, keys, &style.key_text),
            ];
            (false, words)
        }
        TableLine::Rest(said) => {
            let words = vec![(RowPart::Name, said.clone(), &style.type_text)];
            (true, words)
        }
    };
    let mut set = Vec::new();
    let mut whole = true;
    for (part, text, style) in words {
        if text.value.is_empty() {
            continue;
        }
        // The words of a table are data: math and inline markup are disabled.
        match Block::shape_plain(&text.value, style, Flush::Left, measure) {
            Ok(block) => set.push(Word { part, block }),
            Err(error) => {
                let item = ItemRef::Row(decl.name.value.clone(), name.value.clone(), part);
                found.push(text_fault(figure, &item, &text, error));
                whole = false;
            }
        }
    }
    whole.then(|| SetLine {
        name: name.value.clone(),
        rest,
        words: set,
    })
}

impl SetTable {
    /// Shapes every word; `None` when one cannot be, which is reported.
    pub(crate) fn new(
        figure: &Figure,
        kit: &Kit,
        (decl, table): (&BoxDecl, &Table),
        head: &Caption,
        measure: &dyn Measure,
        found: &mut Vec<Diagnostic>,
    ) -> Option<SetTable> {
        let set: Vec<Option<SetLine>> = table
            .lines
            .iter()
            .map(|line| set_line(figure, kit, decl, line, measure, found))
            .collect();
        let lines: Vec<SetLine> = set.into_iter().collect::<Option<_>>()?;

        let column = |part: RowPart| {
            let rows = lines.iter().filter(|line| !line.rest);
            rows.flat_map(|line| &line.words)
                .filter(|word| word.part == part)
                .fold(Column::default(), |c, word| c.holding(&word.block))
        };
        let [names, kinds, keys] = [RowPart::Name, RowPart::Kind, RowPart::Keys].map(column);
        // Words that run across the columns: the head's, and lines that say what is left out.
        let rests = lines.iter().filter(|line| line.rest);
        let across = rests
            .flat_map(|line| &line.words)
            .map(|word| &word.block)
            .chain(&head.label)
            .fold(Column::default(), Column::holding);
        let at = Lengths::of(kit);
        let after = |gap: i64, column: Column| {
            if column.right == 0 {
                0
            } else {
                add(gap, column.right)
            }
        };
        let body = add(
            add(names.right, after(at.column_gap, kinds)),
            after(at.key_gap, keys),
        );
        let count = i64::try_from(lines.len()).unwrap_or(i64::MAX);
        Some(SetTable {
            names,
            kinds,
            keys,
            width: up_whole(add(body.max(across.right), add(at.padding, at.padding))),
            height: add(
                add(at.head, add(at.inset, at.inset)),
                at.row.saturating_mul(count),
            ),
            lines,
        })
    }

    /// How far below the top of the box the middle of a row is.
    pub(crate) fn middle_of(&self, kit: &Kit, row: &str) -> Option<i64> {
        let n = self.lines.iter().position(|l| !l.rest && l.name == row)?;
        let at = Lengths::of(kit);
        let above = at.row.saturating_mul(i64::try_from(n).ok()?);
        Some(add(add(add(at.head, at.inset), above), half(at.row)))
    }

    /// The box, its head and its words, each word an item with its cell of the column for its
    /// room.
    pub(crate) fn draw(
        &self,
        kit: &Kit,
        b: &MeasuredBox<'_>,
        outer: Rect,
        index: usize,
        out: &mut Out,
    ) {
        frame(kit, b, outer, index, out);
        let at = Lengths::of(kit);
        let name = &b.decl.name.value;
        let inner = within_border(outer, b.style.stroke);
        let (low, high) = (i64::from(inner.x0), i64::from(inner.x1));
        let start = add(i64::from(outer.x0), at.padding);
        let end = sub(i64::from(outer.x1), at.padding);
        // A column's words from `x` on, in the strip from `y0` to `y1`, never past the border.
        let cell = |x: i64, column: Column, y0: i64, y1: i64| {
            let left = sub(x, column.left).clamp(low, high);
            rect(left, y0, add(x, column.right).clamp(left, high), y1)
        };
        // Words that have the whole width.
        let across = |block: &Block| Column {
            left: block.left,
            right: sub(end, start),
        };

        let top = i64::from(outer.y0);
        let below = add(top, at.head);
        if let Some(block) = &b.caption.label {
            let baseline = on_middle(add(top, half(at.head)), block.capitals);
            out.text(
                block,
                standing(block, start, baseline),
                cell(start, across(block), i64::from(inner.y0), below),
                Some(index),
                ItemRef::BoxLabel(name.clone()),
                solid_ink(kit.palette.paper, kit.palette.ink, b.color.solid),
            );
        }

        let kinds = add(start, add(self.names.right, at.column_gap));
        let keys = sub(end, self.keys.right);
        let mut y = add(below, at.inset);
        for line in &self.lines {
            let next = add(y, at.row);
            // The words of a row share the baseline that centres its name.
            let capitals = line.words.first().map_or(0, |word| word.block.capitals);
            let baseline = on_middle(add(y, half(at.row)), capitals);
            for Word { part, block } in &line.words {
                let (x, column, color): (i64, Column, Rgb8) = match part {
                    RowPart::Name if line.rest => (start, across(block), kit.palette.muted),
                    RowPart::Name => (start, self.names, kit.palette.ink),
                    RowPart::Kind => (kinds, self.kinds, kit.palette.muted),
                    RowPart::Keys => (keys, self.keys, b.color.text),
                };
                out.text(
                    block,
                    standing(block, x, baseline),
                    cell(x, column, y, next),
                    Some(index),
                    ItemRef::Row(name.clone(), line.name.clone(), *part),
                    color,
                );
            }
            y = next;
        }
    }
}

/// The baseline of words whose capitals are centred on `middle`.
fn on_middle(middle: i64, capitals: i64) -> i64 {
    i64::from(centred(to_i32(middle), to_i32(capitals)))
}

/// One line of words from `x` on, on `baseline`.
fn standing(block: &Block, x: i64, baseline: i64) -> Spot {
    let down = block.lines.first().map_or(0, |line| line.baseline);
    let top = sub(baseline, down);
    Spot {
        anchor: x,
        top,
        room: top,
        edge: None,
    }
}

/// The box: paper in the border's outline, the head over its top, and the border once more so
/// that it runs round the head too.
fn frame(kit: &Kit, b: &MeasuredBox<'_>, outer: Rect, item: usize, out: &mut Out) {
    let radius = b.style.radius.max(0);
    let stroke = (b.style.stroke > 0).then_some(Stroke {
        color: b.color.line,
        width: b.style.stroke,
    });
    let head = Rect {
        y1: outer.y0.saturating_add(kit.boxes.table.head).min(outer.y1),
        ..outer
    };
    // A dashed one is solid round the head: its gaps would be nicks in the solid colour.
    let dash = Broken::of(b.style.dash).map(|broken| Broken {
        solid_to: Some(head.y1),
        ..broken
    });
    // Under a dashed border there is no solid one to see through its gaps.
    let under = stroke.filter(|_| dash.is_none());
    let mut paint = |rect: Rect, radius: i32, fill: Option<Rgb8>, stroke: Option<Stroke<Rgb8>>| {
        let dash = dash.clone().filter(|_| stroke.is_some());
        out.ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Rect {
                rect,
                radius,
                fill,
                stroke,
                dash,
                gaps: Vec::new(),
            },
        });
    };
    paint(outer, radius, Some(kit.palette.paper), under);
    let round = radius.min(kit.boxes.table.head >> 1);
    paint(head, round, Some(b.color.solid), None);
    // The head is round above and square below.
    if round > 0 {
        let square = Rect {
            y0: head.y1.saturating_sub(round).max(head.y0),
            ..head
        };
        paint(square, 0, Some(b.color.solid), None);
    }
    if stroke.is_some() {
        paint(outer, radius, None, stroke);
    }
}
