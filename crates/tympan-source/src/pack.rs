//! Hermetic pack loader (`imports`, `[preset.*]`, `[component.*]`, `[shape.<name>]`)
//! ([shape libraries RFC], #427, #233).
//!
//! Zero filesystem I/O: external pack files are read through [`PackFiles`] supplied by the CLI.
//! Built-in `"editorial"` pack is embedded directly from `packs/editorial.toml`.

use std::collections::BTreeSet;

use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::pack::{ImportSpec, Pack, PackFiles};
use tympan_model::span::Located;

mod sha256;
mod shapes;
mod tables;

use self::sha256::sha256_hex;
pub(crate) use self::tables::parse_pack_table;

use crate::MAX_BYTES;
use crate::read::entries;
use crate::sink::{Sink, quote};

/// Maximum import DAG depth.
pub const MAX_IMPORT_DEPTH: usize = 4;

/// Built-in official editorial shape & preset pack (`packs/editorial.toml`).
pub const EDITORIAL_PACK_BYTES: &[u8] = include_bytes!("../../../packs/editorial.toml");

/// Resolves a figure's `imports` list into a merged [`Pack`] (shapes, presets, components) plus
/// a combined deterministic digest string for `md check`.
pub(crate) fn load_imports(sink: &mut Sink, imports: &[ImportSpec], packs: &dyn PackFiles) -> Pack {
    let mut loader = Loader {
        packs,
        budget: MAX_BYTES,
        stack: BTreeSet::new(),
        merged: Pack::default(),
        digest_inputs: Vec::new(),
    };
    for spec in imports {
        loader.load(sink, spec, 0);
    }
    let mut merged = loader.merged;
    if !loader.digest_inputs.is_empty() {
        let joined = loader.digest_inputs.join("|");
        merged.digest = sha256_hex(joined.as_bytes());
    }
    merged
}

/// The walk of the import graph: what is left of the budget, the packs on the way down and what
/// they hold.
struct Loader<'a> {
    packs: &'a dyn PackFiles,
    budget: usize,
    stack: BTreeSet<String>,
    merged: Pack,
    digest_inputs: Vec<String>,
}

impl Loader<'_> {
    /// Loads one import and, before what it declares itself, its own imports.
    fn load(&mut self, sink: &mut Sink, spec: &ImportSpec, depth: usize) {
        let path = spec.path.value.as_str();
        if !self.admit(sink, spec, depth) {
            return;
        }
        if let Some(bytes) = self.bytes(sink, spec) {
            self.declared(sink, spec, &bytes, depth);
        }
        self.stack.remove(path);
    }

    /// Whether the import may be followed. Then it is on the stack.
    fn admit(&mut self, sink: &mut Sink, spec: &ImportSpec, depth: usize) -> bool {
        let path = spec.path.value.as_str();
        let span = spec.path.span;
        let field_path = spec.path.path.as_str();
        if depth >= MAX_IMPORT_DEPTH {
            sink.error(Code::S033, None, Some(field_path), span, || {
                format!("Import {path} exceeds maximum depth of {MAX_IMPORT_DEPTH}.")
            });
            return false;
        }
        if path.contains("://") || path.starts_with('/') || path.starts_with('\\') {
            sink.error(Code::S032, None, Some(field_path), span, || {
                format!(
                    "Import {} must be a local relative path or built-in pack name.",
                    quote(path)
                )
            });
            return false;
        }
        if !self.stack.insert(path.to_owned()) {
            sink.error(Code::S033, None, Some(field_path), span, || {
                format!("Cyclic import involving {}.", quote(path))
            });
            return false;
        }
        true
    }

    /// The pack's bytes, within the budget and matching the pin.
    fn bytes(&mut self, sink: &mut Sink, spec: &ImportSpec) -> Option<Vec<u8>> {
        let path = spec.path.value.as_str();
        let span = spec.path.span;
        let field_path = spec.path.path.as_str();
        let bytes = if path == "editorial" {
            Some(EDITORIAL_PACK_BYTES.to_vec())
        } else {
            self.packs.read(path)
        };
        let Some(bytes) = bytes else {
            sink.error(Code::S032, None, Some(field_path), span, || {
                format!("Imported pack {} could not be read.", quote(path))
            });
            return None;
        };

        if bytes.len() > self.budget {
            sink.error(Code::S033, None, Some(field_path), span, || {
                format!("Imported packs exceed the {MAX_BYTES}-byte combined size budget.")
            });
            self.budget = 0;
            return None;
        }
        self.budget = self.budget.saturating_sub(bytes.len());

        let actual_digest = sha256_hex(&bytes);
        if let Some(pinned) = &spec.sha256 {
            let want = pinned
                .value
                .strip_prefix("sha256:")
                .unwrap_or(&pinned.value);
            if !want.eq_ignore_ascii_case(&actual_digest) {
                sink.error(Code::S034, None, Some(&pinned.path), pinned.span, || {
                    format!(
                        "Imported pack {} has sha256:{actual_digest}, expected {}.",
                        quote(path),
                        quote(&pinned.value)
                    )
                });
                return None;
            }
        }
        self.digest_inputs.push(format!("{path}:{actual_digest}"));
        Some(bytes)
    }

    /// Adds what the pack declares, after what its `imports` declare.
    fn declared(&mut self, sink: &mut Sink, spec: &ImportSpec, bytes: &[u8], depth: usize) {
        let path = spec.path.value.as_str();
        let span = spec.path.span;
        let field_path = spec.path.path.as_str();
        let Ok(text) = std::str::from_utf8(bytes) else {
            sink.error(Code::S001, None, Some(field_path), span, || {
                format!("Imported pack {} is not valid UTF-8.", quote(path))
            });
            return;
        };

        let Ok(root) = DeTable::parse(text) else {
            sink.error(Code::S002, None, Some(field_path), span, || {
                format!("Imported pack {} is not valid TOML.", quote(path))
            });
            return;
        };

        // Recursively load any transitive `imports = [...]` inside the pack (DAG-checked by `stack`).
        for (key, _, node) in entries(root.get_ref()) {
            if key == "imports"
                && let Some(arr) = node.value.as_array()
            {
                for el in arr {
                    if let Some(sub) = import_spec(el.get_ref(), &spec.path) {
                        self.load(sink, &sub, depth.saturating_add(1));
                    }
                }
            }
        }

        let parsed = parse_pack_table(sink, root.get_ref(), field_path);
        for (name, shape) in parsed.shapes {
            self.merged.shapes.insert(name, shape);
        }
        for (name, preset) in parsed.presets {
            self.merged.presets.insert(name, preset);
        }
        for (name, comp) in parsed.components {
            self.merged.components.insert(name, comp);
        }
    }
}

/// An import a pack names: a path, or a table with its pin. Findings of it are placed at the
/// figure's own import.
fn import_spec(value: &DeValue<'_>, at: &Located<String>) -> Option<ImportSpec> {
    let here = |s: &str| Located::new(s.to_owned(), at.span, at.path.clone());
    if let Some(s) = value.as_str() {
        return Some(ImportSpec {
            path: here(s),
            sha256: None,
        });
    }
    let mut p = None;
    let mut sha = None;
    for (tk, _, tv) in entries(value.as_table()?) {
        let Some(s) = tv.value.as_str() else {
            continue;
        };
        match tk {
            "path" => p = Some(here(s)),
            "sha256" => sha = Some(here(s)),
            _ => {}
        }
    }
    p.map(|path| ImportSpec { path, sha256: sha })
}
