//! The `[shape.*]`, `[preset.*]` and `[component.*]` tables of a pack or of a figure.

use std::collections::BTreeMap;

use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::pack::{ComponentDecl, Pack, PresetDecl, PresetValue};

use super::shapes::parse_shape_template;
use crate::read::{Node, entries};
use crate::sink::{Sink, quote};

/// Parses `[shape.*]`, `[preset.*]`, and `[component.*]` tables from a pack or root figure table.
pub(crate) fn parse_pack_table(sink: &mut Sink, root: &DeTable<'_>, origin_path: &str) -> Pack {
    let mut pack = Pack::default();
    for (key, _, node) in entries(root) {
        match key {
            "shape" => each(
                sink,
                "shape",
                node,
                origin_path,
                |sink, name, shape_node| {
                    if let Some(stbl) = shape_node.value.as_table()
                        && let Some(tpl) = parse_shape_template(
                            sink,
                            name.clone(),
                            stbl,
                            origin_path,
                            shape_node.span,
                        )
                    {
                        pack.shapes.insert(name, tpl);
                    }
                },
            ),
            "preset" => each(sink, "preset", node, origin_path, |_, name, preset_node| {
                if let Some(ptbl) = preset_node.value.as_table() {
                    pack.presets.insert(name, parse_preset(ptbl));
                }
            }),
            "component" => each(
                sink,
                "component",
                node,
                origin_path,
                |_, name, comp_node| {
                    if let Some(ctbl) = comp_node.value.as_table()
                        && let Some(comp) = parse_component(ctbl)
                    {
                        pack.components.insert(name, comp);
                    }
                },
            ),
            _ => {}
        }
    }
    pack
}

/// Each `[<of>.<name>]` with a usable name, after reporting the others.
fn each<'a, 'i>(
    sink: &mut Sink,
    of: &str,
    node: Node<'a, 'i>,
    origin_path: &str,
    mut read: impl FnMut(&mut Sink, Name, Node<'a, 'i>),
) {
    let Some(tbl) = node.value.as_table() else {
        return;
    };
    for (name_str, name_span, named) in entries(tbl) {
        let Some(name) = Name::new(name_str) else {
            sink.error(
                Code::S005,
                Some(name_str),
                Some(origin_path),
                name_span,
                || format!("Invalid {of} name {}.", quote(name_str)),
            );
            continue;
        };
        read(sink, name, named);
    }
}

fn parse_preset(tbl: &DeTable<'_>) -> PresetDecl {
    let mut out = PresetDecl::default();
    for (k, _, v) in entries(tbl) {
        match v.value {
            DeValue::String(s) => {
                out.entries
                    .insert(k.to_owned(), PresetValue::String(s.to_string()));
            }
            DeValue::Integer(n) => {
                if let Ok(i) = n.as_str().parse::<i64>() {
                    out.entries.insert(k.to_owned(), PresetValue::Int(i));
                }
            }
            DeValue::Boolean(b) => {
                out.entries.insert(k.to_owned(), PresetValue::Bool(*b));
            }
            _ => {}
        }
    }
    out
}

fn parse_component(tbl: &DeTable<'_>) -> Option<ComponentDecl> {
    let mut params = Vec::new();
    let mut areas = None;
    let mut boxes = BTreeMap::new();
    let mut edges = None;
    for (k, _, v) in entries(tbl) {
        match k {
            "params" => params.extend(strings(v.value)),
            "areas" => areas = v.value.as_str().map(str::to_owned).or(areas),
            "edges" => edges = v.value.as_str().map(str::to_owned).or(edges),
            "box" => component_boxes(v.value, &mut boxes),
            _ => {}
        }
    }
    Some(ComponentDecl {
        params,
        areas: areas?,
        boxes,
        edges,
    })
}

/// The strings of an array; anything else holds none.
fn strings(value: &DeValue<'_>) -> Vec<String> {
    let Some(arr) = value.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|el| el.get_ref().as_str().map(str::to_owned))
        .collect()
}

fn component_boxes(value: &DeValue<'_>, boxes: &mut BTreeMap<String, PresetDecl>) {
    let Some(btbl) = value.as_table() else {
        return;
    };
    for (bid, _, bval) in entries(btbl) {
        if let Some(inner) = bval.value.as_table() {
            boxes.insert(bid.to_owned(), parse_preset(inner));
        }
    }
}
