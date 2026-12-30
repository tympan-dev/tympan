//! One table of the file, read key by key.

use super::faults::{Faults, join, kind};
use super::number::length_of;
use toml::{Table, Value};
use tympan_model::near;

/// One table of the file with its path, so that every read can name what it read.
#[derive(Clone, Copy)]
pub(super) struct Node<'a> {
    pub(super) table: &'a Table,
    pub(super) path: &'a str,
}

impl<'a> Node<'a> {
    pub(super) fn path_of(&self, key: &str) -> String {
        join(self.path, key)
    }

    /// Reports every key that is not one of `known`.
    pub(super) fn only(&self, faults: &mut Faults, known: &[&str]) {
        for key in self.table.keys() {
            if !known.contains(&key.as_str()) {
                faults.keys.insert(faults.out.len());
                let meant = near::only(key, known.iter().copied()).map_or_else(
                    || ".".to_owned(),
                    |near| format!("; did you mean `{near}`?"),
                );
                let all: Vec<String> = known.iter().map(|k| format!("`{k}`")).collect();
                faults.shape(
                    &self.path_of(key),
                    format!("unknown key `{key}`{meant} Valid keys: {}.", all.join(", ")),
                );
            }
        }
    }

    pub(super) fn required(&self, faults: &mut Faults, key: &str) -> Option<&'a Value> {
        let value = self.table.get(key);
        if value.is_none() {
            faults.shape(&self.path_of(key), format!("`{key}` is missing"));
        }
        value
    }

    pub(super) fn wrong(&self, faults: &mut Faults, key: &str, value: &Value, wanted: &str) {
        faults.shape(
            &self.path_of(key),
            format!("`{key}` is {}, expected {wanted}", kind(value)),
        );
    }

    /// The tables under `key`, by name: `[text.box]`, `[text.note]`. Absent, none.
    pub(super) fn children(&self, faults: &mut Faults, key: &str) -> Vec<(&'a str, &'a Table)> {
        let mut out = Vec::new();
        match self.table.get(key) {
            None => {}
            Some(Value::Table(table)) => {
                for (name, value) in table {
                    if let Value::Table(child) = value {
                        out.push((name.as_str(), child));
                    } else {
                        faults.shape(
                            &join(&self.path_of(key), name),
                            format!("`{name}` is {}, expected a table", kind(value)),
                        );
                    }
                }
            }
            Some(other) => self.wrong(faults, key, other, "a table"),
        }
        out
    }

    pub(super) fn child(&self, faults: &mut Faults, key: &str) -> Option<&'a Table> {
        let value = self.required(faults, key)?;
        let table = value.as_table();
        if table.is_none() {
            self.wrong(faults, key, value, "a table");
        }
        table
    }

    pub(super) fn text(&self, faults: &mut Faults, key: &str) -> Option<&'a str> {
        let value = self.required(faults, key)?;
        let text = value.as_str();
        if text.is_none() {
            self.wrong(faults, key, value, "a string");
        }
        text
    }

    pub(super) fn optional_text(&self, faults: &mut Faults, key: &str) -> Option<&'a str> {
        self.table.get(key).and_then(|_| self.text(faults, key))
    }

    pub(super) fn flag(&self, faults: &mut Faults, key: &str) -> bool {
        match self.table.get(key) {
            None => false,
            Some(Value::Boolean(flag)) => *flag,
            Some(other) => {
                self.wrong(faults, key, other, "true or false");
                false
            }
        }
    }

    /// A length in scene units as sub-units, at least `least` thousandths of a unit.
    pub(super) fn length(&self, faults: &mut Faults, key: &str, least: i64) -> Option<i32> {
        let value = self.required(faults, key)?;
        length_of(faults, &self.path_of(key), key, value, least)
    }

    pub(super) fn length_or(
        &self,
        faults: &mut Faults,
        key: &str,
        least: i64,
        default: i32,
    ) -> Option<i32> {
        match self.table.get(key) {
            None => Some(default),
            Some(_) => self.length(faults, key, least),
        }
    }
}
