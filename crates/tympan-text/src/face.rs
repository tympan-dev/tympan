//! One font file and its cuts.

use harfrust::font::variation::Variation;
use harfrust::{Font, Tag};
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::Metrics;
use skrifa::outline::DrawSettings;
use skrifa::string::StringId;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tympan_model::geom::Point;
use tympan_model::kit::FontId;
use tympan_model::text::{FontInstance, Lines, Outline};

/// Default `GRAD` value for dark-theme optical SVG weight compensation when the font provides a
/// `GRAD` axis.
const DARK_GRAD: f32 = 35.0;
/// Weight step (`+35 wght`) for dark-theme optical SVG weight compensation when the font has a
/// `wght` axis but no `GRAD` axis.
const DARK_WGHT_DELTA: u16 = 35;

use crate::heights;
use crate::outline::{self, Bounds, Recorder};

/// The font's typographic family, else its plain one, in English where it says so.
pub(crate) fn family(bytes: &[u8]) -> Option<String> {
    let font = FontRef::new(bytes).ok()?;
    [StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]
        .into_iter()
        .find_map(|id| font.localized_strings(id).english_or_first())
        .map(|name| name.chars().collect())
}

/// A font file that has outlines and can be shaped with.
#[derive(Clone)]
pub(crate) struct Face {
    bytes: Vec<u8>,
    base: Font,
}

impl Face {
    /// `None` for a file that is not an SFNT font with plain glyph outlines. Colour and bitmap
    /// fonts are refused: they paint outside, or without, the outlines that are measured.
    pub(crate) fn new(bytes: &[u8]) -> Option<Face> {
        let font = FontRef::new(bytes).ok()?;
        let painted = [b"COLR", b"CBDT", b"sbix", b"SVG "]
            .iter()
            .any(|tag| font.table_data(skrifa::Tag::new(tag)).is_some());
        if painted || font.outline_glyphs().format().is_none() {
            return None;
        }
        let base = Font::new(bytes.to_vec(), 0)?;
        (base.units_per_em() > 0).then(|| Face {
            bytes: bytes.to_vec(),
            base,
        })
    }

    /// The face at the cut's weight and optical size; a font without an axis ignores it.
    pub(crate) fn at(&self, instance: FontInstance) -> Option<Located<'_>> {
        let optical = scene_units(instance.optical_size);
        let font = self
            .base
            .instance_builder()
            .variations([
                Variation::new(Tag::new(b"wght"), f32::from(instance.weight)),
                Variation::new(Tag::new(b"opsz"), optical),
            ])
            .build();
        Some(Located {
            id: instance.font,
            tables: FontRef::new(&self.bytes).ok()?,
            font,
        })
    }

    /// Clamps `weight` to this face's `wght` axis when it has one.
    pub(crate) fn clamp_weight(&self, weight: u16) -> u16 {
        let Ok(tables) = FontRef::new(&self.bytes) else {
            return weight;
        };
        let Some(axis) = tables
            .axes()
            .iter()
            .find(|axis| axis.tag() == skrifa::Tag::new(b"wght"))
        else {
            return weight;
        };
        let min = outline::whole(axis.min_value().ceil())
            .and_then(|v| u16::try_from(v).ok())
            .unwrap_or(1);
        let max = outline::whole(axis.max_value().floor())
            .and_then(|v| u16::try_from(v).ok())
            .unwrap_or(1000);
        weight.clamp(min, max)
    }

    /// Whether this face exposes a variable `GRAD` (grade) axis.
    pub(crate) fn has_grad(&self) -> bool {
        FontRef::new(&self.bytes).is_ok_and(|tables| {
            tables
                .axes()
                .iter()
                .any(|axis| axis.tag() == skrifa::Tag::new(b"GRAD"))
        })
    }

    /// The dark-theme optical cut of this face: uses `GRAD` when present (preserving advances),
    /// otherwise `+35` `wght` clamped to the font's weight range. Returns `None` when the face
    /// has neither axis or is already at its maximum weight.
    pub(crate) fn at_dark(&self, instance: FontInstance) -> Option<Located<'_>> {
        let tables = FontRef::new(&self.bytes).ok()?;
        let optical = scene_units(instance.optical_size);
        if let Some(grad_axis) = tables
            .axes()
            .iter()
            .find(|axis| axis.tag() == skrifa::Tag::new(b"GRAD"))
        {
            let grad = DARK_GRAD.clamp(grad_axis.min_value(), grad_axis.max_value());
            if (grad - grad_axis.default_value()).abs() < 0.5 {
                return None;
            }
            let font = self
                .base
                .instance_builder()
                .variations([
                    Variation::new(Tag::new(b"wght"), f32::from(instance.weight)),
                    Variation::new(Tag::new(b"opsz"), optical),
                    Variation::new(Tag::new(b"GRAD"), grad),
                ])
                .build();
            return Some(Located {
                id: instance.font,
                tables,
                font,
            });
        }
        let has_wght = tables
            .axes()
            .iter()
            .any(|axis| axis.tag() == skrifa::Tag::new(b"wght"));
        if !has_wght {
            return None;
        }
        let dark_weight = self.clamp_weight(instance.weight.saturating_add(DARK_WGHT_DELTA));
        if dark_weight == instance.weight {
            return None;
        }
        let font = self
            .base
            .instance_builder()
            .variations([
                Variation::new(Tag::new(b"wght"), f32::from(dark_weight)),
                Variation::new(Tag::new(b"opsz"), optical),
            ])
            .build();
        Some(Located {
            id: instance.font,
            tables,
            font,
        })
    }
}

/// Shifts every point of an outline horizontally by `dx` font units.
pub(crate) fn shift_outline(outline: Outline, dx: i32) -> Outline {
    if dx == 0 {
        return outline;
    }
    let shift = |p: Point| Point {
        x: p.x.saturating_add(dx),
        y: p.y,
    };
    let commands = outline
        .commands
        .into_iter()
        .map(|cmd| match cmd {
            tympan_model::geom::PathCommand::MoveTo(p) => {
                tympan_model::geom::PathCommand::MoveTo(shift(p))
            }
            tympan_model::geom::PathCommand::LineTo(p) => {
                tympan_model::geom::PathCommand::LineTo(shift(p))
            }
            tympan_model::geom::PathCommand::QuadTo(a, p) => {
                tympan_model::geom::PathCommand::QuadTo(shift(a), shift(p))
            }
            tympan_model::geom::PathCommand::CubicTo(a, b, p) => {
                tympan_model::geom::PathCommand::CubicTo(shift(a), shift(b), shift(p))
            }
            tympan_model::geom::PathCommand::Close => tympan_model::geom::PathCommand::Close,
        })
        .collect();
    Outline { commands }
}

/// Sub-units as the scene units the optical size axis is in, 1024 to one.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "the axis takes f32; shaping and outlines read the same rounded value back"
)]
fn scene_units(sub_units: i32) -> f32 {
    (f64::from(sub_units) / 1024.0) as f32
}

/// A face at one location: the only source of coordinates for shaping and for drawing.
pub(crate) struct Located<'a> {
    id: FontId,
    tables: FontRef<'a>,
    font: Font,
}

impl<'a> Located<'a> {
    /// The font's tables, which outlive this view of them.
    pub(crate) fn tables(&self) -> FontRef<'a> {
        self.tables.clone()
    }

    pub(crate) fn id(&self) -> FontId {
        self.id
    }

    pub(crate) fn font(&self) -> &Font {
        &self.font
    }

    pub(crate) fn upem(&self) -> u16 {
        self.font.units_per_em()
    }

    fn location(&self) -> LocationRef<'_> {
        LocationRef::new(self.font.normalized_coords())
    }

    /// The font's ascender above and descender below the baseline, in font units, rounded up
    /// and never negative.
    pub(crate) fn line_metrics(&self) -> Option<(i32, i32)> {
        let metrics = Metrics::new(&self.tables, Size::unscaled(), self.location());
        let above = outline::whole(metrics.ascent.ceil())?;
        let below = outline::whole((-metrics.descent).ceil())?;
        Some((above.max(0), below.max(0)))
    }

    /// The glyph's advance in font units, rounded up.
    pub(crate) fn advance(&self, glyph: u16) -> Option<i64> {
        let metrics = self.tables.glyph_metrics(Size::unscaled(), self.location());
        let width = metrics.advance_width(GlyphId::from(glyph))?;
        Some(i64::from(outline::whole(width.ceil())?))
    }

    /// The lines the letters of this cut share; `None` for a font without the letters they
    /// are measured from.
    pub(crate) fn lines(&self) -> Option<Lines> {
        let charmap = self.tables.charmap();
        let outline = |c: char| {
            let id = u16::try_from(charmap.map(c)?.to_u32()).ok()?;
            self.draw(id).map(|(outline, _)| outline)
        };
        heights::lines(&outline('x')?, &outline('H')?, &outline('o')?)
    }

    /// Draws `glyph` in the dark-theme optical cut, centred horizontally on its nominal advance
    /// when `wght` compensation is used instead of `GRAD`.
    pub(crate) fn draw_beside(
        &self,
        dark: &Located<'_>,
        has_grad: bool,
        glyph: u16,
    ) -> Option<(Outline, Option<Bounds>)> {
        let (outline, bounds) = dark.draw(glyph)?;
        let dx = if has_grad {
            0
        } else {
            let nom_adv = self.advance(glyph).unwrap_or(0);
            let dark_adv = dark.advance(glyph).unwrap_or(nom_adv);
            let half_diff = nom_adv.saturating_sub(dark_adv).checked_div(2).unwrap_or(0);
            i32::try_from(half_diff).unwrap_or(0)
        };
        Some((shift_outline(outline, dx), bounds.map(|b| b.moved(dx, 0))))
    }

    /// The glyph's path and the box of its points; no box for a blank glyph.
    pub(crate) fn draw(&self, glyph: u16) -> Option<(Outline, Option<Bounds>)> {
        let glyph = self.tables.outline_glyphs().get(GlyphId::from(glyph))?;
        let mut recorder = Recorder::default();
        let settings = DrawSettings::unhinted(Size::unscaled(), self.location());
        glyph.draw(settings, &mut recorder).ok()?;
        recorder.finish()
    }
}
