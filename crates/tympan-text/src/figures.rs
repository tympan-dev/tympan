//! Figures for numbers that stand in a column, in a font that has none of one width: each digit
//! is set in the middle of a cell as wide as the widest, so that digits stand over each other,
//! except a 1 that other digits follow. A cell shares so much air round a 1 that "115" reads
//! "1 1 5"; there the 1 keeps its own width, and the numbers, set flush right, still line up on
//! their last digits.

use tympan_model::geom::Rect;
use tympan_model::text::Run;

/// The glyph and advance of each digit of one style, the advance in font units.
pub(crate) struct Figures {
    glyphs: Vec<(u16, i32)>,
    /// The glyph of 1, whose width is its own where a digit follows.
    one: Option<u16>,
    cell: i32,
}

impl Figures {
    /// `digits` is each of 0 to 9 with its glyph and advance.
    pub(crate) fn new(digits: &[(char, u16, i32)]) -> Figures {
        Figures {
            glyphs: digits.iter().map(|&(_, id, w)| (id, w)).collect(),
            one: digits.iter().find(|d| d.0 == '1').map(|d| d.1),
            cell: digits.iter().map(|d| d.2).max().unwrap_or(0),
        }
    }

    /// Whether the digits have one width already, as a font's tabular figures do.
    pub(crate) fn even_already(&self) -> bool {
        self.glyphs.iter().all(|g| g.1 == self.cell)
    }

    /// Moves the digits of a run into their cells. The ink bound grows with the glyphs that
    /// move, so it still holds them all.
    pub(crate) fn set(&self, run: &mut Run) {
        let width = |id: u16| self.glyphs.iter().find(|g| g.0 == id).map(|g| g.1);
        let last = run.glyphs.iter().rposition(|g| width(g.id).is_some());
        let mut moved = 0_i32;
        let (mut least, mut most) = (0_i32, 0_i32);
        for (n, glyph) in run.glyphs.iter_mut().enumerate() {
            let narrow = Some(glyph.id) == self.one && Some(n) != last;
            let spare = width(glyph.id)
                .filter(|_| !narrow)
                .map_or(0, |w| self.cell.saturating_sub(w));
            let shift = moved.saturating_add(spare >> 1);
            glyph.x = glyph.x.saturating_add(shift);
            least = least.min(shift);
            most = most.max(shift);
            moved = moved.saturating_add(spare);
        }
        // Font units to sub-units, rounded outward.
        let size = i64::from(run.size);
        let upem = i64::from(run.upem.max(1));
        let down = |v: i32| {
            let by = i64::from(v).saturating_mul(size);
            by.checked_div_euclid(upem).unwrap_or(0)
        };
        let up = |v: i32| down(v.saturating_neg()).saturating_neg();
        let to = |v: i64| i32::try_from(v).unwrap_or(i32::MAX);
        // The digits move sideways only, as they are drawn and as they are painted.
        for ink in [&mut run.ink, &mut run.unfitted] {
            if let Some(wider) = Rect::new(
                ink.x0.saturating_add(to(down(least))),
                ink.y0,
                ink.x1.saturating_add(to(up(most))),
                ink.y1,
            ) {
                *ink = wider;
            }
        }
        run.advance = run.advance.saturating_add(to(up(moved)));
    }
}

#[cfg(test)]
mod tests {
    use tympan_model::geom::Rect;
    use tympan_model::kit::FontId;
    use tympan_model::text::{FontInstance, Glyph, Run, Takes};

    use super::Figures;

    /// "1,1" with a 1 of 300 and a 0 of 600: the first 1 keeps its width, the last has a cell.
    #[test]
    fn digits_take_one_cell_but_a_one_that_others_follow() {
        let glyph = |id, x| Glyph {
            id,
            x,
            y: 0,
            cluster: 0,
            takes: Takes {
                x: false,
                cap: true,
            },
        };
        let mut run = Run {
            text: "1,1".to_owned(),
            instance: FontInstance {
                font: FontId(0),
                weight: 400,
                optical_size: 10,
            },
            upem: 1000,
            size: 1000,
            glyphs: vec![glyph(1, 0), glyph(9, 300), glyph(1, 500)],
            advance: 800,
            ascent: 800,
            descent: 200,
            ink: Rect::new(0, -700, 800, 0).expect("a rectangle"),
            unfitted: Rect::new(0, -700, 800, 0).expect("a rectangle"),
            heights: None,
        };
        let figures = Figures::new(&[('0', 2, 600), ('1', 1, 300)]);
        assert!(!figures.even_already());
        figures.set(&mut run);
        let at: Vec<i32> = run.glyphs.iter().map(|g| g.x).collect();
        assert_eq!(at, [0, 300, 650]);
        assert_eq!((run.advance, run.ink.x0, run.ink.x1), (1100, 0, 950));
    }
}
