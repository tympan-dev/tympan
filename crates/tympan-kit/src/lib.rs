//! Kits: fonts, colour roles, box and edge styles, and themes, resolved into the model's
//! [`Kit`] ([source and kit RFC, "A kit"]).
//!
//! A kit is a directory with a `kit.toml` and the files it names. [`resolve`] reads one through
//! a [`KitFiles`], which the edge implements over a directory; [`builtin`] reads the kit
//! `tympan` that is compiled into the binary. Nothing here touches the file system.
//!
//! # The format
//!
//! The format, version 1, is defined in [`docs/spec/kit.md`]: every table and key, the colour
//! and symbol syntax, `[colors]` and the fault codes.
//!
//! [`docs/spec/kit.md`]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

mod color;
mod read;
mod sha256;
mod symbol;

use tympan_model::diag::Diagnostic;
use tympan_model::id::Name;
use tympan_model::kit::Kit;

pub use crate::color::{
    Oklch, from_rgb as rgb_to_oklch, hue_shifted, mix_oklab, solid_apca, to_rgb as oklch_to_rgb,
};
pub use crate::read::Refused;

/// The SHA-256 of a font file, as a kit states it.
#[must_use]
pub fn font_digest(bytes: &[u8]) -> String {
    sha256::hex_digest(bytes)
}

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

    /// How a report names the file at `path`.
    fn name_of(&self, path: &str) -> String {
        path.to_owned()
    }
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
        "fonts/Inter-Variable.ttf",
        include_bytes!("../../../kits/tympan/fonts/Inter-Variable.ttf"),
    ),
    (
        "fonts/Inter-Italic-Variable.ttf",
        include_bytes!("../../../kits/tympan/fonts/Inter-Italic-Variable.ttf"),
    ),
    (
        "fonts/JetBrainsMono-Variable.ttf",
        include_bytes!("../../../kits/tympan/fonts/JetBrainsMono-Variable.ttf"),
    ),
    (
        "fonts/NotoSansMath-subset.ttf",
        include_bytes!("../../../kits/tympan/fonts/NotoSansMath-subset.ttf"),
    ),
];

/// The digest of each embedded font, which a test holds true.
const BUILTIN_DIGESTS: &[(&str, &str)] = &[
    (
        "fonts/Inter-Variable.ttf",
        "29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031",
    ),
    (
        "fonts/Inter-Italic-Variable.ttf",
        "acd98e64795781b2058f07b18475e0ecee2a0fe2b42a49e2f9e37d0d6bf66ce6",
    ),
    (
        "fonts/JetBrainsMono-Variable.ttf",
        "48715a42ec242c21e9f02692891e147d022299a52e48d5e413e1a942193ffeda",
    ),
    (
        "fonts/NotoSansMath-subset.ttf",
        "7026fb4a7b277bb1694b151ffec3c3c574c03ce88b628d7ece78d6ff7809c3e6",
    ),
];

/// Whether `bytes` are the embedded file at `path` and `digest` is its SHA-256, so that there
/// is nothing left to find by hashing them: both are fixed when tympan is built. Any other
/// bytes or digest, from a kit on disk too, are hashed ([#211]).
///
/// [#211]: https://github.com/tympan-dev/tympan/issues/211
fn known_good(path: &str, bytes: &[u8], digest: &str) -> bool {
    BUILTIN_DIGESTS
        .iter()
        .any(|(name, known)| *name == path && known.eq_ignore_ascii_case(digest))
        && BUILTIN_FILES
            .iter()
            .any(|(name, embedded)| *name == path && *embedded == bytes)
}

/// Static bytes of a file embedded in the built-in `tympan` kit (fonts, symbols, `kit.toml`),
/// or `None` when no built-in file lives at `path`.
#[must_use]
pub fn builtin_file(path: &str) -> Option<&'static [u8]> {
    BUILTIN_FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

impl KitFiles for Builtin {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        builtin_file(path).map(<[u8]>::to_vec)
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
    read::resolve(files, theme, &[], &mut Vec::new())
}

/// The names of the themes of the kit whose files are `files`, in the order a kit gives them; none
/// where `kit.toml` cannot be read, which [`resolve`] reports.
#[must_use]
pub fn themes(files: &dyn KitFiles) -> Vec<String> {
    read::themes(files)
}

/// A kit, and which of the stated colours it refused, by their place in the list.
pub type Resolved = (Kit, Vec<(usize, Refused)>);

/// [`resolve`] with a figure's `[colors]`, each a name and a value, added to every theme. The
/// entries that are not used are given back by their place in `stated`, in order.
///
/// # Errors
///
/// As [`resolve`].
pub fn resolve_with(
    files: &dyn KitFiles,
    theme: &str,
    stated: &[(&Name, &str)],
) -> Result<Resolved, Vec<Diagnostic>> {
    let mut refused = Vec::new();
    let kit = read::resolve(files, theme, stated, &mut refused)?;
    Ok((kit, refused))
}

#[cfg(test)]
mod tests {
    use super::{BUILTIN_DIGESTS, BUILTIN_FILES, Builtin, KIT_FILE, KitFiles, known_good};
    use crate::sha256::hex_digest;

    // `BUILTIN_DIGESTS` are those of the files as fetched from google/fonts at
    // d50d12f162efc7bde4ce60f64b03949c56c9f317 (Inter, Inter Italic, JetBrains Mono), and last
    // of the math font, which is a cut of upstream's made as `NOTICE.md` says.

    #[test]
    fn the_digests_in_kit_toml_are_those_of_the_committed_fonts() {
        let text = String::from_utf8(Builtin.read(KIT_FILE).expect("kit.toml")).expect("UTF-8");
        let kit: toml::Table = text.parse().expect("TOML");
        let fonts = kit["font"].as_table().expect("fonts");
        let unique: std::collections::BTreeSet<&str> = fonts
            .values()
            .map(|font| font["file"].as_str().expect("file"))
            .collect();
        assert_eq!(unique.len(), BUILTIN_DIGESTS.len());
        for font in fonts.values() {
            let file = font["file"].as_str().expect("file");
            let stated = font["sha256"].as_str().expect("sha256");
            let bytes = Builtin.read(file).expect("the font is embedded");
            assert_eq!(hex_digest(&bytes), stated, "{file}");
            // What `known_good` takes for granted.
            assert!(
                BUILTIN_DIGESTS.contains(&(file, stated)),
                "{file} is the upstream file"
            );
            assert!(known_good(file, &bytes, stated), "{file}");
        }
    }

    #[test]
    fn builtin_file_and_oklch_roundtrip_work() {
        let inter = super::builtin_file("fonts/Inter-Variable.ttf").expect("Inter embedded");
        assert!(inter.len() > 10_000);
        assert!(super::builtin_file("fonts/does-not-exist.ttf").is_none());
        let cobalt = tympan_model::kit::Rgb8 {
            r: 0x3b,
            g: 0x6f,
            b: 0xb6,
        };
        let lch = super::rgb_to_oklch(cobalt);
        let back = super::oklch_to_rgb(lch);
        assert_eq!(back, cobalt);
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
        for licence in [
            "fonts/Inter-OFL.txt",
            "fonts/JetBrainsMono-OFL.txt",
            "fonts/NotoSansMath-OFL.txt",
        ] {
            let text = std::fs::read_to_string(dir.join(licence)).expect(licence);
            assert!(
                text.contains("SIL Open Font License, Version 1.1"),
                "{licence}"
            );
        }
    }
}
