//! Sub-unit arithmetic, and captions: a label and its quieter note, measured and stacked as
//! one block.
//!
//! Sums are formed in `i64` and saturate; a figure is refused long before that, when it
//! outgrows the largest canvas.

use std::collections::BTreeMap;

use tympan_kernel::{COORD_LIMIT, Rect, SUBUNITS_PER_UNIT};
use tympan_model::kit::TextStyle;
use tympan_model::text::{Line as Shaped, Measure, TextError, capitals, centred, whole};

const UNIT: i64 = 1024;
const _: () = assert!(SUBUNITS_PER_UNIT == 1024);

pub(crate) fn add(a: i64, b: i64) -> i64 {
    a.saturating_add(b)
}

pub(crate) fn sub(a: i64, b: i64) -> i64 {
    a.saturating_sub(b)
}

/// The quotient rounded down, for a positive divisor.
pub(crate) fn quotient(a: i64, b: i64) -> i64 {
    a.checked_div_euclid(b).unwrap_or(0)
}

pub(crate) fn half(a: i64) -> i64 {
    quotient(a, 2)
}

/// Down to a whole scene unit.
pub(crate) fn floor_whole(a: i64) -> i64 {
    quotient(a, UNIT).saturating_mul(UNIT)
}

/// Up to a whole scene unit.
pub(crate) fn up_whole(a: i64) -> i64 {
    floor_whole(add(a, sub(UNIT, 1)))
}

/// Up to an even number of scene units.
pub(crate) fn even_up(a: i64) -> i64 {
    let two = add(UNIT, UNIT);
    quotient(add(a, sub(two, 1)), two).saturating_mul(two)
}

/// A coordinate or length for the scene, held inside what the kernel admits.
pub(crate) fn to_i32(a: i64) -> i32 {
    let limit = i64::from(COORD_LIMIT);
    i32::try_from(a.clamp(sub(0, limit), limit)).unwrap_or(COORD_LIMIT)
}

pub(crate) fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
    Rect {
        x0: to_i32(x0),
        y0: to_i32(y0),
        x1: to_i32(x1.max(x0)),
        y1: to_i32(y1.max(y0)),
    }
}

/// How low the ink of the lines set so far goes. Every baseline goes to the whole unit on its own
/// when the text is placed, which may bring two nearer by what their distance is over a whole
/// number of units, and the ink is judged as near as that. That excess depends only on where in its
/// unit a baseline stands, so the lowest ink is kept for each such place, of which there are at
/// most as many as sub-units in a unit, and not for each line.
#[derive(Default)]
pub(crate) struct Floors(BTreeMap<i64, i64>);

impl Floors {
    /// Takes a line with its baseline at `baseline`, whose ink goes `low` below it.
    pub(crate) fn push(&mut self, baseline: i64, low: i64) {
        let lowest = add(baseline, low);
        let kept = self.0.entry(baseline.rem_euclid(UNIT)).or_insert(lowest);
        *kept = (*kept).max(lowest);
    }

    /// Where their ink ends, for a line whose baseline is at `baseline`.
    pub(crate) fn under(&self, baseline: i64) -> Option<i64> {
        self.0
            .iter()
            .map(|(&place, &lowest)| add(lowest, sub(baseline, place).rem_euclid(UNIT)))
            .max()
    }
}

/// How much lower than its line box puts it a line has to stand so that its ink stays a unit
/// clear of the lines above, whose ink ends at `floor`, when it would meet them: nothing for
/// ordinary type, whose ink fits its line box, and whole units for marks stacked higher than
/// that. `top` is where the line's ink starts.
pub(crate) fn drop_for(floor: Option<i64>, top: i64) -> i64 {
    floor
        .filter(|&floor| top <= floor)
        .map_or(0, |floor| up_whole(sub(add(floor, UNIT), top)))
}

/// The highest and the lowest a line's ink reaches from its baseline, reserving the worst-case
/// half-unit upward pixel-fit expansion on `unfitted` so lines stay apart as painted without
/// making layout depend on the fit.
pub(crate) fn reach(line: &tympan_model::text::Line) -> (i64, i64) {
    (
        sub(i64::from(line.unfitted.y0), 512),
        add(i64::from(line.unfitted.y1), 64),
    )
}

/// How the lines of a caption line up with one another.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flush {
    Left,
    Center,
    Right,
}

impl Flush {
    /// Where something `width` wide starts between `left` and `right`.
    pub(crate) fn start(self, left: i64, right: i64, width: i64) -> i64 {
        match self {
            Flush::Left => left,
            Flush::Right => sub(right, width),
            Flush::Center => sub(half(add(left, right)), half(width)),
        }
    }
}

/// One shaped line and the start of its baseline, from the block's anchor and line-box top.
pub(crate) struct Line {
    pub shaped: Shaped,
    pub x: i64,
    pub baseline: i64,
}

/// The lines of one text: a label, or a note.
pub(crate) struct Block {
    pub lines: Vec<Line>,
    /// The height of its style's capitals.
    pub capitals: i64,
    /// The line boxes.
    height: i64,
    /// How far ascent or ink reaches above and below them; zero for ordinary type.
    above: i64,
    below: i64,
    /// How far the block reaches left and right of its anchor.
    pub left: i64,
    pub right: i64,
}

impl Block {
    pub(crate) fn shape(
        text: &str,
        style: &TextStyle,
        flush: Flush,
        measure: &dyn Measure,
    ) -> Result<Block, TextError> {
        let lines = measure.shape_lines(text, style)?;
        Ok(Block::from_lines(lines, style, flush, measure))
    }

    pub(crate) fn shape_plain(
        text: &str,
        style: &TextStyle,
        flush: Flush,
        measure: &dyn Measure,
    ) -> Result<Block, TextError> {
        let mut lines = Vec::new();
        for line in text.split('\n') {
            lines.push(measure.shape_plain(line, style)?);
        }
        Ok(Block::from_lines(lines, style, flush, measure))
    }

    fn from_lines(
        shaped_lines: Vec<Shaped>,
        style: &TextStyle,
        flush: Flush,
        measure: &dyn Measure,
    ) -> Block {
        let line_height = i64::from(style.line_height).max(0);
        let tracking = i64::from(style.tracking);
        let mut block = Block {
            lines: Vec::new(),
            capitals: i64::from(capitals(measure, style)),
            height: 0,
            above: 0,
            below: 0,
            left: 0,
            right: 0,
        };
        // Each line's baseline and lowest ink so far, and the lowest of anything.
        let mut above = Floors::default();
        let mut bottom = 0;
        // Whether the line above reaches below its line box.
        let mut deep = false;
        for shaped in shaped_lines {
            // A formula taller than its line opens the line box for itself.
            let (over, under) = (i64::from(shaped.over), i64::from(shaped.under));
            let ascent = sub(i64::from(shaped.ascent), over);
            let descent = sub(i64::from(shaped.descent), under);
            let advance = i64::from(shaped.advance);
            // Tracking follows the last glyph too and is not part of what the eye centres.
            let visible = sub(advance, tracking).max(0);
            let x = match flush {
                Flush::Left => 0,
                Flush::Center => sub(0, half(visible)),
                Flush::Right => sub(0, visible),
            };
            let ink = shaped.unfitted;
            let inked = ink.x0 < ink.x1 && ink.y0 < ink.y1;
            let mut top = add(block.height, over);
            let mut baseline = add(
                top,
                add(half(sub(line_height, add(ascent, descent))), ascent),
            );
            if inked {
                // Only ink that would not fit under the line above moves a line.
                let (high, low) = reach(&shaped);
                let ink_top = add(baseline, high);
                let air = if over > 0 || deep { air(style) } else { 0 };
                let floor = above.under(baseline);
                let lower = drop_for(floor.map(|f| add(f, air)), ink_top);
                top = add(top, lower);
                baseline = add(baseline, lower);
                above.push(baseline, low);
            }
            block.height = add(add(top, line_height), under);
            deep = under > 0;
            let mut highest = sub(sub(baseline, ascent), over);
            let mut lowest = add(add(baseline, descent), under);
            let mut leftmost = x;
            let mut rightmost = add(x, visible);
            if inked {
                highest = highest.min(add(baseline, i64::from(ink.y0)));
                lowest = lowest.max(add(baseline, i64::from(ink.y1)));
                leftmost = leftmost.min(add(x, i64::from(shaped.ink.x0)));
                rightmost = rightmost.max(add(x, i64::from(shaped.ink.x1)));
            }
            block.above = block.above.max(sub(0, highest));
            bottom = bottom.max(lowest);
            block.below = sub(bottom, block.height).max(0);
            block.left = block.left.max(sub(0, leftmost));
            block.right = block.right.max(rightmost);
            block.lines.push(Line {
                shaped,
                x,
                baseline,
            });
        }
        block
    }
}

/// The least room between the ink of a line that a formula made taller and the ink next to it,
/// as TeX's `\lineskip` keeps, though wider: half an em.
pub(crate) fn air(style: &TextStyle) -> i64 {
    half(i64::from(style.size).max(0))
}

/// How much further down a note starts than its line boxes say, `apart` below the label's,
/// when a formula makes either of the two facing lines tall.
fn parting(label: &Block, note: &Block, apart: i64, style: Option<&TextStyle>) -> i64 {
    let (Some(last), Some(first), Some(style)) = (label.lines.last(), note.lines.first(), style)
    else {
        return 0;
    };
    if last.shaped.under <= 0 && first.shaped.over <= 0 {
        return 0;
    }
    let lowest = add(last.baseline, i64::from(last.shaped.unfitted.y1));
    let highest = add(
        add(apart, first.baseline),
        i64::from(first.shaped.unfitted.y0),
    );
    up_whole(sub(air(style), sub(highest, lowest))).max(0)
}

/// A label and its note, one block. Either may be absent.
pub(crate) struct Caption {
    pub label: Option<Block>,
    pub note: Option<Block>,
    pub flush: Flush,
    /// The reserved room, sideways from the anchor at `left`.
    pub width: i64,
    pub left: i64,
    pub height: i64,
    /// From the top of the reserved room to the top of the label's line boxes.
    pub label_top: i64,
    /// The same for the note.
    pub note_top: i64,
    /// Where the label's room ends and the note's begins.
    pub split: i64,
}

impl Caption {
    /// Shapes both texts; an empty one takes no room. The error says which failed: `true`
    /// for the note.
    pub(crate) fn shape(
        label: Option<(&str, &TextStyle)>,
        note: Option<(&str, &TextStyle)>,
        flush: Flush,
        measure: &dyn Measure,
    ) -> Result<Caption, (bool, TextError)> {
        let block = |part: Option<(&str, &TextStyle)>, is_note: bool| {
            part.filter(|(text, _)| !text.is_empty())
                .map(|(text, style)| Block::shape(text, style, flush, measure))
                .transpose()
                .map_err(|e| (is_note, e))
        };
        let note_style = note.map(|(_, style)| style);
        let label = block(label, false)?;
        let note = block(note, true)?;

        let above = label.as_ref().or(note.as_ref()).map_or(0, |b| b.above);
        let below = note.as_ref().or(label.as_ref()).map_or(0, |b| b.below);
        // The same room above and below, so that an accent or a descender never moves a
        // baseline off the line it shares with the neighbouring boxes by more than it must.
        let bleed = above.max(below);
        let (label_end, split) = match &label {
            Some(l) => {
                let end = add(bleed, l.height);
                (end, add(end, l.below))
            }
            None => (bleed, 0),
        };
        // Subtle vertical breathing gap between a box's heading label and its quieter note
        // (Kit v2.1 editorial typography, #424).
        let label_note_gap = add(add(UNIT, UNIT), UNIT);
        let note_top = match (&label, &note) {
            (Some(l), Some(n)) => {
                let top = add(add(label_end, label_note_gap), add(l.below, n.above));
                add(top, parting(l, n, sub(top, bleed), note_style))
            }
            _ => bleed,
        };
        let end = match &note {
            Some(n) => add(note_top, n.height),
            None => label_end,
        };
        let blocks = || label.iter().chain(note.iter());
        let left = blocks().map(|b| b.left).max().unwrap_or(0);
        let right = blocks().map(|b| b.right).max().unwrap_or(0);
        let (left, width) = if flush == Flush::Center {
            let reach = left.max(right);
            (reach, add(reach, reach))
        } else {
            (left, add(left, right))
        };
        let height = if label.is_none() && note.is_none() {
            0
        } else {
            add(end, bleed)
        };
        Ok(Caption {
            label,
            note,
            flush,
            width,
            left,
            height,
            label_top: bleed,
            note_top,
            split,
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.label.is_none() && self.note.is_none()
    }

    /// From the top of the reserved room to the first baseline and to the last, with the
    /// height of the first line's capitals.
    fn ends(&self) -> Option<(i64, i64, i64)> {
        let blocks = [(&self.label, self.label_top), (&self.note, self.note_top)];
        let (first, top) = blocks
            .iter()
            .find_map(|(block, top)| Some((block.as_ref()?, *top)))?;
        let last = blocks.iter().rev().find_map(|(block, top)| {
            let line = block.as_ref()?.lines.last()?;
            Some(add(*top, line.baseline))
        })?;
        Some((
            add(top, first.lines.first()?.baseline),
            last,
            first.capitals,
        ))
    }

    /// The top of the reserved room that puts the first baseline on the whole unit nearest
    /// where `top` puts it. The lines below then go to whole units by their distance from the
    /// first, so that a label and its note keep theirs to within half a unit.
    pub(crate) fn on_whole(&self, top: i64) -> i64 {
        self.ends().map_or(top, |(first, _, _)| {
            sub(i64::from(whole(to_i32(add(top, first)))), first)
        })
    }

    /// Whether a formula makes a line of this text taller than its words.
    fn tall(&self) -> bool {
        let blocks = [&self.label, &self.note];
        let mut lines = blocks.iter().filter_map(|block| block.as_ref());
        lines.any(|block| {
            let mut lines = block.lines.iter();
            lines.any(|line| line.shaped.over > 0 || line.shaped.under > 0)
        })
    }

    /// The top of the reserved room that centres the text on `centre`: half way between the
    /// top of the capitals of its first line and the baseline of its last, with every
    /// baseline on a whole unit. It reads the styles and the number of lines, never the
    /// words, so that boxes in a row share their baselines. Two kinds of text have no such
    /// middle and are centred by their line boxes: that of a font without an `H`, and text
    /// with a line that a formula makes taller, whose line boxes hold the formula.
    pub(crate) fn centred(&self, centre: i64) -> i64 {
        match self.ends() {
            Some((first, last, capitals)) if capitals > 0 && !self.tall() => {
                // The first baseline to the last, as it will be drawn.
                let down = i64::from(whole(to_i32(sub(last, first))));
                let baseline = centred(to_i32(sub(centre, half(down))), to_i32(capitals));
                sub(i64::from(baseline), first)
            }
            _ => self.on_whole(sub(centre, half(self.height))),
        }
    }
}

#[cfg(test)]
mod air_tests {
    use tympan_model::geom::Rect;
    use tympan_model::kit::{FontId, TextStyle};
    use tympan_model::text::{Line, Measure, TextError};

    use super::{Caption, Floors, Flush, UNIT, add, sub};

    const EM: i32 = 12 * 1024;

    /// A line with a `^` is one a formula made an em taller.
    struct Tall;

    impl Measure for Tall {
        fn shape(&self, line: &str, _: &TextStyle) -> Result<Line, TextError> {
            let over = if line.contains('^') { EM } else { 0 };
            let ink = Rect {
                x0: 0,
                y0: -(EM * 7 / 10) - over,
                x1: EM,
                y1: EM / 4,
            };
            Ok(Line {
                parts: Vec::new(),
                advance: EM,
                em: EM,
                ascent: EM * 3 / 4 + over,
                descent: EM / 4,
                ink,
                unfitted: ink,
                over,
                under: 0,
            })
        }
    }

    /// The room between the label's ink and the note's.
    fn apart(note: &str) -> i64 {
        let style = TextStyle {
            font: FontId(0),
            size: EM,
            weight: 400,
            optical_size: None,
            tracking: 0,
            features: Vec::new(),
            line_height: EM,
            uppercase: false,
            wrap_width: None,
            fallbacks: Vec::new(),
            mono: None,
            italic: None,
        };
        let texts = (Some(("a", &style)), Some((note, &style)));
        let made = Caption::shape(texts.0, texts.1, Flush::Left, &Tall).expect("shaped");
        let (label, note) = (made.label.expect("label"), made.note.expect("note"));
        let lowest = add(made.label_top, label.lines[0].baseline + i64::from(EM / 4));
        let highest = add(made.note_top, note.lines[0].baseline);
        sub(
            add(highest, i64::from(note.lines[0].shaped.unfitted.y0)),
            lowest,
        )
    }

    /// A label over `note`, in one style.
    fn caption(note: &str) -> Caption {
        let style = TextStyle {
            font: FontId(0),
            size: EM,
            weight: 400,
            optical_size: None,
            tracking: 0,
            features: Vec::new(),
            line_height: EM,
            uppercase: false,
            wrap_width: None,
            fallbacks: Vec::new(),
            mono: None,
            italic: None,
        };
        let texts = (Some(("a", &style)), Some((note, &style)));
        Caption::shape(texts.0, texts.1, Flush::Left, &Tall).expect("shaped")
    }

    #[test]
    fn text_with_a_tall_formula_is_centred_by_its_line_boxes() {
        let centre = 100 * 1024 + 300;
        let tall = caption("b^");
        let by_boxes = tall.on_whole(sub(centre, tall.height / 2));
        assert_eq!(tall.centred(centre), by_boxes);
        // Words alone are centred by their capitals, which here is not where the boxes are.
        let words = caption("b");
        let by_boxes = words.on_whole(sub(centre, words.height / 2));
        assert_ne!(words.centred(centre), by_boxes);
        // Either way the first baseline is on a whole unit.
        for made in [&tall, &words] {
            let label = made.label.as_ref().expect("label");
            let first = add(made.label_top, label.lines[0].baseline);
            assert_eq!(add(made.centred(centre), first) % 1024, 0);
        }
    }

    #[test]
    fn a_tall_note_keeps_half_an_em_from_its_label() {
        let style_size = i64::from(EM);
        assert!(apart("b^") >= style_size / 2, "{}", apart("b^"));
        // An ordinary note stands where its line boxes put it.
        assert!(apart("b") < style_size / 2, "{}", apart("b"));
    }

    /// Keeping one figure for each place in a unit says what looking at every line would.
    #[test]
    fn the_floor_is_that_of_every_line_above() {
        let lines: Vec<(i64, i64)> = (0..400)
            .map(|n| (n * 3584 - 700_000 + n % 7 * 13, (n * 977) % 5000 - 900))
            .collect();
        let mut floors = Floors::default();
        for (seen, &(baseline, low)) in lines.iter().enumerate() {
            for next in [baseline - 1, baseline, baseline + 1, baseline + 3584] {
                let every = lines
                    .iter()
                    .take(seen)
                    .map(|&(at, low)| add(add(at, low), sub(next, at).rem_euclid(UNIT)))
                    .max();
                assert_eq!(floors.under(next), every, "{seen} lines, baseline {next}");
            }
            floors.push(baseline, low);
        }
    }
}
