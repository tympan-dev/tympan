//! Selectable SVG text: maps measured [`Run`] clusters to minimal subsetted WOFF2 fonts and
//! emits `<text>` / `<tspan>` elements with explicit glyph positions.

use std::collections::BTreeMap;

use tympan_kernel::fit;
use tympan_model::geom::{PathCommand, Point};
use tympan_model::kit::Rgb8;
use tympan_model::text::{FontInstance, Glyph, Outline, Outlines, Run};

use crate::decimal::decimal;
use crate::svg::{SvgError, escape, hex_color};
use crate::woff2::{self, SubsetFont, SubsetGlyph};

/// Key identifying one static subsetted font face inside an SVG document.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FaceKey {
    instance: FontInstance,
    upem: u16,
    dark: bool,
    fitted_size: Option<i32>,
    /// Conflict slot: `0` normally; increments only when the same Unicode scalar maps to a
    /// different glyph outline in the same cut (such as proportional vs tabular `tnum` digits).
    slot: usize,
}

/// Key identifying one unique glyph outline inside a [`FaceBuilder`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct GlyphKey {
    source_id: u16,
    /// Present only when vertical pixel-fitting is active (`--snap-width`).
    fitted_y_x: Option<(i32, bool)>,
}

/// Accumulates the glyphs, `cmap`, and ligatures for one embedded WOFF2 font.
struct FaceBuilder {
    family_name: String,
    upem: u16,
    ascender: i16,
    descender: i16,
    glyphs: Vec<SubsetGlyph>,
    by_source: BTreeMap<GlyphKey, u16>,
    cmap: BTreeMap<char, u16>,
    cmap_source: BTreeMap<char, Option<GlyphKey>>,
    ligatures: BTreeMap<Vec<u16>, u16>,
    ligature_source: BTreeMap<Vec<u16>, GlyphKey>,
}

impl FaceBuilder {
    fn new(family_name: String, upem: u16, ascender: i16, descender: i16) -> Self {
        let notdef_advance = upem.checked_div(2).unwrap_or(500);
        Self {
            family_name,
            upem,
            ascender,
            descender,
            glyphs: vec![SubsetGlyph {
                outline: Outline::default(),
                advance: notdef_advance,
            }],
            by_source: BTreeMap::new(),
            cmap: BTreeMap::new(),
            cmap_source: BTreeMap::new(),
            ligatures: BTreeMap::new(),
            ligature_source: BTreeMap::new(),
        }
    }

    fn update_metrics(&mut self, ascender: i16, descender: i16) {
        self.ascender = self.ascender.max(ascender);
        self.descender = self.descender.min(descender);
    }

    fn can_map_char(&self, ch: char, key: GlyphKey) -> bool {
        match self.cmap_source.get(&ch) {
            None => true,
            Some(Some(existing)) => *existing == key,
            Some(None) => false,
        }
    }

    fn ensure_glyph(&mut self, key: GlyphKey, outline: Outline, advance: u16) -> u16 {
        if let Some(&gid) = self.by_source.get(&key) {
            return gid;
        }
        let gid = u16::try_from(self.glyphs.len()).unwrap_or(u16::MAX);
        self.glyphs.push(SubsetGlyph { outline, advance });
        self.by_source.insert(key, gid);
        gid
    }

    fn insert_char(&mut self, ch: char, key: GlyphKey, outline: Outline, advance: u16) {
        let gid = self.ensure_glyph(key, outline, advance);
        self.cmap.insert(ch, gid);
        self.cmap_source.insert(ch, Some(key));
    }

    fn can_map_ligature(&self, chars: &[char], key: GlyphKey) -> bool {
        let mut comp_gids = Vec::with_capacity(chars.len());
        for &ch in chars {
            let Some(&gid) = self.cmap.get(&ch) else {
                // Component not mapped yet: a new empty component glyph cannot conflict.
                return true;
            };
            comp_gids.push(gid);
        }
        match self.ligature_source.get(&comp_gids) {
            None => true,
            Some(existing) => *existing == key,
        }
    }

    fn insert_ligature(&mut self, chars: &[char], key: GlyphKey, outline: Outline, advance: u16) {
        let mut comp_gids = Vec::with_capacity(chars.len());
        for &ch in chars {
            let gid = match self.cmap.get(&ch) {
                Some(&existing) => existing,
                None => {
                    let placeholder = u16::try_from(self.glyphs.len()).unwrap_or(u16::MAX);
                    self.glyphs.push(SubsetGlyph {
                        outline: Outline::default(),
                        advance: 0,
                    });
                    self.cmap.insert(ch, placeholder);
                    self.cmap_source.insert(ch, None);
                    placeholder
                }
            };
            comp_gids.push(gid);
        }
        let lig_gid = self.ensure_glyph(key, outline, advance);
        self.ligatures.insert(comp_gids.clone(), lig_gid);
        self.ligature_source.insert(comp_gids, key);
    }

    fn to_subset_font(&self) -> SubsetFont {
        SubsetFont {
            family_name: self.family_name.clone(),
            upem: self.upem,
            ascender: self.ascender,
            descender: self.descender,
            glyphs: self.glyphs.clone(),
            cmap: self.cmap.clone(),
            ligatures: self.ligatures.clone(),
        }
    }
}

/// One placed text cluster ready to be written into `<text>` / `<tspan>`.
pub(crate) struct PlacedCluster {
    pub(crate) family: String,
    pub(crate) size: i32,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) text: String,
    /// Whether this cluster can be grouped into a multi-character `x="x0 x1 ..."` list
    /// (true only for a single BMP character).
    pub(crate) simple_bmp: bool,
}

/// Collects subsetted WOFF2 fonts across all selectable runs in an SVG document.
pub(crate) struct FontBook {
    family_prefix: String,
    order: Vec<FaceKey>,
    faces: BTreeMap<FaceKey, FaceBuilder>,
}

impl FontBook {
    pub(crate) fn new(id_prefix: &str) -> Self {
        let family_prefix = if id_prefix.starts_with(|c: char| c.is_ascii_alphabetic()) {
            id_prefix.to_owned()
        } else {
            format!("f{id_prefix}")
        };
        Self {
            family_prefix,
            order: Vec::new(),
            faces: BTreeMap::new(),
        }
    }

    /// Whether `run` has a clean cluster-to-glyph correspondence suitable for `<text>`.
    /// Math formula runs (`advance == 0 && ascent == 0 && descent == 0 && heights.is_none()`)
    /// and complex 1-to-N decompositions return `false` and fall back to vector outlines.
    pub(crate) fn can_select(run: &Run) -> bool {
        if run.text.is_empty() || run.glyphs.is_empty() {
            return false;
        }
        if run.advance == 0 && run.ascent == 0 && run.descent == 0 && run.heights.is_none() {
            return false;
        }
        let mut prev_cluster: Option<usize> = None;
        for glyph in &run.glyphs {
            if glyph.cluster >= run.text.len() || !run.text.is_char_boundary(glyph.cluster) {
                return false;
            }
            if let Some(prev) = prev_cluster
                && glyph.cluster <= prev
            {
                // Repeated cluster (1-to-N decomposition) or non-monotonic (RTL/reordered):
                // outline cleanly so glyph order and marks stay exact.
                return false;
            }
            prev_cluster = Some(glyph.cluster);
        }
        // First glyph must start at byte 0 so no leading text is dropped.
        if run.glyphs.first().map(|g| g.cluster) != Some(0) {
            return false;
        }
        // Reject implausibly long single-glyph slices (> 4 chars); normal ligatures are 2..=4.
        for (i, glyph) in run.glyphs.iter().enumerate() {
            let end = run
                .glyphs
                .get(i.saturating_add(1))
                .map_or(run.text.len(), |next| next.cluster);
            let slice = run.text.get(glyph.cluster..end).unwrap_or_default();
            let count = slice.chars().count();
            if count == 0 || count > 4 {
                return false;
            }
        }
        true
    }

    /// Registers every glyph of `run` into minimal subsetted WOFF2 fonts and returns the placed
    /// clusters in drawing order.
    pub(crate) fn register_run(
        &mut self,
        run: &Run,
        origin: Point,
        fitted: Option<fit::Fit>,
        dark: bool,
        outlines: &dyn Outlines,
    ) -> Result<Vec<PlacedCluster>, SvgError> {
        let upem = run.upem.max(1);
        let (ascender, descender) = run_line_metrics(run, upem);
        let run_advance_fu = round_div_i64(
            i64::from(run.advance).saturating_mul(i64::from(upem)),
            i64::from(run.size.max(1)),
        );
        let mut placed = Vec::with_capacity(run.glyphs.len());

        for (idx, glyph) in run.glyphs.iter().enumerate() {
            let end = run
                .glyphs
                .get(idx.saturating_add(1))
                .map_or(run.text.len(), |next| next.cluster);
            let slice = run.text.get(glyph.cluster..end).unwrap_or_default();
            let chars: Vec<char> = slice.chars().collect();
            let raw_outline = if dark {
                outlines.dark_outline(run.instance, glyph.id)
            } else {
                outlines.outline(run.instance, glyph.id)
            }
            .ok_or(SvgError::MissingOutline {
                instance: run.instance,
                glyph: glyph.id,
            })?;

            let (outline, fitted_y_x) = match fitted {
                Some(on) => (
                    fit_outline(&raw_outline, glyph, &on, upem, run.size),
                    Some((glyph.y, glyph.takes.x)),
                ),
                None => (raw_outline, None),
            };
            let glyph_key = GlyphKey {
                source_id: glyph.id,
                fitted_y_x,
            };

            let adv_fu = match run.glyphs.get(idx.saturating_add(1)) {
                Some(next) => i64::from(next.x).saturating_sub(i64::from(glyph.x)),
                None => run_advance_fu.saturating_sub(i64::from(glyph.x)),
            };
            let advance = u16::try_from(adv_fu.clamp(0, i64::from(u16::MAX))).unwrap_or(0);

            let base_key = FaceKey {
                instance: run.instance,
                upem,
                dark,
                fitted_size: fitted.map(|_| run.size),
                slot: 0,
            };
            let family = self.place_in_face(
                base_key, ascender, descender, &chars, glyph_key, outline, advance,
            );

            let x = glyph_subunits(origin.x, glyph.x, run.size, upem, false);
            let y = if fitted.is_some() {
                origin.y
            } else {
                glyph_subunits(origin.y, glyph.y, run.size, upem, true)
            };
            let simple_bmp = matches!(chars.as_slice(), [ch] if u32::from(*ch) <= 0xffff);
            placed.push(PlacedCluster {
                family,
                size: run.size,
                x,
                y,
                text: slice.to_owned(),
                simple_bmp,
            });
        }
        Ok(placed)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal helper passing the face key, metrics, and glyph data together"
    )]
    fn place_in_face(
        &mut self,
        mut key: FaceKey,
        ascender: i16,
        descender: i16,
        chars: &[char],
        glyph_key: GlyphKey,
        outline: Outline,
        advance: u16,
    ) -> String {
        loop {
            let fits = match self.faces.get(&key) {
                None => true,
                Some(face) => match chars {
                    [ch] => face.can_map_char(*ch, glyph_key),
                    multi => face.can_map_ligature(multi, glyph_key),
                },
            };
            if fits {
                break;
            }
            key.slot = key.slot.saturating_add(1);
        }
        if !self.faces.contains_key(&key) {
            let idx = self.order.len();
            let family = format!("{}-f{idx}", self.family_prefix);
            self.order.push(key);
            self.faces
                .insert(key, FaceBuilder::new(family, key.upem, ascender, descender));
        }
        if let Some(face) = self.faces.get_mut(&key) {
            face.update_metrics(ascender, descender);
            match chars {
                [ch] => face.insert_char(*ch, glyph_key, outline, advance),
                multi => face.insert_ligature(multi, glyph_key, outline, advance),
            }
            face.family_name.clone()
        } else {
            String::new()
        }
    }

    /// Emits `<style>...</style>\n` containing one `@font-face` rule per embedded WOFF2 font,
    /// or an empty string if no selectable text was registered.
    pub(crate) fn style_element(&self) -> String {
        if self.order.is_empty() {
            return String::new();
        }
        let mut out = String::from("<style>\n");
        for key in &self.order {
            let Some(face) = self.faces.get(key) else {
                continue;
            };
            let woff2_bytes = woff2::encode(&face.to_subset_font());
            let b64 = woff2::base64(&woff2_bytes);
            out.push_str(&format!(
                "@font-face{{font-family:'{}';font-style:normal;font-weight:400;\
                 src:url(data:font/woff2;base64,{b64}) format('woff2');}}\n",
                face.family_name
            ));
        }
        out.push_str("</style>\n");
        out
    }
}

/// Formats a contiguous sequence of placed clusters on one line into a single `<text>` element.
pub(crate) fn format_text(clusters: &[PlacedCluster], color: Rgb8) -> String {
    let Some(first) = clusters.first() else {
        return String::new();
    };
    let fill = hex_color(color);
    let same_family = clusters.iter().all(|c| c.family == first.family);
    let same_size = clusters.iter().all(|c| c.size == first.size);
    let same_y = clusters.iter().all(|c| c.y == first.y);
    let all_simple = clusters.iter().all(|c| c.simple_bmp);

    // Fast path: one uniform run of BMP characters on one baseline -> single `<text>` element.
    if same_family && same_size && same_y && all_simple {
        let xs: Vec<String> = clusters.iter().map(|c| decimal(c.x)).collect();
        let text: String = clusters.iter().map(|c| c.text.as_str()).collect();
        return format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\" fill=\"{fill}\" \
             xml:space=\"preserve\">{}</text>\n",
            xs.join(" "),
            decimal(first.y),
            first.family,
            decimal(first.size),
            escape(&text),
        );
    }

    // Multi-span path: hoist shared family/size/y onto `<text>` and group runs into `<tspan>`s.
    let base_y = first.y;
    let mut out = format!("<text y=\"{}\"", decimal(base_y));
    if same_family {
        out.push_str(&format!(" font-family=\"{}\"", first.family));
    }
    if same_size {
        out.push_str(&format!(" font-size=\"{}\"", decimal(first.size)));
    }
    out.push_str(&format!(" fill=\"{fill}\" xml:space=\"preserve\">"));

    let mut i = 0_usize;
    let mut prev_y = base_y;
    while i < clusters.len() {
        let Some(start) = clusters.get(i) else {
            break;
        };
        if !start.simple_bmp {
            // Ligature or non-BMP cluster: single `x` value on its own `<tspan>`.
            out.push_str(&format!("<tspan x=\"{}\"", decimal(start.x)));
            if start.y != prev_y {
                out.push_str(&format!(" y=\"{}\"", decimal(start.y)));
                prev_y = start.y;
            }
            if !same_family {
                out.push_str(&format!(" font-family=\"{}\"", start.family));
            }
            if !same_size {
                out.push_str(&format!(" font-size=\"{}\"", decimal(start.size)));
            }
            out.push_str(&format!(">{}</tspan>", escape(&start.text)));
            i = i.saturating_add(1);
            continue;
        }
        // Coalesce consecutive simple BMP clusters sharing `(family, size, y)`.
        let mut end = i.saturating_add(1);
        while let Some(next) = clusters.get(end) {
            if next.simple_bmp
                && next.family == start.family
                && next.size == start.size
                && next.y == start.y
            {
                end = end.saturating_add(1);
            } else {
                break;
            }
        }
        let group = clusters.get(i..end).unwrap_or_default();
        let xs: Vec<String> = group.iter().map(|c| decimal(c.x)).collect();
        let text: String = group.iter().map(|c| c.text.as_str()).collect();
        out.push_str(&format!("<tspan x=\"{}\"", xs.join(" ")));
        if start.y != prev_y {
            out.push_str(&format!(" y=\"{}\"", decimal(start.y)));
            prev_y = start.y;
        }
        if !same_family {
            out.push_str(&format!(" font-family=\"{}\"", start.family));
        }
        if !same_size {
            out.push_str(&format!(" font-size=\"{}\"", decimal(start.size)));
        }
        out.push_str(&format!(">{}</tspan>", escape(&text)));
        i = end;
    }

    out.push_str("</text>\n");
    out
}

fn round_div_i64(num: i64, den: i64) -> i64 {
    let den = den.max(1);
    let half = den.checked_div(2).unwrap_or(0);
    if num >= 0 {
        num.saturating_add(half).checked_div(den).unwrap_or(0)
    } else {
        num.saturating_sub(half).checked_div(den).unwrap_or(0)
    }
}

fn glyph_subunits(base: i32, delta_fu: i32, size: i32, upem: u16, flip_y: bool) -> i32 {
    let rounded = round_div_i64(
        i64::from(delta_fu).saturating_mul(i64::from(size)),
        i64::from(upem.max(1)),
    );
    let rounded = i32::try_from(rounded).unwrap_or(0);
    if flip_y {
        base.saturating_sub(rounded)
    } else {
        base.saturating_add(rounded)
    }
}

fn run_line_metrics(run: &Run, upem: u16) -> (i16, i16) {
    let size = i64::from(run.size.max(1));
    let upem_i64 = i64::from(upem);
    let default_asc = upem_i64.saturating_mul(4).checked_div(5).unwrap_or(800);
    let default_desc = upem_i64.checked_div(5).unwrap_or(200);
    let asc = if run.ascent > 0 {
        round_div_i64(i64::from(run.ascent).saturating_mul(upem_i64), size)
    } else {
        default_asc
    };
    let desc = if run.descent > 0 {
        round_div_i64(i64::from(run.descent).saturating_mul(upem_i64), size)
    } else {
        default_desc
    };
    let asc_i16 = i16::try_from(asc.clamp(1, i64::from(i16::MAX))).unwrap_or(800);
    let desc_i16 =
        i16::try_from(desc.saturating_neg().clamp(i64::from(i16::MIN), 0)).unwrap_or(-200);
    (asc_i16, desc_i16)
}

/// Converts a pixel-fitted outline's vertical coordinates back into font units at `run.size`.
fn fit_outline(outline: &Outline, glyph: &Glyph, on: &fit::Fit, upem: u16, size: i32) -> Outline {
    let size = i64::from(size.max(1));
    let upem = i64::from(upem.max(1));
    let map_point = |p: Point| {
        let fitted_sub = fit(glyph.y.saturating_add(p.y), on, glyph.takes);
        let y_fu = round_div_i64(i64::from(fitted_sub).saturating_mul(upem), size);
        Point {
            x: p.x,
            y: i32::try_from(y_fu).unwrap_or(p.y),
        }
    };
    let commands = outline
        .commands
        .iter()
        .map(|cmd| match *cmd {
            PathCommand::MoveTo(p) => PathCommand::MoveTo(map_point(p)),
            PathCommand::LineTo(p) => PathCommand::LineTo(map_point(p)),
            PathCommand::QuadTo(c, p) => PathCommand::QuadTo(map_point(c), map_point(p)),
            PathCommand::CubicTo(a, b, p) => {
                PathCommand::CubicTo(map_point(a), map_point(b), map_point(p))
            }
            PathCommand::Close => PathCommand::Close,
        })
        .collect();
    Outline { commands }
}
