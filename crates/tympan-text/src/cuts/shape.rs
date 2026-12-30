//! The measured run of one string in one cut.

use std::collections::BTreeMap;

use tympan_model::kit::{Feature, TextStyle};
use tympan_model::text::{FontInstance, Glyph, Heights, Run, Takes, TextError};

use super::{Cuts, ShapeFail};
use crate::face::Located;
use crate::heights;
use crate::join::union_rect;
use crate::outline::Bounds;
use crate::shaping::{all_missing, shape_buffer};
use crate::units::{div_ceil, ink_box, round_div, scaled, to_i32};

impl Cuts {
    pub(super) fn shape(
        &self,
        located: &Located<'_>,
        instance: FontInstance,
        text: &str,
        style: &TextStyle,
    ) -> Result<Run, ShapeFail> {
        // Letters that are spaced apart are not joined: no optional ligature in a tracked role.
        // A later feature of the same tag wins, so these follow the kit's own.
        let unjoined = ["liga", "clig"]
            .into_iter()
            .filter(|_| style.tracking > 0)
            .filter_map(|tag| Feature::new(tag, 0));
        let features: Vec<Feature> = style.features.iter().copied().chain(unjoined).collect();
        let shaped = shape_buffer(located, text, &features).map_err(ShapeFail::Error)?;
        let lacks = all_missing(located, text, &shaped);
        if !lacks.is_empty() {
            return Err(ShapeFail::Lacks(lacks));
        }

        let bad = || ShapeFail::Error(TextError::BadFont(instance.font));
        let upem = located.upem();
        // Every sum and product below is in i128 over values from i32 and u16, so none can
        // reach the limit; a saturated one would still fail `to_i32` as `TooLarge`.
        let size = i128::from(style.size);
        let per_em = i128::from(upem);
        let tracking = i128::from(style.tracking);

        let infos = shaped.glyph_infos();
        let mut glyphs = Vec::with_capacity(infos.len());
        let lines = *self
            .lines
            .borrow_mut()
            .entry(instance)
            .or_insert_with(|| located.lines());
        let dark = self.located_dark(instance);
        // Of each glyph: nominal bounds, dark-compensated bounds, and whether it reaches x-height.
        let mut seen: BTreeMap<u16, (Option<Bounds>, Option<Bounds>, bool)> = BTreeMap::new();
        let mut ink: Option<Bounds> = None;
        let mut dark_ink: Option<Bounds> = None;
        // In font units; `clusters` counts the clusters already set, for the tracking.
        let (mut pen_x, mut pen_y, mut clusters) = (0_i128, 0_i128, 0_i128);
        let mut following = infos.iter().skip(1);
        for (info, position) in infos.iter().zip(shaped.glyph_positions()) {
            let id = u16::try_from(info.glyph_id).map_err(|_overflow| bad())?;
            // Rounded from the start of the line each time, so the error never accumulates.
            let shift = round_div(
                clusters.saturating_mul(tracking).saturating_mul(per_em),
                size,
            );
            let x = pen_x
                .saturating_add(i128::from(position.x_offset))
                .saturating_add(shift);
            let y = pen_y.saturating_add(i128::from(position.y_offset));
            let glyph = Glyph {
                id,
                x: to_i32(x).map_err(ShapeFail::Error)?,
                y: to_i32(y).map_err(ShapeFail::Error)?,
                cluster: usize::try_from(info.cluster)
                    .map_err(|_overflow| ShapeFail::Error(TextError::TooLarge))?,
                takes: Takes {
                    x: false,
                    cap: true,
                },
            };
            let (bounds, dark_bounds, reaches) = match seen.get(&id) {
                Some(known) => *known,
                None => {
                    let (outline, bounds) = located.draw(id).ok_or_else(bad)?;
                    let dark_bounds = dark
                        .as_ref()
                        .and_then(|(dark_loc, has_grad)| {
                            located.draw_beside(dark_loc, *has_grad, id)
                        })
                        .and_then(|(_, b)| b);
                    let reaches = lines.is_some_and(|lines| heights::reaches(&outline, &lines));
                    seen.insert(id, (bounds, dark_bounds, reaches));
                    (bounds, dark_bounds, reaches)
                }
            };
            let glyph = Glyph {
                takes: Takes {
                    x: reaches && heights::may_reach(text, glyph.cluster),
                    ..glyph.takes
                },
                ..glyph
            };
            if let Some(bounds) = bounds {
                Bounds::grow(&mut ink, bounds.moved(glyph.x, glyph.y));
            }
            if let Some(dark_bounds) = dark_bounds {
                Bounds::grow(&mut dark_ink, dark_bounds.moved(glyph.x, glyph.y));
            }
            glyphs.push(glyph);

            pen_x = pen_x.saturating_add(i128::from(position.x_advance));
            pen_y = pen_y.saturating_add(i128::from(position.y_advance));
            // Tracking follows a cluster, not each of its glyphs: an accent stays on its base.
            if following
                .next()
                .is_none_or(|next| next.cluster != info.cluster)
            {
                clusters = clusters.saturating_add(1);
            }
        }

        let spread = clusters.saturating_mul(tracking).saturating_mul(per_em);
        let advance = div_ceil(pen_x.saturating_mul(size).saturating_add(spread), per_em).max(0);
        let (ascender, descender) = located.line_metrics().ok_or_else(bad)?;
        heights::share(&mut glyphs);
        let ink = ink.unwrap_or_default();
        let heights = match lines {
            Some(lines) => Some(Heights {
                lines,
                high: to_i32(ink.y_max.into()).map_err(ShapeFail::Error)?,
                low: to_i32(ink.y_min.into()).map_err(ShapeFail::Error)?,
                level: false,
            }),
            None => None,
        };
        let unfitted = ink_box(ink, size, per_em).map_err(ShapeFail::Error)?;
        let dark_unfitted = dark_ink
            .map(|b| ink_box(b, size, per_em))
            .transpose()
            .map_err(ShapeFail::Error)?;

        let mut run = Run {
            text: text.to_owned(),
            instance,
            upem,
            size: style.size,
            glyphs,
            advance: to_i32(advance).map_err(ShapeFail::Error)?,
            ascent: to_i32(div_ceil(scaled(ascender.into(), size), per_em))
                .map_err(ShapeFail::Error)?,
            descent: to_i32(div_ceil(scaled(descender.into(), size), per_em))
                .map_err(ShapeFail::Error)?,
            ink: unfitted,
            unfitted,
            heights,
        };
        // `Run::ink` is the outward-rounded union of nominal unfitted, dark-compensated unfitted,
        // and fitted glyph boxes so both pure optical (light & dark) SVGs and fitted rasters stay
        // strictly inside the checked `Role::Label` rectangle.
        let mut combined = union_rect(Some(unfitted), run.painted());
        if let Some(dark_rect) = dark_unfitted {
            combined = union_rect(Some(combined), dark_rect);
        }
        run.ink = combined;
        Ok(run)
    }
}
