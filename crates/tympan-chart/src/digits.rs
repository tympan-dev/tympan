//! Figures of one width for a font that has none: each digit is set in the middle of a cell as
//! wide as the widest, so that the numbers of an axis line up.

use tympan_model::geom::Rect;
use tympan_model::kit::TextStyle;
use tympan_model::text::{Line, Measure, Part};

/// The glyph and advance of each digit of one style, the advance in font units.
pub(crate) struct Digits {
    glyphs: Vec<(u16, i32)>,
    cell: i32,
}

impl Digits {
    pub(crate) fn of(measure: &dyn Measure, style: &TextStyle) -> Digits {
        let glyphs: Vec<(u16, i32)> = ('0'..='9')
            .filter_map(|digit| {
                let line = measure.shape(&format!("{digit}{digit}"), style).ok()?;
                match line.runs().next()?.glyphs.as_slice() {
                    [a, b] => Some((a.id, b.x.saturating_sub(a.x))),
                    _ => None,
                }
            })
            .collect();
        let cell = glyphs.iter().map(|g| g.1).max().unwrap_or(0);
        Digits { glyphs, cell }
    }

    /// Widens every digit of a line of one run to the cell. The ink bound grows with the glyphs
    /// that move, so it still holds them all.
    pub(crate) fn even(&self, line: &mut Line) {
        let [Part::Run { run, .. }] = line.parts.as_mut_slice() else {
            return;
        };
        // A glyph of a formula keeps its place.
        if run.advance != line.advance {
            return;
        }
        let mut moved = 0_i32;
        let (mut least, mut most) = (0_i32, 0_i32);
        for glyph in &mut run.glyphs {
            let width = self.glyphs.iter().find(|g| g.0 == glyph.id).map(|g| g.1);
            let spare = width.map_or(0, |w| self.cell.saturating_sub(w));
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
        if let Some(ink) = Rect::new(
            run.ink.x0.saturating_add(to(down(least))),
            run.ink.y0,
            run.ink.x1.saturating_add(to(up(most))),
            run.ink.y1,
        ) {
            run.ink = ink;
        }
        run.advance = run.advance.saturating_add(to(up(moved)));
        (line.ink, line.advance) = (run.ink, run.advance);
    }
}

#[cfg(test)]
mod tests {
    use tympan_model::geom::Rect;
    use tympan_model::kit::FontId;
    use tympan_model::text::{FontInstance, Glyph, Line, Run};

    use super::Digits;

    #[test]
    fn digits_take_one_cell_and_the_ink_still_holds_them() {
        let glyph = |id, x| Glyph {
            id,
            x,
            y: 0,
            cluster: 0,
        };
        let mut line = Line::from(Run {
            text: "1.0".to_owned(),
            instance: FontInstance {
                font: FontId(0),
                weight: 400,
                optical_size: 10,
            },
            upem: 1000,
            size: 1000,
            glyphs: vec![glyph(1, 0), glyph(9, 300), glyph(2, 500)],
            advance: 1100,
            ascent: 800,
            descent: 200,
            ink: Rect::new(0, -700, 1100, 0).expect("a rectangle"),
        });
        let digits = Digits {
            glyphs: vec![(1, 300), (2, 600)],
            cell: 600,
        };
        digits.even(&mut line);
        let at: Vec<i32> = line.runs().flat_map(|r| &r.glyphs).map(|g| g.x).collect();
        assert_eq!(at, [150, 600, 800]);
        assert_eq!((line.advance, line.ink.x0, line.ink.x1), (1400, 0, 1400));
    }
}
