//! `use = "preset"`: the keys a preset gives a box that does not write them itself.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::figure::{BoxDecl, BoxRole, Side, Surface};
use tympan_model::id::Name;
use tympan_model::outline::BoxShape;
use tympan_model::pack::{PresetDecl, PresetValue, ShapeTemplate};
use tympan_model::span::Located;

use crate::read::Table;
use crate::sink::{Sink, quote};

/// Merges each preset the box uses, in the order it names them.
pub(super) fn merge(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    decl: &mut BoxDecl,
    presets: &BTreeMap<Name, PresetDecl>,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) {
    let Some(use_names) = read_use_presets(sink, table) else {
        return;
    };
    for pname in use_names {
        let Some(preset) = presets.get(&pname.value) else {
            sink.error(
                Code::S012,
                Some(decl.name.value.as_str()),
                Some(&pname.path),
                pname.span,
                || format!("Unknown preset {}.", quote(pname.value.as_str())),
            );
            continue;
        };
        words(decl, preset, &pname);
        shaped(sink, decl, preset, &pname, custom_shapes);
    }
}

/// What a preset writes under `key`, when it is a string.
fn said<'a>(preset: &'a PresetDecl, key: &str) -> Option<&'a str> {
    match preset.entries.get(key) {
        Some(PresetValue::String(s)) => Some(s),
        _ => None,
    }
}

/// Fills `slot` from the preset when the box left it empty.
fn fill<T>(
    slot: &mut Option<Located<T>>,
    value: impl FnOnce() -> Option<T>,
    pname: &Located<Name>,
) {
    if slot.is_none()
        && let Some(value) = value()
    {
        *slot = Some(Located::new(value, pname.span, pname.path.clone()));
    }
}

fn words(decl: &mut BoxDecl, preset: &PresetDecl, pname: &Located<Name>) {
    let color = || said(preset, "color").and_then(Name::new);
    fill(&mut decl.look.color, color, pname);
    let surface = || said(preset, "surface").and_then(parse_surface_str);
    fill(&mut decl.look.surface, surface, pname);
    let accent = || said(preset, "accent").and_then(parse_side_str);
    fill(&mut decl.look.accent, accent, pname);
    let border = || said(preset, "border").and_then(Name::new);
    fill(&mut decl.look.border, border, pname);
    let role = || match said(preset, "role")? {
        "primary" => Some(BoxRole::Primary),
        "quiet" => Some(BoxRole::Quiet),
        _ => None,
    };
    fill(&mut decl.look.role, role, pname);
}

fn shaped(
    sink: &mut Sink,
    decl: &mut BoxDecl,
    preset: &PresetDecl,
    pname: &Located<Name>,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) {
    if decl.look.style.is_some() || decl.look.custom_shape.is_some() {
        return;
    }
    let Some(s) = said(preset, "shape") else {
        return;
    };
    let Some(sh) = Name::new(s) else {
        return;
    };
    if custom_shapes.contains_key(&sh) {
        decl.look.custom_shape = Some(Located::new(sh, pname.span, pname.path.clone()));
    } else if BoxShape::from_name(s).is_none() {
        let path = format!("preset.{}.shape", pname.value);
        sink.error(
            Code::S013,
            Some(decl.name.value.as_str()),
            Some(&path),
            pname.span,
            || {
                format!(
                    "{path} = {} is not a shape: write {}, or the name of a [shape.<id>].",
                    quote(s),
                    BoxShape::names().collect::<Vec<_>>().join(", ")
                )
            },
        );
    } else if s != BoxShape::Rectangle.name() {
        decl.look.style = Some(Located::new(sh, pname.span, pname.path.clone()));
        decl.look.by_shape = true;
    }
}

pub(crate) fn read_use_presets(
    sink: &mut Sink,
    table: &Table<'_, '_>,
) -> Option<Vec<Located<Name>>> {
    let field = table.get("use")?;
    if let Some(s) = field.node.value.as_str() {
        let Some(n) = Name::new(s) else {
            field.error(sink, Code::S005, || {
                format!("{} is not a valid preset name.", quote(s))
            });
            return None;
        };
        return Some(vec![Located::new(n, field.node.span, field.path)]);
    }
    let elements = field.array(sink, "a preset name or array of preset names")?;
    let mut out = Vec::new();
    for el in elements {
        if let Some(n) = el.name(sink) {
            out.push(n);
        }
    }
    Some(out)
}

pub(crate) fn parse_surface_str(s: &str) -> Option<Surface> {
    match s {
        "card" => Some(Surface::Card),
        "tint" => Some(Surface::Tint),
        "solid" => Some(Surface::Solid),
        "wash" => Some(Surface::Wash),
        "none" => Some(Surface::None),
        _ => None,
    }
}

fn parse_side_str(s: &str) -> Option<Side> {
    match s {
        "n" => Some(Side::N),
        "e" => Some(Side::E),
        "s" => Some(Side::S),
        "w" => Some(Side::W),
        _ => None,
    }
}
