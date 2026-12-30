//! The shaped text of one edge label.

use tympan_model::kit::TextStyle;
use tympan_model::text::{Line, Measure, TextError};

use crate::block::{Floors, add, air, drop_for, reach, sub, up_whole};

/// One edge label, shaped.
pub(crate) struct Text {
    /// Each line, its baseline below the first one's, and its visible width.
    pub(super) lines: Vec<(Line, i64, i64)>,
    /// How far lines overhang their advance on the left and right.
    pub(super) overhang: (i64, i64),
    pub width: i64,
    /// From the first baseline up, and down, by the font's metrics.
    pub(super) above: i64,
    pub(super) below: i64,
}

impl Text {
    pub(crate) fn shape(
        text: &str,
        style: &TextStyle,
        measure: &dyn Measure,
    ) -> Result<Text, TextError> {
        let line_height = i64::from(style.line_height).max(0);
        let tracking = i64::from(style.tracking);
        let mut made = Text {
            lines: Vec::new(),
            overhang: (0, 0),
            width: 0,
            above: 0,
            below: 0,
        };
        let mut widest = 0;
        let mut down = 0;
        // Each line's baseline, from the first, and its lowest ink so far.
        let mut inked_floors = Floors::default();
        let mut deep = false;
        for (i, line) in measure.shape_lines(text, style)?.into_iter().enumerate() {
            let visible = sub(i64::from(line.advance), tracking).max(0);
            widest = widest.max(visible);
            made.overhang.0 = made.overhang.0.max(sub(0, i64::from(line.ink.x0)));
            made.overhang.1 = made.overhang.1.max(sub(i64::from(line.ink.x1), visible));
            let inked = line.unfitted.x0 < line.unfitted.x1 && line.unfitted.y0 < line.unfitted.y1;
            if i == 0 {
                made.above = i64::from(line.ascent);
                if inked {
                    let top = sub(0, reach(&line).0);
                    if top > made.above {
                        made.above = up_whole(top);
                    }
                }
            }
            // A formula taller than its line keeps clear of the line above.
            if i > 0 {
                down = add(down, i64::from(line.over));
            }
            if inked {
                let (high, low) = reach(&line);
                let ink_top = add(down, high);
                let air = if line.over > 0 || deep { air(style) } else { 0 };
                let floor = inked_floors.under(down);
                down = add(down, drop_for(floor.map(|f| add(f, air)), ink_top));
                inked_floors.push(down, low);
            }
            made.below = made.below.max(add(down, i64::from(line.descent)));
            if inked {
                made.below = made.below.max(add(down, reach(&line).1));
            }
            let under = i64::from(line.under);
            deep = under > 0;
            made.lines.push((line, down, visible));
            down = add(down, add(line_height, under));
        }
        made.width = up_whole(add(widest, add(made.overhang.0, made.overhang.1)));
        Ok(made)
    }

    pub(crate) fn height(&self) -> i64 {
        up_whole(add(self.above, self.below))
    }
}
