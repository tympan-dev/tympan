//! What is found wrong with a kit, and where in its file.

use crate::{KIT_FILE, KIT_VERSION, KitFiles};
use std::collections::BTreeSet;
use toml::Value;
use toml::de::{DeTable, DeValue};
use tympan_model::diag::{Code, Diagnostic, Location, Subject};
use tympan_model::span::{LineIndex, Span};

/// The faults found so far.
pub(super) struct Faults {
    pub(super) out: Vec<Diagnostic>,
    /// The faults that are about a key itself, not its value, by their place in `out`.
    pub(super) keys: BTreeSet<usize>,
}

impl Faults {
    pub(super) fn add(&mut self, code: Code, path: &str, message: String) {
        self.at(code, path, None, message);
    }

    pub(super) fn at(
        &mut self,
        code: Code,
        path: &str,
        location: Option<Location>,
        message: String,
    ) {
        let mut diagnostic = Diagnostic::new(code, message);
        diagnostic.subjects.push(Subject {
            id: None,
            path: (!path.is_empty()).then(|| path.to_owned()),
            file: KIT_FILE.to_owned(),
            location,
        });
        self.out.push(diagnostic);
    }

    /// A fault of the file's shape: it is not a version 1 kit.
    pub(super) fn shape(&mut self, path: &str, message: String) {
        self.add(
            Code::K005,
            path,
            format!("not a version {KIT_VERSION} kit: {message}"),
        );
    }
}

pub(super) fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

pub(super) fn kind(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "a string",
        Value::Integer(_) => "an integer",
        Value::Float(_) => "a number",
        Value::Boolean(_) => "a boolean",
        Value::Datetime(_) => "a date",
        Value::Array(_) => "an array",
        Value::Table(_) => "a table",
    }
}

/// Gives each fault of the kit its place in the kit's own `kit.toml` and that file's name. A
/// fault at a key the file does not write is put at the nearest table above it that it does.
pub(super) fn placed(faults: &mut Faults, files: &dyn KitFiles) {
    if faults.out.is_empty() {
        return;
    }
    let name = files.name_of(KIT_FILE);
    let bytes = files.read(KIT_FILE).unwrap_or_default();
    let text = std::str::from_utf8(&bytes).unwrap_or_default();
    let root = DeTable::parse(text).ok();
    let lines = LineIndex::new(text);
    for (at, diagnostic) in faults.out.iter_mut().enumerate() {
        for subject in &mut diagnostic.subjects {
            subject.file.clone_from(&name);
            if subject.location.is_some() {
                continue;
            }
            let (Some(root), Some(path)) = (&root, &subject.path) else {
                continue;
            };
            let at_key = faults.keys.contains(&at);
            subject.location =
                span_of(root.get_ref(), path, at_key).map(|span| Location::new(&lines, span));
        }
    }
}

/// The bytes of the value at the dotted `path`, or with `at_key` of its last key; else of the
/// deepest table on the way that is written.
pub(super) fn span_of(root: &DeTable<'_>, path: &str, at_key: bool) -> Option<Span> {
    let mut table = root;
    let mut deepest = None;
    let mut parts = path.split('.').peekable();
    while let Some(part) = parts.next() {
        let Some((key, value)) = table.iter().find(|(k, _)| k.get_ref() == part) else {
            break;
        };
        let range = if at_key && parts.peek().is_none() {
            key.span()
        } else {
            value.span()
        };
        deepest = Some(Span::new(range.start, range.end));
        match value.get_ref() {
            DeValue::Table(child) => table = child,
            DeValue::String(_)
            | DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)
            | DeValue::Array(_) => break,
        }
    }
    deepest
}
