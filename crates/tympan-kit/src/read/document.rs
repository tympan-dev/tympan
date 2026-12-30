//! The kit file itself, and the built-in one it extends.

use super::faults::Faults;
use super::files::add_file;
use crate::sha256::Sha256;
use crate::{Builtin, KIT_FILE, KIT_VERSION, KitFiles};
use toml::{Table, Value};
use tympan_model::diag::{Code, Location};
use tympan_model::outline::BoxShape;
use tympan_model::span::{LineIndex, Span};

/// `over` laid on `base`: tables merge key by key, anything else replaces.
pub(super) fn merge(mut base: Table, over: &Table) -> Table {
    for (key, value) in over {
        let merged = match (base.remove(key), value) {
            (Some(Value::Table(under)), Value::Table(upper)) => Value::Table(merge(under, upper)),
            _ => value.clone(),
        };
        base.insert(key.clone(), merged);
    }
    base
}

/// The kit's own files first, then those of the kit it extends.
pub(super) struct Extended<'a> {
    pub(super) own: &'a dyn KitFiles,
}

impl KitFiles for Extended<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.own.read(path).or_else(|| Builtin.read(path))
    }
}

pub(super) fn document(
    faults: &mut Faults,
    files: &dyn KitFiles,
    hash: &mut Sha256,
) -> Option<Table> {
    let Some(bytes) = files.read(KIT_FILE) else {
        faults.add(Code::K001, "", format!("the kit has no `{KIT_FILE}`"));
        return None;
    };
    add_file(hash, KIT_FILE, &bytes);
    let Ok(text) = std::str::from_utf8(&bytes) else {
        faults.shape("", format!("`{KIT_FILE}` is not UTF-8"));
        return None;
    };
    match text.parse::<Table>() {
        Ok(table) => Some(table),
        Err(error) => {
            let location = error.span().map(|range| {
                Location::new(&LineIndex::new(text), Span::new(range.start, range.end))
            });
            faults.at(
                Code::K005,
                "",
                location,
                format!("not a version {KIT_VERSION} kit: {}", error.message()),
            );
            None
        }
    }
}

/// The version, checked before anything else is read: a later format may mean anything.
pub(super) fn version(faults: &mut Faults, table: &Table) -> Option<()> {
    match table.get("kit") {
        Some(Value::Integer(KIT_VERSION)) => Some(()),
        Some(Value::Integer(other)) => {
            faults.add(
                Code::K005,
                "kit",
                format!(
                    "kit format {other} is not supported: this Tympan reads version {KIT_VERSION}"
                ),
            );
            None
        }
        _ => {
            faults.shape(
                "kit",
                format!("the file must start with `kit = {KIT_VERSION}`"),
            );
            None
        }
    }
}

/// K010 for a box style named `text` that a kit had before the built-in one did: laid over it,
/// its boxes would lose their outline.
pub(super) fn own_text_style(faults: &mut Faults, own: &mut Table) {
    let name = BoxShape::Text.name();
    let style = own.get_mut("box").and_then(|boxes| boxes.get_mut(name));
    let Some(Value::Table(style)) = style else {
        return;
    };
    if style.contains_key("shape") {
        return;
    }
    faults.add(
        Code::K010,
        &format!("box.{name}.shape"),
        format!(
            "`[box.{name}]` states no `shape`, and `{name}` is the built-in kit's style of words \
             without a box: add `shape = \"rectangle\"` to keep the boxes it drew, or \
             `shape = \"{name}\"` to change how such words are set."
        ),
    );
    // The rest is read as the box it was.
    let was = BoxShape::Rectangle.name().to_owned();
    style.insert("shape".to_owned(), Value::String(was));
}
