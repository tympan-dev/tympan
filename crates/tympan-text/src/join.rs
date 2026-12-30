//! Several runs, in different cuts, as one line.

use tympan_model::geom::{Point, Rect};
use tympan_model::kit::TextStyle;
use tympan_model::text::{Line, Part, Run, TextError};

use crate::Fonts;
use crate::units::to_i32;

impl Fonts {
    /// The runs of one line side by side.
    pub(crate) fn join_runs(
        &self,
        mut runs: Vec<Run>,
        style: &TextStyle,
    ) -> Result<Line, TextError> {
        let single_primary = runs.len() == 1
            && runs
                .first()
                .is_some_and(|only| only.size == style.size && only.instance.font == style.font);
        if single_primary && let Some(run) = runs.pop() {
            return Ok(Line::from(run));
        }
        let plain = self.run("", style)?;
        if runs.is_empty() {
            return Ok(Line::from(plain));
        }
        let mut parts = Vec::with_capacity(runs.len());
        let mut pen = 0_i32;
        let mut ascent = plain.ascent;
        let mut descent = plain.descent;
        let mut ink: Option<Rect> = None;
        let mut unfitted: Option<Rect> = None;
        for run in runs {
            if run.unfitted.x0 < run.unfitted.x1 && run.unfitted.y0 < run.unfitted.y1 {
                let shifted_ink = shift_rect(run.ink, pen)?;
                let shifted_unfitted = shift_rect(run.unfitted, pen)?;
                ink = Some(union_rect(ink, shifted_ink));
                unfitted = Some(union_rect(unfitted, shifted_unfitted));
            }
            ascent = ascent.max(run.ascent);
            descent = descent.max(run.descent);
            let advance = run.advance;
            parts.push(Part::Run {
                at: Point { x: pen, y: 0 },
                run,
            });
            pen = pen.checked_add(advance).ok_or(TextError::TooLarge)?;
        }
        Ok(Line {
            parts,
            advance: pen.max(0),
            em: style.size,
            ascent,
            descent,
            ink: ink.unwrap_or(plain.ink),
            unfitted: unfitted.unwrap_or(plain.unfitted),
            over: 0,
            under: 0,
        })
    }
}

fn shift_rect(rect: Rect, dx: i32) -> Result<Rect, TextError> {
    let along = |x: i32| to_i32(i128::from(x).saturating_add(i128::from(dx)));
    Ok(Rect {
        x0: along(rect.x0)?,
        x1: along(rect.x1)?,
        ..rect
    })
}

pub(crate) fn union_rect(all: Option<Rect>, rect: Rect) -> Rect {
    all.map_or(rect, |all| Rect {
        x0: all.x0.min(rect.x0),
        y0: all.y0.min(rect.y0),
        x1: all.x1.max(rect.x1),
        y1: all.y1.max(rect.y1),
    })
}
