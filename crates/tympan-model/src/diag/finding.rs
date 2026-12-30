//! Building and reading one finding: its place, its measurements and its fixes.

use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Serialize, Serializer};

use crate::span::{LineIndex, Span};

use super::{
    Code, Diagnostic, Edit, Fix, FixResult, Location, Measurements, Severity, Size, Units,
};

impl Location {
    /// The location of a span: the line and column of its start.
    #[must_use]
    pub fn new(lines: &LineIndex, span: Span) -> Location {
        let start = lines.position(span.start());
        Location {
            line: start.line,
            column: start.column,
            span,
        }
    }

    /// The 1-based line.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// The 1-based column, in characters.
    #[must_use]
    pub fn column(&self) -> usize {
        self.column
    }

    /// The bytes.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span
    }
}

impl Measurements {
    /// Adds a number, or replaces the one of the same name.
    pub fn set(&mut self, name: &'static str, value: Units) {
        match self.0.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name, value)),
        }
    }

    /// The number of this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Units> {
        self.0.iter().find(|(n, _)| *n == name).map(|&(_, v)| v)
    }

    /// Every number with its name, in the order added.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Units)> {
        self.0.iter().copied()
    }
}

impl Serialize for Measurements {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl Fix {
    /// A fix whose edits the caller has applied and run: the targeted diagnostic was gone and
    /// no new error appeared. `errors` is how many errors the figure then still has (`ok` is
    /// that it has none and a scene), `canvas` its size then, if it had a scene.
    #[must_use]
    pub fn tried(
        title: impl Into<String>,
        edits: Vec<Edit>,
        errors: usize,
        canvas: Option<Size>,
    ) -> Fix {
        Fix {
            title: title.into(),
            edits,
            tried: true,
            result: FixResult {
                ok: errors == 0 && canvas.is_some(),
                errors,
                canvas,
            },
        }
    }

    /// Says that the edits are of `file`, not of the figure, in the edits and the title.
    pub fn edit_file(&mut self, file: &str) {
        for edit in &mut self.edits {
            edit.file = Some(file.to_owned());
        }
        self.title = format!("{} in {file}", self.title);
    }

    /// What the change is, in words.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The edits.
    #[must_use]
    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }

    /// Whether the figure passes with the fix applied.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.result.ok
    }

    /// How many errors the figure has with the fix applied.
    #[must_use]
    pub fn errors(&self) -> usize {
        self.result.errors
    }

    /// The figure's size with the fix applied, if it then has a scene.
    #[must_use]
    pub fn canvas(&self) -> Option<Size> {
        self.result.canvas
    }
}

impl Diagnostic {
    /// A diagnostic with nothing but its code and sentence.
    #[must_use]
    pub fn new(code: Code, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            code,
            slug: String::new(),
            blocks: code.class().severity() == Severity::Error,
            message: message.into(),
            subjects: Vec::new(),
            measurements: Measurements::default(),
            cause: None,
            fixes: Vec::new(),
        }
    }

    /// The code.
    #[must_use]
    pub fn code(&self) -> Code {
        self.code
    }

    /// The severity of the code's class.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.code.class().severity()
    }

    /// The readable name; empty until the diagnostic is in a report.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    pub(super) fn order(&self) -> (bool, Severity, Option<(&str, Span)>, Code) {
        let place = self
            .subjects
            .first()
            .and_then(|s| Some((s.file.as_str(), s.location?.span)));
        (!self.blocks, self.severity(), place, self.code)
    }
}

impl Serialize for Diagnostic {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Diagnostic", 9)?;
        s.serialize_field("code", &self.code)?;
        s.serialize_field("slug", &self.slug)?;
        s.serialize_field("severity", &self.severity())?;
        s.serialize_field("blocks", &self.blocks)?;
        s.serialize_field("message", &self.message)?;
        s.serialize_field("subjects", &self.subjects)?;
        s.serialize_field("measurements", &self.measurements)?;
        s.serialize_field("cause", &self.cause)?;
        s.serialize_field("fixes", &self.fixes)?;
        s.end()
    }
}
