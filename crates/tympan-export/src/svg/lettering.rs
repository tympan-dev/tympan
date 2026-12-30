//! The words of the file: glyph outlines defined once and used, or selectable text.

use std::collections::BTreeMap;

use tympan_kernel::fit;
use tympan_model::geom::Point;
use tympan_model::kit::Rgb8;
use tympan_model::text::{FontInstance, Glyph, Line, Outlines, Part, Run};

use super::SvgError;
use super::data::{hex, luma, optical_fit, pair, path_data};
use super::page::Page;
use crate::decimal::font_scale;
use crate::selectable::{self, FontBook};

/// What tells one definition of a glyph from another: its cut, itself, where it is fitted the
/// size, its height over the baseline, whether it takes the lowercase line, and whether dark-theme
/// optical weight compensation is active.
type Defined = (FontInstance, u16, Option<(i32, i32, bool)>, bool);

/// One sub-unit in scene units, `1 / 1024`, which is exact.
const SUBUNIT: &str = "0.0009765625";

/// How the file writes type.
pub(super) struct Lettering<'a> {
    outlines: &'a dyn Outlines,
    background: Rgb8,
    /// The id of each glyph already defined; `None` for a blank one.
    glyphs: BTreeMap<Defined, Option<String>>,
    /// Embedded subsetted WOFF2 fonts when `selectable_text` is enabled.
    fonts: Option<FontBook>,
}

impl<'a> Lettering<'a> {
    pub(super) fn new(
        outlines: &'a dyn Outlines,
        background: Rgb8,
        fonts: Option<FontBook>,
    ) -> Self {
        Self {
            outlines,
            background,
            glyphs: BTreeMap::new(),
            fonts,
        }
    }

    /// The `@font-face` rules of the selectable text written; empty where there is none.
    pub(super) fn style(&self) -> String {
        self.fonts
            .as_ref()
            .map_or_else(String::new, FontBook::style_element)
    }

    pub(super) fn text(
        &mut self,
        page: &mut Page,
        line: &Line,
        origin: Point,
        color: Rgb8,
    ) -> Result<(), SvgError> {
        let from_origin = |p: Point| Point {
            x: origin.x.saturating_add(p.x),
            y: origin.y.saturating_add(p.y),
        };
        let mut pending = Vec::new();
        for part in &line.parts {
            match part {
                Part::Run { at, run } => {
                    let at = from_origin(*at);
                    if self.fonts.is_some() && FontBook::can_select(run) {
                        let fitted = optical_fit(run);
                        let dark = fitted.is_none()
                            && luma(self.background) < 128
                            && luma(color) > luma(self.background);
                        if let Some(fonts) = &mut self.fonts {
                            let clusters =
                                fonts.register_run(run, at, fitted, dark, self.outlines)?;
                            pending.extend(clusters);
                        }
                    } else {
                        if !pending.is_empty() {
                            page.body
                                .push_str(&selectable::format_text(&pending, color));
                            pending.clear();
                        }
                        self.run(page, run, at, color)?;
                    }
                }
                Part::Rule { rect } => {
                    if !pending.is_empty() {
                        page.body
                            .push_str(&selectable::format_text(&pending, color));
                        pending.clear();
                    }
                    let (low, high) = (
                        from_origin(Point {
                            x: rect.x0,
                            y: rect.y0,
                        }),
                        from_origin(Point {
                            x: rect.x1,
                            y: rect.y1,
                        }),
                    );
                    let corners = [
                        low,
                        Point {
                            x: high.x,
                            y: low.y,
                        },
                        high,
                        Point {
                            x: low.x,
                            y: high.y,
                        },
                    ];
                    page.polygon(&corners, color);
                }
            }
        }
        if !pending.is_empty() {
            page.body
                .push_str(&selectable::format_text(&pending, color));
        }
        Ok(())
    }

    fn run(
        &mut self,
        page: &mut Page,
        run: &Run,
        origin: Point,
        color: Rgb8,
    ) -> Result<(), SvgError> {
        let mut uses = String::new();
        // Standard SVGs emit pure unfitted optical glyph outlines; only explicitly snapped
        // drawings (`heights.level == true`) apply vertical pixel-fitting.
        let fitted = optical_fit(run);
        let dark =
            fitted.is_none() && luma(self.background) < 128 && luma(color) > luma(self.background);
        for glyph in &run.glyphs {
            let Some(id) = self.glyph(page, run, glyph, fitted, dark)? else {
                continue;
            };
            uses.push_str(&format!("<use href=\"#{id}\" x=\"{}\"", glyph.x));
            // A fitted definition stands at its height already.
            if glyph.y != 0 && fitted.is_none() {
                uses.push_str(&format!(" y=\"{}\"", glyph.y));
            }
            uses.push_str("/>");
        }
        if !uses.is_empty() {
            let scale = font_scale(run.size, run.upem);
            let upright = if fitted.is_some() { SUBUNIT } else { &scale };
            // Glyphs have y upwards, the drawing downwards: the second factor flips them.
            page.body.push_str(&format!(
                "<g transform=\"translate({}) scale({scale} -{upright})\" fill=\"{}\">{uses}</g>\n",
                pair(origin),
                hex(color)
            ));
        }
        Ok(())
    }

    /// The id of a glyph's definition, written on first use; `None` for a blank glyph.
    fn glyph(
        &mut self,
        page: &mut Page,
        run: &Run,
        glyph: &Glyph,
        fitted: Option<fit::Fit>,
        dark: bool,
    ) -> Result<Option<String>, SvgError> {
        let apart = fitted.map(|_| (run.size, glyph.y, glyph.takes.x));
        let defined = (run.instance, glyph.id, apart, dark);
        if let Some(known) = self.glyphs.get(&defined) {
            return Ok(known.clone());
        }
        let outline = if dark {
            self.outlines.dark_outline(run.instance, glyph.id)
        } else {
            self.outlines.outline(run.instance, glyph.id)
        }
        .ok_or(SvgError::MissingOutline {
            instance: run.instance,
            glyph: glyph.id,
        })?;
        let id = (!outline.commands.is_empty())
            .then(|| format!("{}-g{}", page.prefix, self.glyphs.len()));
        if let Some(id) = &id {
            let d = path_data(&outline.commands, |p| {
                let y = match &fitted {
                    Some(on) => fit(glyph.y.saturating_add(p.y), on, glyph.takes),
                    None => p.y,
                };
                format!("{} {y}", p.x)
            });
            page.defs
                .push_str(&format!("<path id=\"{id}\" d=\"{d}\"/>\n"));
        }
        self.glyphs.insert(defined, id.clone());
        Ok(id)
    }
}
