//! What differs between two sources ([diagnostics RFC, "What changed since an earlier
//! version"]): values, not bytes. Layout of the TOML, comments and the alignment of `areas` are
//! not differences. A value is quoted as it is written.
//!
//! [diagnostics RFC, "What changed since an earlier version"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#what-changed-since-an-earlier-version

mod edges;
mod elements;

use self::edges::edge_tables;
use self::elements::{allows, charts, elements, sequence};
use std::collections::{BTreeMap, BTreeSet};
use toml::Spanned;
use toml::de::{DeTable, DeValue};
use tympan_model::diag::{ChangeOp, SourceChange};

/// A table of one source, with the text its values are quoted from.
#[derive(Clone, Copy)]
struct Version<'a, 'i> {
    text: &'i str,
    table: &'a DeTable<'i>,
}

type Value<'a, 'i> = &'a Spanned<DeValue<'i>>;

/// The differences between `old` and `new`, two sources that both parse. `edges` pairs the
/// `[[edge]]` tables of the two by index: both for one edge in both, one alone for an edge that
/// is new or gone. It is in the order of the later source, the removed last.
#[must_use]
pub fn differences(
    old: &str,
    new: &str,
    edges: &[(Option<usize>, Option<usize>)],
) -> Vec<SourceChange> {
    // Both parsed as figures before this is asked, so neither can fail here.
    let (Ok(before), Ok(after)) = (DeTable::parse(old), DeTable::parse(new)) else {
        return Vec::new();
    };
    let before = Version {
        text: old,
        table: before.get_ref(),
    };
    let after = Version {
        text: new,
        table: after.get_ref(),
    };
    let mut found = Vec::new();
    let figure = (table(before, "figure"), table(after, "figure"));
    if let (Some(a), Some(b)) = figure {
        keys("figure", a, b, &mut found);
    }
    boxes(before, after, &mut found);
    edge_tables(before, after, edges, &mut found);
    elements(
        "key",
        "key",
        tables(before, "key"),
        tables(after, "key"),
        &mut found,
    );
    allows(before, after, &mut found);
    charts(before, after, &mut found);
    sequence(before, after, &mut found);
    found
}

fn table<'a, 'i>(of: Version<'a, 'i>, key: &str) -> Option<Version<'a, 'i>> {
    let table = value(of, key)?.get_ref().as_table()?;
    Some(Version {
        text: of.text,
        table,
    })
}

fn value<'a, 'i>(of: Version<'a, 'i>, key: &str) -> Option<Value<'a, 'i>> {
    of.table
        .iter()
        .find(|(k, _)| k.get_ref() == key)
        .map(|(_, v)| v)
}

fn names(of: Option<Version<'_, '_>>) -> BTreeSet<String> {
    of.map_or_else(BTreeSet::new, |of| {
        of.table
            .iter()
            .map(|(k, _)| k.get_ref().to_string())
            .collect()
    })
}

fn quoted(of: Version<'_, '_>, value: Value<'_, '_>) -> String {
    of.text.get(value.span()).unwrap_or_default().to_owned()
}

/// The values under each key of two tables that stand for one thing.
fn keys(path: &str, old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let mut all = names(Some(old));
    all.extend(names(Some(new)));
    for key in all {
        let (a, b) = (value(old, &key), value(new, &key));
        let same = match (a, b) {
            (Some(a), Some(b)) => meaning(&key, a.get_ref()) == meaning(&key, b.get_ref()),
            _ => false,
        };
        if same {
            continue;
        }
        let op = match (a, b) {
            (None, _) => ChangeOp::Add,
            (_, None) => ChangeOp::Remove,
            _ => ChangeOp::Set,
        };
        found.push(SourceChange {
            op,
            path: format!("{path}.{key}"),
            old: a.map(|a| quoted(old, a)),
            new: b.map(|b| quoted(new, b)),
        });
    }
}

/// A value without how it was written.
fn meaning(key: &str, value: &DeValue<'_>) -> String {
    match value {
        // The cells of `areas`, however they are aligned.
        DeValue::String(s) if key == "areas" => s
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        DeValue::String(s) => format!("s{s}"),
        DeValue::Integer(n) => number(n.as_str()),
        DeValue::Float(n) => number(n.as_str()),
        DeValue::Boolean(b) => format!("b{b}"),
        DeValue::Datetime(d) => format!("d{d}"),
        DeValue::Array(items) => {
            let items: Vec<String> = items.iter().map(|v| meaning(key, v.get_ref())).collect();
            format!("[{}]", items.join(","))
        }
        DeValue::Table(table) => {
            let entries: BTreeMap<&str, String> = table
                .iter()
                .map(|(k, v)| (k.get_ref().as_ref(), meaning(k.get_ref(), v.get_ref())))
                .collect();
            format!("{entries:?}")
        }
    }
}

/// `12`, `+12`, `12.0` and `1_2` are one number.
fn number(written: &str) -> String {
    let plain: String = written.chars().filter(|&c| c != '_' && c != '+').collect();
    let plain = if plain.contains('.') {
        plain.trim_end_matches('0').trim_end_matches('.')
    } else {
        &plain
    };
    format!("n{plain}")
}

fn whole(op: ChangeOp, path: String, old: Option<String>, new: Option<String>) -> SourceChange {
    SourceChange { op, path, old, new }
}

fn boxes(old: Version<'_, '_>, new: Version<'_, '_>, found: &mut Vec<SourceChange>) {
    let (a, b) = (table(old, "box"), table(new, "box"));
    let mut all = names(a);
    all.extend(names(b));
    for name in all {
        let path = format!("box.{name}");
        let was = a.and_then(|a| table(a, &name));
        let is = b.and_then(|b| table(b, &name));
        match (was, is) {
            (Some(was), Some(is)) => keys(&path, was, is, found),
            (None, _) => found.push(whole(ChangeOp::Add, path, None, None)),
            (_, None) => found.push(whole(ChangeOp::Remove, path, None, None)),
        }
    }
}

/// The tables of an array such as `[[edge]]`.
fn tables<'a, 'i>(of: Version<'a, 'i>, key: &str) -> Vec<Version<'a, 'i>> {
    let Some(array) = value(of, key).and_then(|v| v.get_ref().as_array()) else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(|v| v.get_ref().as_table())
        .map(|table| Version {
            text: of.text,
            table,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_of_the_text_is_no_difference() {
        let old = "[figure]\nareas = \"\"\"\na    b\n\"\"\"\ngap = 12\n";
        let new = "# said again\n[figure]\ngap=12.0\nareas = \"a b\"\n";
        assert_eq!(differences(old, new, &[]), []);
    }

    #[test]
    fn timeline_spans_match_by_id_or_lane_and_label() {
        let old = r#"[figure]
title = "Plan"
[chart.move]
kind = "timeline"
lanes = ["Bakers", "Shop"]
spans = [
  { id = "first", lane = "Bakers", label = "First", from = "2027-01-01", to = "2027-01-10" },
  { lane = "Shop", label = "Stock", from = "2027-02-01", to = "2027-02-10" },
]
"#;
        let new = r#"[figure]
title = "Plan"
[chart.move]
kind = "timeline"
lanes = ["Bakers", "Shop"]
spans = [
  { id = "extra", lane = "Bakers", label = "Extra", from = "2027-01-01", to = "2027-01-05" },
  { id = "first", lane = "Bakers", label = "First", from = "2027-01-01", to = "2027-01-15" },
  { lane = "Shop", label = "Stock", from = "2027-02-01", to = "2027-02-20" },
]
"#;
        let found = differences(old, new, &[]);
        assert_eq!(found.len(), 3, "{found:?}");
        assert_eq!(found[0].op, ChangeOp::Add);
        assert_eq!(found[0].path, "chart.move.spans[0]");
        assert_eq!(found[1].op, ChangeOp::Set);
        assert_eq!(found[1].path, "chart.move.spans[1].to");
        assert_eq!(found[2].op, ChangeOp::Set);
        assert_eq!(found[2].path, "chart.move.spans[2].to");
    }
}
