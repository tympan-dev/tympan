//! Kits: fonts, colour roles, box and edge styles, and themes, resolved into the model's
//! [`Kit`] ([source and kit RFC, "A kit"]).
//!
//! A kit is a directory with a `kit.toml` and the files it names. [`resolve`] reads one through
//! a [`KitFiles`], which the edge implements over a directory; [`builtin`] reads the kit
//! `tympan` that is compiled into the binary. Nothing here touches the file system.
//!
//! # The format, version 1
//!
//! Lengths are scene units with at most three decimal places and must be a whole number of
//! sub-units (1/1024 of a unit), so they are stored exactly. Unknown keys are faults.
//!
//! ```toml
//! kit = 1                    # the format version, always first
//! name = "mine"
//! extends = "tympan"         # optional: start from the built-in kit and override parts of it
//!
//! [font.sans]                # a font, named for the text roles
//! file = "fonts/DMSans-Variable.ttf"
//! sha256 = "8cd0..."         # of the file; a mismatch is K002
//!
//! [text.box]                 # a text role; `title`, `box`, `note`, `group`, `edge` are required
//! font = "sans"
//! size = 17
//! weight = 600               # the variable font's weight, 1 to 1000
//! optical_size = 14          # optional; absent, it follows `size`
//! tracking = 0.125           # optional; added after every glyph, may be negative
//! line_height = 22
//! uppercase = false          # optional
//! features = ["kern", "liga", "tnum=0"]   # optional OpenType features
//!
//! [box.plain]                # a box style; `plain` and `container` are required
//! radius = 8
//! stroke = 1                 # the border, drawn inside the box; 0 for none
//! padding = [12, 20]         # one, two or four lengths, in the order of CSS
//! color = "panel"            # optional: the colour role of a box that names none
//! heading_gap = 12           # optional: between a container's heading and its grid
//!
//! [edge.default]             # an edge style; `default` is required
//! stroke = 2
//! corner = 8                 # the radius of a bend
//! head = "arrow"             # or "none"
//! head_length = 6            # optional, in strokes: the head grows with the stroke
//! head_width = 5             # optional, in strokes
//! label_gap = 6              # between a label and its line
//! label_margin = 12          # optional: kept free at each end of the leg under a label
//! dash = [6, 4]              # optional: a dash and a gap; absent, the line is solid
//!
//! [spacing]
//! column_gap = 48
//! row_gap = 36
//! clearance = 12             # the least distance between unrelated boxes
//! lane_pitch = 16            # between two routes in one channel
//! margin = 28                # like `padding`
//! title_gap = 24
//!
//! [theme.light]              # a theme: every colour of the kit, once
//! paper = "#FFFFFF"          # a colour is #RRGGBB or oklch(L C H)
//! ink = "oklch(0.24 0.045 270)"
//! muted = "oklch(50% 0.035 265)"
//! neutral = "slate"          # the colour role of a thing that names none
//!
//! [theme.light.derive]       # optional: how a role's tints are made from its base
//! fill = { lightness = 0.96, chroma = 0.2 }   # an OKLCH lightness; a multiple of the base's chroma
//! text = { lightness = 0.38, chroma = 0.62 }  # `line` has no rule here, so it is the base
//!
//! [theme.light.color.jade]   # a colour role: a base, or the three tints, or some of each
//! base = "#00A887"
//! line = "#009070"           # a tint that is given is used as written
//! ```
//!
//! A second theme is another `[theme.<name>]` table with its own colours and `derive` rules;
//! styles and text roles are shared. Every theme is checked whichever one is asked for.
//!
//! # Symbols
//!
//! ```toml
//! [symbol.store]             # a box says `symbol = "store"`
//! file = "symbols/store.svg"
//! bounds = [-11, -11, 22, 22]   # x, y, width, height around the symbol's origin
//! ports = { n = [0, -11], e = [10, 0], s = [0, 11], w = [-10, 0] }   # inside the bounds
//! ```
//!
//! A symbol file is a subset of SVG in scene units. Anything outside it is refused (K007,
//! naming the element): nothing is skipped or approximated.
//!
//! | Part | What is read |
//! |---|---|
//! | Elements | `svg` (the root, with the SVG `xmlns`), `g`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `defs` holding `linearGradient` and `stop` |
//! | Painting | `fill`, `stroke`, `stroke-width`, `transform`, `id`; inherited through `g` |
//! | Colours | `var(--fill)`, `var(--line)`, `var(--text)` (the tints of the box's colour role), `var(--paper)`, `var(--ink)` (the theme's), each with an optional `#RRGGBB` fallback for viewers of the file; `#RRGGBB` (the same in every theme); `none` |
//! | Gradients | `x1`, `y1`, `x2`, `y2`, `gradientUnits="userSpaceOnUse"`, 2 to 16 stops with `offset` and `stop-color`; as a `fill` only |
//! | Geometry | all path commands; `rx`, `ry`; every transform function; `viewBox` on the root only as the declared bounds |
//! | XML | the XML declaration and comments |
//!
//! Strokes have butt caps and miter joins (limit 4) and fills the nonzero rule, SVG's
//! defaults; those attributes cannot be written. Every shape but `line` states its `fill`,
//! here or on a group, because SVG's default of black means nothing in a dark theme. A stroked
//! shape may be moved, turned, mirrored and scaled alike in both directions, not stretched.
//! What a shape paints, stroke and miters included, lies within the declared bounds: the
//! checker knows a symbol by its bounds alone. A file is at most 64 KiB, 512 elements, 32
//! deep and 4096 path steps; entities, document types and text are refused.
//!
//! Colours are compiled to sRGB here, in floating point (Ottosson's OKLab). An OKLCH colour
//! that sRGB cannot show keeps its lightness and hue and loses chroma until it fits.
//!
//! # Faults
//!
//! | Code | Raised when |
//! |---|---|
//! | K001 | `kit.toml`, a font file, a symbol file or the kit named by `extends` is missing, or a path leaves the kit |
//! | K002 | a font file's SHA-256 is not the one stated |
//! | K003 | a text role names a font, or a style or theme a colour role, that is not there; or a required role is absent |
//! | K004 | a colour is not `#RRGGBB` or `oklch(L C H)`, or a role has no way to get one of its tints |
//! | K005 | `kit` is not 1, or the file is not a version 1 kit: TOML syntax, an unknown key, a wrong type, a missing key, a length that is not exact |
//! | K006 | the kit has no theme of the name asked for |
//! | K007 | a symbol file uses something outside the subset above, or paints outside its bounds |
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

mod color;
mod read;
mod sha256;
mod symbol;

use tympan_model::diag::Diagnostic;
use tympan_model::kit::Kit;

/// The file every kit has ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
pub const KIT_FILE: &str = "kit.toml";

/// The kit format this crate reads ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
pub const KIT_VERSION: i64 = 1;

/// The name of the kit inside the binary ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
pub const BUILTIN_NAME: &str = "tympan";

/// The files of a kit, by path relative to the kit's directory, with `/` between parts
/// ([source and kit RFC, "A kit"]). The edge implements it over a directory; [`Builtin`] is the
/// kit inside the binary.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
pub trait KitFiles {
    /// The bytes of the file at `path`, or `None` when the kit has no such file. [`resolve`]
    /// only asks for paths without `..`, empty parts or backslashes.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

/// The files of the built-in kit `tympan` ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, Debug, Default)]
pub struct Builtin;

const BUILTIN_FILES: &[(&str, &[u8])] = &[
    (KIT_FILE, include_bytes!("../../../kits/tympan/kit.toml")),
    (
        "symbols/document.svg",
        include_bytes!("../../../kits/tympan/symbols/document.svg"),
    ),
    (
        "symbols/queue.svg",
        include_bytes!("../../../kits/tympan/symbols/queue.svg"),
    ),
    (
        "symbols/screen.svg",
        include_bytes!("../../../kits/tympan/symbols/screen.svg"),
    ),
    (
        "symbols/service.svg",
        include_bytes!("../../../kits/tympan/symbols/service.svg"),
    ),
    (
        "symbols/store.svg",
        include_bytes!("../../../kits/tympan/symbols/store.svg"),
    ),
    (
        "fonts/DMSans-Variable.ttf",
        include_bytes!("../../../kits/tympan/fonts/DMSans-Variable.ttf"),
    ),
    (
        "fonts/SpaceGrotesk-Variable.ttf",
        include_bytes!("../../../kits/tympan/fonts/SpaceGrotesk-Variable.ttf"),
    ),
    (
        "fonts/NotoSansMath-subset.ttf",
        include_bytes!("../../../kits/tympan/fonts/NotoSansMath-subset.ttf"),
    ),
];

impl KitFiles for Builtin {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        BUILTIN_FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| bytes.to_vec())
    }
}

/// One theme of the built-in kit ([source and kit RFC, "A kit"]).
///
/// # Errors
///
/// K006 when the kit has no such theme.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
pub fn builtin(theme: &str) -> Result<Kit, Vec<Diagnostic>> {
    resolve(&Builtin, theme)
}

/// One theme of the kit whose files are `files`: fonts loaded and verified, colours compiled
/// to sRGB, every role a style names found ([source and kit RFC, "A kit"]).
///
/// # Errors
///
/// Every fault of the kit, as `K` diagnostics on `kit.toml`; see the crate documentation.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
pub fn resolve(files: &dyn KitFiles, theme: &str) -> Result<Kit, Vec<Diagnostic>> {
    read::resolve(files, theme)
}

#[cfg(test)]
mod tests {
    use super::{BUILTIN_FILES, Builtin, KIT_FILE, KitFiles};
    use crate::sha256::hex_digest;

    /// The files as fetched from google/fonts at ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9.
    const UPSTREAM: &[(&str, &str)] = &[
        (
            "fonts/DMSans-Variable.ttf",
            "8cd08d97e89c24d0aa92edd2f0f4c8ee6195eee9b7c9f154865a58b02f0c1c0d",
        ),
        (
            "fonts/SpaceGrotesk-Variable.ttf",
            "acad6de1fc93436f5c0f1f4137751ef04f1aea3063e7036535970ffcfbd79f72",
        ),
    ];

    #[test]
    fn the_digests_in_kit_toml_are_those_of_the_committed_fonts() {
        let text = String::from_utf8(Builtin.read(KIT_FILE).expect("kit.toml")).expect("UTF-8");
        let kit: toml::Table = text.parse().expect("TOML");
        let fonts = kit["font"].as_table().expect("fonts");
        assert_eq!(fonts.len(), UPSTREAM.len());
        for font in fonts.values() {
            let file = font["file"].as_str().expect("file");
            let stated = font["sha256"].as_str().expect("sha256");
            let bytes = Builtin.read(file).expect("the font is embedded");
            assert_eq!(hex_digest(&bytes), stated, "{file}");
            assert!(
                UPSTREAM.contains(&(file, stated)),
                "{file} is the upstream file"
            );
        }
    }

    #[test]
    fn every_embedded_file_is_named_once_and_is_in_the_kit_directory() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/tympan");
        for (i, (name, bytes)) in BUILTIN_FILES.iter().enumerate() {
            assert!(
                BUILTIN_FILES
                    .iter()
                    .skip(i + 1)
                    .all(|(other, _)| other != name)
            );
            assert_eq!(std::fs::read(dir.join(name)).expect(name), *bytes, "{name}");
        }
        for licence in ["fonts/DMSans-OFL.txt", "fonts/SpaceGrotesk-OFL.txt"] {
            let text = std::fs::read_to_string(dir.join(licence)).expect(licence);
            assert!(
                text.contains("SIL Open Font License, Version 1.1"),
                "{licence}"
            );
        }
    }
}
