//! The `[shape.*]` and `[preset.*]` tables of a pack or of a figure.

use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::pack::{Pack, PresetDecl, PresetValue};

use super::shapes::parse_shape_template;
use crate::read::{Field, Node, Table, bad_name, entries, kind};
use crate::sink::Sink;

/// The keys of a `[preset.<id>]`: what `use` gives a box or a zone that does not say it itself.
const PRESET_KEYS: [&str; 6] = ["color", "surface", "accent", "border", "role", "shape"];

/// Why `component` and `params` are refused.
pub(crate) const NO_COMPONENTS: &str =
    ": components are not built; write the boxes out, each in its [box.<id>].";

/// Parses `[shape.*]` and `[preset.*]` tables from a pack or root figure table.
pub(crate) fn parse_pack_table(sink: &mut Sink, root: &DeTable<'_>, origin_path: &str) -> Pack {
    let mut pack = Pack::default();
    for (key, _, node) in entries(root) {
        match key {
            "shape" => each(sink, "shape", node, |sink, name, table| {
                if let Some(shape) = parse_shape_template(sink, name.clone(), &table, origin_path) {
                    pack.shapes.insert(name, shape);
                }
            }),
            "preset" => each(sink, "preset", node, |sink, name, table| {
                pack.presets.insert(name, parse_preset(sink, &table));
            }),
            _ => {}
        }
    }
    pack
}

/// Each `[<of>.<name>]` with a usable name and a table, after reporting the others.
fn each<'a, 'i>(
    sink: &mut Sink,
    of: &str,
    node: Node<'a, 'i>,
    mut read: impl FnMut(&mut Sink, Name, Table<'a, 'i>),
) {
    let Some(tbl) = node.value.as_table() else {
        sink.error(Code::S004, None, Some(of), node.span, || {
            format!(
                "{of} must be a table of [{of}.<id>] tables, not {}.",
                kind(node.value)
            )
        });
        return;
    };
    for (id, span, node) in entries(tbl) {
        let path = format!("{of}.{id}");
        let Some(name) = Name::new(id) else {
            sink.error(Code::S005, Some(id), Some(&path), span, || {
                bad_name(&path, id)
            });
            continue;
        };
        let Some(inner) = node.value.as_table() else {
            sink.error(Code::S004, Some(id), Some(&path), node.span, || {
                format!("{path} must be a table, not {}.", kind(node.value))
            });
            continue;
        };
        read(
            sink,
            name,
            Table::new(inner, path, Some(id.to_owned()), node.span),
        );
    }
}

fn parse_preset(sink: &mut Sink, table: &Table<'_, '_>) -> PresetDecl {
    table.known_keys(sink, &PRESET_KEYS, |_, _| None);
    let mut out = PresetDecl::default();
    for (key, field) in table.fields() {
        if PRESET_KEYS.contains(&key)
            && let Some(value) = preset_value(sink, key, &field)
        {
            out.entries
                .insert(key.to_owned(), PresetValue::String(value));
        }
    }
    out
}

/// The word a preset writes under `key`, held to what a box would take there.
fn preset_value(sink: &mut Sink, key: &str, field: &Field<'_, '_>) -> Option<String> {
    let words: &[&str] = match key {
        "surface" => &["card", "tint", "solid", "wash", "none"],
        "accent" => &["n", "e", "s", "w"],
        "role" => &["primary", "quiet"],
        _ => &[],
    };
    if words.is_empty() {
        let name = field.name(sink)?;
        return Some(name.value.as_str().to_owned());
    }
    let all: Vec<(&str, &str)> = words.iter().map(|w| (*w, *w)).collect();
    field.word(sink, &all).map(str::to_owned)
}

/// A string under `key` of a shape's table.
pub(super) fn text_of(sink: &mut Sink, table: &Table<'_, '_>, key: &str) -> Option<String> {
    let field = table.get(key)?;
    field.text(sink).map(str::to_owned)
}

/// The table under `key`.
pub(super) fn inner<'a, 'i>(
    sink: &mut Sink,
    table: &Table<'a, 'i>,
    key: &str,
) -> Option<Table<'a, 'i>> {
    let field = table.get(key)?;
    let DeValue::Table(value) = field.node.value else {
        field.wrong_type(sink, "a table");
        return None;
    };
    Some(Table::new(
        value,
        field.path,
        table.id.clone(),
        field.node.span,
    ))
}
