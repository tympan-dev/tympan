use rustybuzz::{
    Face, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use std::fmt::Write;

/// One set of glyph positions drives both measurement and vector export.
pub struct Run {
    pub width: f64,
    pub svg: String,
    pub missing: Vec<usize>,
}
struct Pen(String);
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        write!(self.0, "M{x} {y}").unwrap();
    }
    fn line_to(&mut self, x: f32, y: f32) {
        write!(self.0, "L{x} {y}").unwrap();
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        write!(self.0, "Q{x1} {y1} {x} {y}").unwrap();
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        write!(self.0, "C{x1} {y1} {x2} {y2} {x} {y}").unwrap();
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

pub fn face(name: &str) -> Result<Face<'static>, String> {
    let data: &[u8] = match name {
        "space-bold" => include_bytes!("../fonts/SpaceGrotesk_700Bold.ttf"),
        "dm-bold" => include_bytes!("../fonts/DMSans_700Bold.ttf"),
        "dm" => include_bytes!("../fonts/DMSans_400Regular.ttf"),
        _ => {
            return Err(format!(
                "unknown font '{name}'. Choose space-bold, dm-bold or dm"
            ));
        }
    };
    Face::from_slice(data, 0).ok_or_else(|| format!("invalid bundled font {name}"))
}

pub fn shape(text: &str, font: &Face, size: f64) -> Run {
    let mut buf = UnicodeBuffer::new();
    buf.push_str(text);
    buf.guess_segment_properties();
    let shaped = rustybuzz::shape(font, &[], buf);
    let scale = size / f64::from(font.units_per_em());
    let mut svg = format!(r#"<g transform="scale({scale} -{scale})">"#);
    let mut missing = vec![];
    let mut cursor = 0i64;
    for (g, p) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        if g.glyph_id == 0 {
            missing.push(g.cluster as usize);
        }
        let mut pen = Pen(String::new());
        if font
            .outline_glyph(GlyphId(g.glyph_id as u16), &mut pen)
            .is_some()
        {
            write!(
                svg,
                r#"<path transform="translate({} {})" d="{}"/>"#,
                cursor + i64::from(p.x_offset),
                p.y_offset,
                pen.0
            )
            .unwrap();
        }
        cursor += i64::from(p.x_advance);
    }
    svg.push_str("</g>");
    Run {
        width: cursor as f64 * scale,
        svg,
        missing,
    }
}
