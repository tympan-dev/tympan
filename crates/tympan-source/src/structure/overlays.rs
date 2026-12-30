//! `[zone.<id>]` backdrops and `[callout.<id>]` captions, which stand beside the grid.

use std::collections::BTreeMap;

use toml::de::DeTable;
use tympan_model::diag::Code;
use tympan_model::figure::FigureParts;
use tympan_model::id::Name;
use tympan_model::pack::PresetDecl;
use tympan_model::span::Span;

use super::names::Declared;
use super::or_boxes;
use crate::boxes;
use crate::read::{Node, Table, bad_name, entries, kind};
use crate::sink::{Sink, quote};

/// Each `[<of>.<id>]` of the section with a usable id and a table, after reporting the others.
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
        if let Some((name, table)) = one(sink, of, id, span, node) {
            read(sink, name, table);
        }
    }
}

fn one<'a, 'i>(
    sink: &mut Sink,
    of: &str,
    id: &str,
    span: Span,
    node: Node<'a, 'i>,
) -> Option<(Name, Table<'a, 'i>)> {
    let path = format!("{of}.{id}");
    let Some(name) = Name::new(id) else {
        sink.error(Code::S005, Some(id), Some(&path), span, || {
            bad_name(&path, id)
        });
        return None;
    };
    let Some(inner): Option<&'a DeTable<'i>> = node.value.as_table() else {
        sink.error(Code::S004, Some(id), Some(&path), node.span, || {
            format!("{path} must be a table, not {}.", kind(node.value))
        });
        return None;
    };
    Some((
        name,
        Table::new(inner, path, Some(id.to_owned()), node.span),
    ))
}

pub(super) fn zones(
    sink: &mut Sink,
    node: Node<'_, '_>,
    presets: &BTreeMap<Name, PresetDecl>,
    declared: Declared<'_>,
    parts: &mut FigureParts,
) {
    each(sink, "zone", node, |sink, name, ztbl| {
        let Some(zdecl) = boxes::zone_decl(sink, &ztbl, name, presets) else {
            return;
        };
        for member in &zdecl.over {
            if declared.missing(&member.value) {
                let m = &member.value;
                sink.error(
                    Code::S012,
                    Some(zdecl.name.value.as_str()),
                    Some(&member.path),
                    member.span,
                    || {
                        format!(
                            "{} names {}, which is not a box{}",
                            member.path,
                            quote(m.as_str()),
                            or_boxes(m, declared.ids)
                        )
                    },
                );
            }
        }
        parts.decor.zones.push(zdecl);
    });
}

pub(super) fn callouts(
    sink: &mut Sink,
    node: Node<'_, '_>,
    declared: Declared<'_>,
    parts: &mut FigureParts,
) {
    each(sink, "callout", node, |sink, name, ctbl| {
        let Some(cdecl) = boxes::callout_decl(sink, &ctbl, name) else {
            return;
        };
        if declared.missing(&cdecl.to.value) {
            let target = &cdecl.to.value;
            sink.error(
                Code::S012,
                Some(cdecl.name.value.as_str()),
                Some(&cdecl.to.path),
                cdecl.to.span,
                || {
                    format!(
                        "{} anchors to {}, which is not a box{}",
                        cdecl.to.path,
                        quote(target.as_str()),
                        or_boxes(target, declared.ids)
                    )
                },
            );
        }
        parts.decor.callouts.push(cdecl);
    });
}
