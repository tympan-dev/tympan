//! JSON data, an object of arrays or an array of objects, as the same columns of cells that CSV
//! gives. A number is taken as its digits are written, so nothing passes through a float.

use std::fmt;

use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

use crate::csv::{Column, MOST_COLUMNS};

/// The members of an object in the order written, repeats kept so that they can be refused.
struct Members<'a>(Vec<(String, &'a RawValue)>);

impl<'de: 'a, 'a> Deserialize<'de> for Members<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read<'a>(std::marker::PhantomData<&'a ()>);

        impl<'de: 'a, 'a> Visitor<'de> for Read<'a> {
            type Value = Members<'a>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut all = Vec::new();
                while let Some(member) = map.next_entry::<String, &'a RawValue>()? {
                    all.push(member);
                }
                Ok(Members(all))
            }
        }

        deserializer.deserialize_map(Read(std::marker::PhantomData))
    }
}

/// The columns of a JSON file, `None` for a `null`. `most` bounds the cells read.
///
/// # Errors
///
/// Why the bytes are not such a file.
pub(crate) fn columns(bytes: &[u8], most: usize) -> Result<Vec<Column>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_bytes| "the file is not UTF-8.".to_owned())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let broken = |e: serde_json::Error| {
        format!("it is not JSON of columns, an object of arrays or an array of objects: {e}.")
    };
    let columns = if text.trim_start().starts_with('[') {
        records(serde_json::from_str(text).map_err(broken)?, most)?
    } else {
        arrays(serde_json::from_str(text).map_err(broken)?, most)?
    };
    if columns.is_empty() {
        return Err("the file holds no column.".to_owned());
    }
    Ok(columns)
}

/// The name, if another column may have it.
fn once<'a>(columns: &[Column], name: &'a str) -> Result<&'a str, String> {
    if columns.len() >= MOST_COLUMNS {
        return Err(format!("it has more than {MOST_COLUMNS} columns."));
    }
    if columns.iter().any(|(n, _)| n == name) {
        return Err(format!("it names `{name}` twice."));
    }
    Ok(name)
}

fn arrays(object: Members<'_>, most: usize) -> Result<Vec<Column>, String> {
    let mut columns: Vec<Column> = Vec::new();
    let mut read = 0_usize;
    for (name, value) in object.0 {
        once(&columns, &name)?;
        let elements: Vec<&RawValue> = serde_json::from_str(value.get())
            .map_err(|_e| format!("`{name}` is not an array, one value a row."))?;
        read = read.saturating_add(elements.len());
        if read > most.saturating_mul(2) {
            return Err(format!("the file has more than {most} values."));
        }
        if let Some((first, held)) = columns.first()
            && held.len() != elements.len()
        {
            return Err(format!(
                "`{name}` has {} values and `{first}` has {}; every column has one a row.",
                elements.len(),
                held.len()
            ));
        }
        let cells: Result<Vec<_>, String> = elements
            .iter()
            .enumerate()
            .map(|(row, v)| cell(v, &name, row))
            .collect();
        columns.push((name, cells?));
    }
    Ok(columns)
}

fn records(rows: Vec<Members<'_>>, most: usize) -> Result<Vec<Column>, String> {
    let mut columns: Vec<Column> = Vec::new();
    let mut read = 0_usize;
    for (row, record) in rows.into_iter().enumerate() {
        let number = row.saturating_add(1);
        read = read.saturating_add(record.0.len());
        if read > most.saturating_mul(2) {
            return Err(format!("the file has more than {most} values."));
        }
        if row == 0 {
            for (name, _) in &record.0 {
                once(&columns, name)?;
                columns.push((name.clone(), Vec::new()));
            }
        }
        if record.0.len() != columns.len() {
            return Err(format!(
                "record {number} has {} keys and the first has {}; write null where a value is \
                 missing.",
                record.0.len(),
                columns.len()
            ));
        }
        for (name, held) in &mut columns {
            let value = record.0.iter().find(|(n, _)| n == name);
            let Some((_, value)) = value else {
                return Err(format!(
                    "record {number} has no `{name}`; write null where a value is missing."
                ));
            };
            held.push(cell(value, name, row)?);
        }
    }
    Ok(columns)
}

fn cell(value: &RawValue, name: &str, row: usize) -> Result<Option<String>, String> {
    let text = value.get();
    match text.bytes().next() {
        Some(b'n') => Ok(None),
        Some(b'"') => serde_json::from_str(text)
            .map(Some)
            .map_err(|e| format!("`{name}`, row {}: {e}.", row.saturating_add(1))),
        Some(b'-' | b'0'..=b'9') => Ok(Some(text.to_owned())),
        _ => Err(format!(
            "`{name}`, row {} is not a number, a string or null.",
            row.saturating_add(1)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::columns;

    #[test]
    fn both_shapes_give_the_same_columns_with_digits_as_written() {
        let arrays = br#"{"month": ["2026-01", "2026-02"], "n": [1.50, null]}"#;
        let records = br#"[{"month": "2026-01", "n": 1.50}, {"n": null, "month": "2026-02"}]"#;
        let read = columns(arrays, 100).expect("JSON");
        assert_eq!(read, columns(records, 100).expect("JSON"));
        assert_eq!(read[1].1, [Some("1.50".to_owned()), None]);
    }

    #[test]
    fn what_is_not_columns_is_refused_with_its_place() {
        let refused = |text: &str| columns(text.as_bytes(), 100).expect_err("refused");
        assert!(refused(r#"{"a": [1], "a": [2]}"#).contains("twice"));
        assert!(refused(r#"{"a": [1], "b": [1, 2]}"#).contains("one a row"));
        assert!(refused(r#"[{"a": 1}, {"b": 2}]"#).contains("record 2 has no `a`"));
        assert!(refused(r#"[{"a": 1, "b": 2}, {"a": 3}]"#).contains("write null"));
        assert!(refused(r#"{"a": [true]}"#).contains("row 1"));
        assert!(refused(r#"{"a": 1}"#).contains("not an array"));
        assert!(refused("{").contains("not JSON"));
        assert!(refused("[]").contains("no column"));
        assert!(columns(br#"{"a": [1, 2, 3]}"#, 1).is_err());
        let wide: Vec<String> = (0..1001).map(|n| format!(r#""c{n}": 1"#)).collect();
        let refused = |text: &str| columns(text.as_bytes(), 65536).expect_err("refused");
        assert!(refused(&format!("[{{{}}}]", wide.join(","))).contains("1000 columns"));
        let arrays = wide.join(",").replace(": 1", ": [1]");
        assert!(refused(&format!("{{{arrays}}}")).contains("1000 columns"));
    }
}
