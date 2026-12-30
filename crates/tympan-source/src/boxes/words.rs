//! The keys of a box that say how it looks and where it stands, most of them one of a few words.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::figure::{
    Align, Alignment, BoxDecl, BoxRole, Heading, HeadingMode, Side, Surface,
};
use tympan_model::id::Name;
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::pack::ShapeTemplate;
use tympan_model::span::Located;

use crate::read::Table;
use crate::sink::Sink;

/// `shape` names a built-in shape OR a declarative parametric shape from an imported pack.
pub(crate) fn shape(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    decl: &mut BoxDecl,
    custom_shapes: &BTreeMap<Name, ShapeTemplate>,
) {
    let Some(name) = table.optional_name(sink, "shape") else {
        return;
    };
    let Some(field) = table.get("shape") else {
        return;
    };
    let value = name.value.as_str();
    if custom_shapes.contains_key(&name.value) {
        decl.custom_shape = Some(name);
        return;
    }
    if BoxShape::from_name(value).is_none() {
        let names: Vec<&str> = BoxShape::names().collect();
        table.error(sink, Code::S013, &field, || {
            let meant = BoxShape::meant_by(value).map_or_else(
                || near::ending(value, BoxShape::names()),
                |shape| near::its(value, shape.name()),
            );
            format!(
                "`{value}` is not a shape: write {}{meant}",
                names.join(", ")
            )
        });
    } else if decl.style.is_some()
        || (table.get("areas").is_some() && value == BoxShape::Text.name())
    {
        table.error(sink, Code::S013, &field, || {
            "`shape` is for a box that is no container and names no `style`.".to_owned()
        });
    } else if value != BoxShape::Rectangle.name() {
        decl.style = Some(name);
        decl.by_shape = true;
    }
}

pub(crate) fn surface_word(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Surface>> {
    let field = table.get(key)?;
    let words = [
        ("card", Surface::Card),
        ("tint", Surface::Tint),
        ("solid", Surface::Solid),
        ("wash", Surface::Wash),
        ("none", Surface::None),
    ];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

pub(super) fn side_word(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
) -> Option<Located<Side>> {
    let field = table.get(key)?;
    let words = [
        ("n", Side::N),
        ("e", Side::E),
        ("s", Side::S),
        ("w", Side::W),
    ];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}

pub(super) fn heading_spec(
    sink: &mut Sink,
    table: &Table<'_, '_>,
) -> (Option<Located<Heading>>, Option<Located<HeadingMode>>) {
    let mode_words = [
        ("inset", HeadingMode::Inset),
        ("banner", HeadingMode::Banner),
        ("badge", HeadingMode::Badge),
    ];
    let explicit_mode = table.get("heading_mode").and_then(|f| {
        let v = table.word(sink, &f, &mode_words)?;
        Some(Located::new(v, f.node.span, f.path))
    });
    let Some(field) = table.get("heading") else {
        return (None, explicit_mode);
    };
    let words = [
        ("nw", Heading::Nw),
        ("n", Heading::N),
        ("ne", Heading::Ne),
        ("sw", Heading::Sw),
        ("s", Heading::S),
        ("se", Heading::Se),
    ];
    if let Some(raw) = field.node.value.as_table() {
        let inner = Table::new(raw, field.path.clone(), table.id.clone(), field.node.span);
        inner.known_keys(sink, &["at", "mode"], |_, _| None);
        let at = inner.get("at").and_then(|f| {
            let v = inner.word(sink, &f, &words)?;
            Some(Located::new(v, f.node.span, f.path))
        });
        let mode = inner
            .get("mode")
            .and_then(|f| {
                let v = inner.word(sink, &f, &mode_words)?;
                Some(Located::new(v, f.node.span, f.path))
            })
            .or(explicit_mode);
        return (at, mode);
    }
    if let Some(s) = field.node.value.as_str() {
        let shorthand = match s {
            "inset" => Some(HeadingMode::Inset),
            "banner" => Some(HeadingMode::Banner),
            "badge" => Some(HeadingMode::Badge),
            _ => None,
        };
        if let Some(mode) = shorthand {
            return (
                Some(Located::new(
                    Heading::Nw,
                    field.node.span,
                    field.path.clone(),
                )),
                Some(Located::new(mode, field.node.span, field.path)),
            );
        }
    }
    let at = table
        .word(sink, &field, &words)
        .map(|v| Located::new(v, field.node.span, field.path));
    (at, explicit_mode)
}
pub(super) fn alignment(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<Alignment>> {
    const WORDS: [(&str, Align); 4] = [
        ("center", Align::Center),
        ("start", Align::Start),
        ("end", Align::End),
        ("stretch", Align::Stretch),
    ];
    let field = table.get("align")?;
    let value = if field.node.value.as_array().is_some() {
        let elements = table.array(sink, &field, "a word or [x, y]")?;
        let [x, y] = elements.as_slice() else {
            table.error(sink, Code::S013, &field, || {
                format!(
                    "{} has {} entries; it must be one word for both axes or [x, y].",
                    field.path,
                    elements.len()
                )
            });
            return None;
        };
        let x = table.word(sink, x, &WORDS);
        let y = table.word(sink, y, &WORDS);
        Alignment { x: x?, y: y? }
    } else {
        let both = table.word(sink, &field, &WORDS)?;
        Alignment { x: both, y: both }
    };
    Some(Located::new(value, field.node.span, field.path))
}

pub(super) fn box_role(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Located<BoxRole>> {
    let field = table.get("role")?;
    let words = [("primary", BoxRole::Primary), ("quiet", BoxRole::Quiet)];
    let value = table.word(sink, &field, &words)?;
    Some(Located::new(value, field.node.span, field.path))
}
