//! The rewrite of an `[[edge]]` with a list of ends and a label into one table for each end.

use toml::de::DeTable;
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::span::Span;

use crate::inside::Repair;
use crate::read::{Node, entries, span_of};

/// Proposes expanding an `[[edge]]` table with a list of ends and a `label` into separate
/// `[[edge]]` tables, copying every other key.
pub(crate) fn label_repair(
    repairs: &mut Vec<Repair>,
    source: &str,
    path: &str,
    item: &str,
    de_table: &DeTable<'_>,
    table_span: Span,
) {
    let all = entries(de_table);
    let find = |key: &str| all.iter().find(|(k, _, _)| *k == key).copied();
    if find("id").is_some() {
        return;
    }
    let Some((_, _, label_node)) = find("label") else {
        return;
    };
    if label_node.value.as_str().is_none() {
        return;
    }
    let (Some((_, _, from)), Some((_, _, to))) = (find("from"), find("to")) else {
        return;
    };
    let (list_key, elements) = match (from.value.as_array(), to.value.as_array()) {
        (Some(items), None) if to.value.as_str().is_some() => ("from", items),
        (None, Some(items)) if from.value.as_str().is_some() => ("to", items),
        _ => return,
    };
    if elements.is_empty() {
        return;
    }
    let raw_elements: Option<Vec<&str>> = elements
        .iter()
        .map(|el| {
            let text = el.get_ref().as_str()?;
            Name::new(text)?;
            let span = span_of(el);
            source.get(span.start()..span.end())
        })
        .collect();
    let Some(raw_elements) = raw_elements else {
        return;
    };
    let Some(header) = source.get(table_span.start()..table_span.end()) else {
        return;
    };
    let split = Split {
        source,
        all: &all,
        list_key,
        ends: &raw_elements,
    };
    let written = if header.starts_with('{') {
        split.inline().map(|text| (table_span, text))
    } else {
        split.headed(table_span)
    };
    let Some((whole_span, replacement)) = written else {
        return;
    };
    let title = if raw_elements.len() == 1 {
        format!("Write {path} with a single end")
    } else {
        format!(
            "Write {path} as {} separate [[edge]] tables",
            raw_elements.len()
        )
    };
    repairs.push(Repair {
        code: Code::S013,
        id: item.to_owned(),
        path: format!("{path}.label"),
        title,
        edits: vec![(whole_span, replacement)],
        keys: vec![path.to_owned()],
    });
}

/// One `[[edge]]` to write as one table for each end of its list.
struct Split<'a, 'i> {
    source: &'a str,
    /// The entries of the table, in source order.
    all: &'a [(&'a str, Span, Node<'a, 'i>)],
    /// `from` or `to`: the key with the list.
    list_key: &'a str,
    /// The ends of the list, as written.
    ends: &'a [&'a str],
}

impl Split<'_, '_> {
    /// An entry as written from `start`, with the list replaced by one of its ends.
    fn entry(&self, start: usize, key: &str, node: Node<'_, '_>, end: &str) -> Option<String> {
        if key == self.list_key {
            let prefix = self.source.get(start..node.span.start())?;
            Some(format!("{prefix}{end}"))
        } else {
            self.source.get(start..node.span.end()).map(str::to_owned)
        }
    }

    /// The tables written inline, as the original is.
    fn inline(&self) -> Option<String> {
        let mut tables = Vec::with_capacity(self.ends.len());
        for raw_end in self.ends {
            let mut pairs = Vec::with_capacity(self.all.len());
            for &(key, key_span, node) in self.all {
                pairs.push(self.entry(key_span.start(), key, node, raw_end)?);
            }
            tables.push(format!("{{ {} }}", pairs.join(", ")));
        }
        Some(tables.join(", "))
    }

    /// Where the line of `at` starts, when only spaces come before it; else `at`.
    fn line_start(&self, at: usize) -> usize {
        let start = self
            .source
            .get(..at)
            .and_then(|s| s.rfind('\n'))
            .map_or(0, |i| i.saturating_add(1));
        if self
            .source
            .get(start..at)
            .is_some_and(|s| s.trim().is_empty())
        {
            start
        } else {
            at
        }
    }

    /// The tables written under `[[edge]]` headers, and the span they replace.
    fn headed(&self, table_span: Span) -> Option<(Span, String)> {
        let header_start = self.line_start(table_span.start());
        let header_line = self.source.get(header_start..table_span.end())?;
        let end = self.all.iter().map(|(_, _, node)| node.span.end()).max()?;
        if end < header_start {
            return None;
        }
        let nl = if self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut tables = Vec::with_capacity(self.ends.len());
        for raw_end in self.ends {
            let mut lines = Vec::with_capacity(self.all.len().saturating_add(1));
            lines.push(header_line.to_owned());
            for &(key, key_span, node) in self.all {
                let start = self.line_start(key_span.start());
                lines.push(self.entry(start, key, node, raw_end)?);
            }
            tables.push(lines.join(nl));
        }
        Some((
            Span::new(header_start, end),
            tables.join(&format!("{nl}{nl}")),
        ))
    }
}
