//! The `[chart.<id>]` tables of a file.

use crate::read::{Table, bad_name, entries, kind};
use crate::sink::Sink;
use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

/// Every `[chart.<id>]` of a figure holding charts in `areas`: each table and its checked id.
/// Invalid names are added to `bad` so `areas` does not report them again.
pub(crate) fn each_chart<'a, 'i>(
    sink: &mut Sink,
    section: &'a DeValue<'i>,
    at: Span,
    bad: &mut std::collections::BTreeSet<String>,
) -> Vec<(Table<'a, 'i>, Located<Name>)> {
    let Some(charts) = section.as_table() else {
        sink.error(Code::S004, None, Some("chart"), at, || {
            format!(
                "chart must be a table of [chart.<id>] tables, not {}.",
                kind(section)
            )
        });
        return Vec::new();
    };
    let mut found = Vec::new();
    for (key, key_span, node) in entries(charts) {
        let path = format!("chart.{key}");
        let name = Name::new(key);
        if name.is_none() {
            sink.error(Code::S005, Some(key), Some(&path), key_span, || {
                bad_name(&path, key)
            });
            bad.insert(key.to_owned());
        }
        let inner = node.value.as_table();
        if inner.is_none() {
            sink.error(Code::S004, Some(key), Some(&path), node.span, || {
                format!("{path} must be a table, not {}.", kind(node.value))
            });
        }
        if let (Some(name), Some(inner)) = (name, inner) {
            let table = Table::new(inner, path.clone(), Some(key.to_owned()), node.span);
            found.push((table, Located::new(name, key_span, path)));
        }
    }
    found
}

/// The one `[chart.<id>]` of a figure, its id checked: the table, the id and where the id is
/// written. `None` when there is none to read; the reasons are in the sink.
pub(crate) fn only<'a, 'i>(
    sink: &mut Sink,
    section: &'a DeValue<'i>,
    at: Span,
) -> Option<(Table<'a, 'i>, Located<Name>)> {
    let Some(charts) = section.as_table() else {
        sink.error(Code::S004, None, Some("chart"), at, || {
            format!(
                "chart must be a table of [chart.<id>] tables, not {}.",
                kind(section)
            )
        });
        return None;
    };
    let mut all = entries(charts).into_iter();
    let (key, key_span, node) = all.next()?;
    if let Some((second, span, _)) = all.next() {
        let path = format!("chart.{second}");
        sink.error(Code::S010, Some(second), Some(&path), span, || {
            format!("{path}: a figure holds one chart; several in one figure are not built yet.")
        });
        return None;
    }
    let path = format!("chart.{key}");
    let Some(name) = Name::new(key) else {
        sink.error(Code::S005, Some(key), Some(&path), key_span, || {
            bad_name(&path, key)
        });
        return None;
    };
    let Some(inner) = node.value.as_table() else {
        sink.error(Code::S004, Some(key), Some(&path), node.span, || {
            format!("{path} must be a table, not {}.", kind(node.value))
        });
        return None;
    };
    let table = Table::new(inner, path.clone(), Some(key.to_owned()), node.span);
    Some((table, Located::new(name, key_span, path)))
}
