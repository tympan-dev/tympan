//! `[zone.<id>]` backdrops and `[callout.<id>]` captions.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::figure::{CalloutDecl, Side, ZoneDecl};
use tympan_model::id::Name;
use tympan_model::pack::{PresetDecl, PresetValue};
use tympan_model::span::Located;

use super::declared::{parse_surface_str, read_use_presets};
use super::words::{heading_spec, side_word, surface_word};
use crate::read::{Least, Table};
use crate::sink::{Sink, quote};

/// Parses `[zone.<id>]` non-hierarchical backdrop region.
pub(crate) fn zone_decl(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    name: Name,
    presets: &BTreeMap<Name, PresetDecl>,
) -> Option<ZoneDecl> {
    table.known_keys(
        sink,
        &[
            "over",
            "shape",
            "surface",
            "color",
            "border",
            "label",
            "note",
            "heading",
            "heading_mode",
            "footer",
            "reveal",
            "use",
        ],
        |_, _| None,
    );
    let over_field = table.require(sink, "over", "an array of box ids enclosed by the zone")?;
    let elements = over_field.array(sink, "an array of box ids")?;
    let mut over = Vec::new();
    for el in elements {
        if let Some(s) = el.text(sink) {
            if let Some(id) = Name::new(s) {
                over.push(Located::new(id, el.node.span, el.path.clone()));
            } else {
                el.error(sink, Code::S005, || {
                    format!("{} is not a valid box id.", quote(s))
                });
            }
        }
    }
    let (heading, heading_mode) = heading_spec(sink, table);
    let mut decl = ZoneDecl {
        name: Located::new(name, table.span, table.path.clone()),
        over,
        shape: table.optional_name(sink, "shape"),
        surface: surface_word(sink, table, "surface"),
        color: table.color_key(sink, "color"),
        border: table.optional_name(sink, "border"),
        label: table.string(sink, "label"),
        note: table.string(sink, "note"),
        heading,
        heading_mode,
        footer: table.string(sink, "footer"),
        reveal: no_reveal(sink, table),
    };
    // Apply optional `use = "preset"` defaults without overriding explicit zone keys.
    if let Some(use_names) = read_use_presets(sink, table) {
        for pname in use_names {
            if let Some(preset) = presets.get(&pname.value) {
                for key in ["accent", "role"] {
                    if preset.entries.contains_key(key) {
                        let path = format!("preset.{}.{key}", pname.value);
                        sink.error(
                            Code::S003,
                            Some(decl.name.value.as_str()),
                            Some(&path),
                            pname.span,
                            || {
                                format!(
                                    "{path} is of a box: {} takes no `{key}`; use a preset \
                                     without it.",
                                    table.path
                                )
                            },
                        );
                    }
                }
                if decl.surface.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("surface")
                {
                    decl.surface = parse_surface_str(s)
                        .map(|v| Located::new(v, pname.span, pname.path.clone()));
                }
                if decl.border.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("border")
                    && let Some(b) = Name::new(s)
                {
                    decl.border = Some(Located::new(b, pname.span, pname.path.clone()));
                }
                if decl.color.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("color")
                    && let Some(c) = Name::new(s)
                {
                    decl.color = Some(Located::new(c, pname.span, pname.path.clone()));
                }
                if decl.shape.is_none()
                    && let Some(PresetValue::String(s)) = preset.entries.get("shape")
                    && let Some(sh) = Name::new(s)
                {
                    decl.shape = Some(Located::new(sh, pname.span, pname.path.clone()));
                }
            } else {
                sink.error(
                    Code::S012,
                    Some(decl.name.value.as_str()),
                    Some(&pname.path),
                    pname.span,
                    || format!("Unknown preset {}.", quote(pname.value.as_str())),
                );
            }
        }
    }
    Some(decl)
}

/// Parses `[callout.<id>]` box-anchored exterior caption.
pub(crate) fn callout_decl(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    name: Name,
) -> Option<CalloutDecl> {
    table.known_keys(
        sink,
        &[
            "to", "side", "label", "note", "color", "gap", "leader", "reveal",
        ],
        |_, _| None,
    );
    let to_field = table.require(sink, "to", "the box id this callout anchors to")?;
    let to_str = to_field.text(sink)?;
    let to_name = match Name::new(to_str) {
        Some(n) => Located::new(n, to_field.node.span, to_field.path),
        None => {
            to_field.error(sink, Code::S005, || {
                format!("{} is not a valid box id.", quote(to_str))
            });
            return None;
        }
    };
    let side = side_word(sink, table, "side")
        .unwrap_or_else(|| Located::new(Side::S, table.span, table.path_of("side")));
    let label_field = table.require(sink, "label", "the caption text of the callout")?;
    let label_str = label_field.text(sink)?;
    let label = Located::new(
        label_str.to_owned(),
        label_field.node.span,
        label_field.path,
    );
    let leader = table.boolean(sink, "leader").is_some_and(|b| b.value);
    Some(CalloutDecl {
        name: Located::new(name, table.span, table.path.clone()),
        to: to_name,
        side,
        label,
        note: table.string(sink, "note"),
        color: table.color_key(sink, "color"),
        gap: table.optional_length(sink, "gap", Least::Zero),
        leader,
        reveal: no_reveal(sink, table),
    })
}

/// A zone and a callout are in every frame: only a box or an edge says when it appears.
fn no_reveal(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<u8>> {
    if let Some(field) = table.get("reveal") {
        field.error(sink, Code::S003, || {
            format!(
                "{} is in every frame: `reveal` is for a box or an edge. Take the key out.",
                table.path
            )
        });
    }
    None
}
