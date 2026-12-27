//! One font file and its cuts.

use harfrust::font::variation::Variation;
use harfrust::{Font, Tag};
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::Metrics;
use skrifa::outline::DrawSettings;
use skrifa::string::StringId;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tympan_model::kit::FontId;
use tympan_model::text::{FontInstance, Lines, Outline};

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

    /// The glyph's path and the box of its points; no box for a blank glyph.
    pub(crate) fn draw(&self, glyph: u16) -> Option<(Outline, Option<Bounds>)> {
        let glyph = self.tables.outline_glyphs().get(GlyphId::from(glyph))?;
        let mut recorder = Recorder::default();
        let settings = DrawSettings::unhinted(Size::unscaled(), self.location());
        glyph.draw(settings, &mut recorder).ok()?;
        recorder.finish()
    }
}
