//! The files a kit names, and their digests.

use super::faults::{Faults, join};
use super::node::Node;
use crate::sha256::{Sha256, hex_digest};
use crate::{KitFiles, known_good};
use std::collections::BTreeMap;
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::kit::{FontData, FontId};

/// A relative path that stays inside the kit.
pub(super) fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

pub(super) fn add_file(hash: &mut Sha256, path: &str, bytes: &[u8]) {
    hash.update(path.as_bytes());
    hash.update(&[0]);
    hash.update(&u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_be_bytes());
    hash.update(bytes);
}

/// A font the file names, loaded and checked.
pub(super) struct Fonts {
    pub(super) ids: BTreeMap<String, FontId>,
    pub(super) data: Vec<FontData>,
}

pub(super) fn fonts(
    faults: &mut Faults,
    root: Node<'_>,
    files: &dyn KitFiles,
    hash: &mut Sha256,
) -> Fonts {
    let mut out = Fonts {
        ids: BTreeMap::new(),
        data: Vec::new(),
    };
    for (name, table) in root.children(faults, "font") {
        let path = join("font", name);
        let node = Node { table, path: &path };
        node.only(faults, &["file", "sha256"]);
        if Name::new(name).is_none() {
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
        }
        let file = node.text(faults, "file");
        // A font is never read without its digest; one whose file is there is told it.
        if let Some(file) = file
            && !table.contains_key("sha256")
            && inside(file)
            && let Some(bytes) = files.read(file)
        {
            let found = hex_digest(&bytes);
            faults.add(
                Code::K005,
                &node.path_of("sha256"),
                format!(
                    "`sha256` is missing: `{file}` has SHA-256 {found}; add `sha256 = \"{found}\"`."
                ),
            );
            continue;
        }
        let digest = node.text(faults, "sha256");
        let (Some(file), Some(digest)) = (file, digest) else {
            continue;
        };
        let bytes = if inside(file) { files.read(file) } else { None };
        let Some(bytes) = bytes else {
            faults.add(
                Code::K001,
                &node.path_of("file"),
                format!("the kit has no file `{file}`"),
            );
            continue;
        };
        if !known_good(file, &bytes, digest)
            && let found = hex_digest(&bytes)
            && !found.eq_ignore_ascii_case(digest)
        {
            faults.add(
                Code::K002,
                &node.path_of("sha256"),
                format!("`{file}` has SHA-256 {found}, the kit says {digest}; write `{found}`."),
            );
            continue;
        }
        add_file(hash, file, &bytes);
        let id = FontId(out.data.len());
        out.ids.insert(name.to_owned(), id);
        out.data.push(FontData { id, bytes });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn a_path_stays_inside_the_kit() {
        assert!(inside("fonts/DMSans-Variable.ttf"));
        assert!(inside("kit.toml"));
        for bad in [
            "",
            "/etc/hosts",
            "../kit.toml",
            "fonts/../../x",
            "fonts//x",
            "./x",
            "a\\b",
        ] {
            assert!(!inside(bad), "{bad:?}");
        }
    }
}
