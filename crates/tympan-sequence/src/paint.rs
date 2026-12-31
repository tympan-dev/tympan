//! The rows, the scene and the drawing.

mod lanes;
mod messages;
mod participant;
mod sheet;
mod steps;

use tympan_kernel::{CANVAS_LIMIT_UNITS, Role, Scene};
use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::drawing::Drawing;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{FigurePart, ItemRef, ItemTable};
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::placed::Placed;
use tympan_model::sequence::Sequence;

use crate::measure::Measured;
use crate::rows::{Laid, crowded, lay};
use crate::space::Spaced;
use crate::stroke::{stroke_groups, strokes};
use crate::{add, even_up, internal, near, sub};
use lanes::{Lanes, Rails};
use sheet::{At, Sheet};
use steps::Steps;

/// How much wider the area of the sequence is than what it holds, on each side.
const SLACK: i32 = 2 * 1024;
/// How often the gaps are widened for the sides of frames and notes.
const ROUNDS: usize = 16;
/// How much of the muted colour a frame's line has, in percent.
const FRAME_TINT: i32 = 45;
/// The area of the sequence, which holds every box, word and line under the title.
const AREA: usize = 0;
const CANVAS_LIMIT: i32 = CANVAS_LIMIT_UNITS.saturating_mul(1024);

/// `percent` of the way from `from` to `to`, channel by channel.
fn mix(from: Rgb8, to: Rgb8, percent: i32) -> Rgb8 {
    let percent = u32::try_from(percent).unwrap_or(0).min(100);
    let channel = |a: u8, b: u8| {
        let near = u32::from(a).saturating_mul(100_u32.saturating_sub(percent));
        let sum = near.saturating_add(u32::from(b).saturating_mul(percent));
        u8::try_from(sum.saturating_add(50).div_euclid(100)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
    }
}

fn too_large(figure: &Figure) -> Vec<Diagnostic> {
    let mut diagnostic = Diagnostic::new(
        Code::G001,
        "The sequence does not fit the largest canvas, 65536 units a side.".to_owned(),
    );
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: figure.source.name.clone(),
        location: None,
    });
    vec![diagnostic]
}

/// Lays out with `lay`, which also says how much wider each gap must be, until none has to,
/// widening at most `rounds` times. Widening a gap moves everything right of it, so this settles
/// in a few; `None` if it has not, and then nothing may be drawn.
fn settle<T>(
    spaced: &mut Spaced,
    rounds: usize,
    mut lay: impl FnMut(&Spaced) -> (T, Vec<i32>),
) -> Option<T> {
    for round in 0..=rounds {
        let (laid, more) = lay(spaced);
        if more.iter().all(|&by| by <= 0) {
            return Some(laid);
        }
        if round < rounds {
            for (gap, by) in spaced.gaps.iter_mut().zip(more) {
                *gap = even_up(add(*gap, by.max(0)));
            }
        }
    }
    None
}

pub(crate) fn paint(
    figure: &Figure,
    sequence: &Sequence,
    kit: &Kit,
    mut measured: Measured<'_>,
    mut spaced: Spaced,
) -> Result<Placed, Vec<Diagnostic>> {
    let margin = kit.spacing.margin;
    let mut sheet = Sheet {
        kit,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let nowhere = Rect {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
    };
    sheet.item(Role::Box, nowhere, nowhere, None, ItemRef::Sequence);

    let mut top = margin.top;
    let mut titled = margin.left;
    if !measured.title.lines.is_empty() {
        let height = measured.title.height;
        let title = std::mem::take(&mut measured.title);
        let set = sheet.text(
            title,
            At::Left(margin.left),
            top,
            kit.palette.ink,
            None,
            None,
            ItemRef::Figure(FigurePart::Title),
        );
        titled = set.map_or(titled, |r| r.x1);
        top = add(add(top, height), kit.spacing.title_gap);
    }
    let tallest = measured.heads.iter().map(|h| h.height).max().unwrap_or(0);
    let below = near(add(top, tallest));
    let settled = settle(&mut spaced, ROUNDS, |spaced| {
        let laid = lay(sequence, &measured, kit, spaced, below);
        let more = crowded(&laid, sequence, kit);
        (laid, more)
    });
    let Some(mut laid) = settled else {
        // The checker has no rule between a lifeline and a frame it does not belong to.
        return Err(internal(
            figure,
            "A side of a frame or a note stays by a lifeline it does not hold.".to_owned(),
        ));
    };
    let across = near(sub(margin.left, laid.left));
    shift(&mut laid, across);
    let far = laid.right.max(titled);
    if far > CANVAS_LIMIT || laid.bottom > CANVAS_LIMIT {
        return Err(too_large(figure));
    }

    let colors: Vec<ColorRole> = measured.heads.iter().map(|h| h.color).collect();
    let lanes = Lanes {
        lines: colors.iter().map(|c| c.line).collect(),
        fills: colors.iter().map(|c| c.fill).collect(),
    };
    let mut heads = Vec::with_capacity(measured.heads.len());
    for (at, head) in std::mem::take(&mut measured.heads).into_iter().enumerate() {
        heads.push(sheet.head(head, laid.x(at), below, tallest));
    }

    // Sequence lifelines default to calm neutral `slate`; participant headers keep their own hue.
    let lifeline_color = mix(
        kit.palette.paper,
        kit.palette.neutral.line,
        kit.sequence.lifeline,
    );
    let quiet = mix(kit.palette.paper, kit.palette.muted, FRAME_TINT);
    let mut steps = Steps {
        sheet: &mut sheet,
        laid: &laid,
        spaced: &spaced,
        quiet,
        frames: Vec::with_capacity(laid.frames.len()),
    };
    steps.frames();
    let mut rails = Rails {
        sheet: &mut *steps.sheet,
        laid: &laid,
    };
    for group in 0..lanes.lines.len() {
        rails.lifeline(group, below, lifeline_color);
    }
    let words = std::mem::take(&mut measured.words);
    let kinds = std::mem::take(&mut measured.kinds);
    let notes = steps.all(sequence, words, kinds, &colors);
    let mut rails = Rails {
        sheet: &mut *steps.sheet,
        laid: &laid,
    };
    rails.bars(sequence, &lanes, &heads);
    steps.notes(notes);

    // A line's ink reaches half its width past its end.
    let end = add(laid.bottom, 1024);
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up_to(add(far, margin.right)),
        y1: up_to(add(end, margin.bottom)),
    };
    // The area is a little larger than what is in it, within the canvas, so that words and lines
    // at its sides stay in it on whole pixels.
    let area = Rect {
        x0: sub(margin.left, SLACK).max(0),
        y0: top,
        x1: add(laid.right, SLACK).min(canvas.x1),
        y1: add(end, SLACK).min(canvas.y1),
    };
    if let Some(item) = sheet.items.get_mut(AREA) {
        item.rect = area;
        item.slot = area;
    }
    if canvas.x1 > CANVAS_LIMIT || canvas.y1 > CANVAS_LIMIT {
        return Err(too_large(figure));
    }
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let mut scene = Scene {
        canvas,
        clearance: kit.spacing.clearance,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: stroke_groups(sequence, kit.sequence.bar_width),
        curved: tympan_kernel::Curved::default(),
    };
    scene.strokes = strokes(&drawing);
    Placed::new(scene, sheet.table, drawing).map_err(|why| {
        internal(
            figure,
            format!("The sequence's scene and drawing do not fit: {why:?}."),
        )
    })
}

/// Moves everything across by `by`.
fn shift(laid: &mut Laid, by: i32) {
    let moved = |r: &mut Rect| {
        r.x0 = add(r.x0, by);
        r.x1 = add(r.x1, by);
    };
    for x in &mut laid.at {
        *x = add(*x, by);
    }
    for frame in &mut laid.frames {
        moved(&mut frame.rect);
    }
    for note in laid.notes.iter_mut().flatten() {
        moved(note);
    }
    for x in laid.headers.iter_mut().flatten() {
        *x = add(*x, by);
    }
    for blocker in &mut laid.blockers {
        moved(blocker);
    }
    laid.left = add(laid.left, by);
    laid.right = add(laid.right, by);
}

/// Up to a whole unit.
fn up_to(a: i32) -> i32 {
    near(add(a, 511))
}

#[cfg(test)]
mod tests {
    use super::{Spaced, settle};

    /// Lifelines that must be 10 sub-units further apart, or forever more.
    #[test]
    fn what_is_still_crowded_after_the_rounds_is_not_drawn() {
        let spaced = || Spaced {
            gaps: vec![0],
            words: Vec::new(),
        };
        let until = |gap: i32| {
            move |spaced: &Spaced| {
                let now = spaced.gaps.first().copied().unwrap_or(0);
                (now, vec![gap.saturating_sub(now)])
            }
        };
        assert_eq!(settle(&mut spaced(), 1, until(10)), Some(2048));
        assert_eq!(settle(&mut spaced(), 0, until(10)), None);
        assert_eq!(settle(&mut spaced(), 16, |_| ((), vec![1])), None);
        assert_eq!(settle(&mut spaced(), 0, until(0)), Some(0));
    }
}
