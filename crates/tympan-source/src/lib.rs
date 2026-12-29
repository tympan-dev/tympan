//! The TOML source format: bytes to a [`Figure`] with a span and a TOML path on every value,
//! or to the source diagnostics, class `S` ([source and kit RFC]; [diagnostics RFC]).
//!
//! The author of a figure cannot see it, so a diagnostic says what is wrong, where, and what
//! would be valid, and one run reports everything it can find. Two faults stop a run early,
//! because what follows from them would be noise: a file that is not TOML, and a file that is
//! too large.
//!
//! The input is untrusted. Its size, its number of items and its nesting are bounded before
//! anything recurses over it, and numbers are converted from their written digits, never
//! through a float.
//!
//! # Forms the RFC leaves to this crate
//!
//! * `padding` is one size, `[vertical, horizontal]` or `[top, right, bottom, left]`.
//! * `align` is one word for both axes or `[x, y]`.
//! * `gap` is one size for every gap; `column_gap` and `row_gap` are one size or a list, and
//!   override it.
//! * A port offset is signed (`n:+12`, `n:-4.5`).
//! * Lengths are multiples of 0.125, the decimals of at most three places that 1/1024ths hold.
//!
//! [source and kit RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md
//! [diagnostics RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md

mod areas;
mod boxes;
mod cells;
mod chart;
mod csv;
mod diff;
mod edges;
mod edges_block;
mod foreign;
mod inside;
mod json;
mod number;
mod pack;
mod read;
mod refs;
mod reveal;
mod rows;
mod sequence;
mod sink;
mod slots;
mod structure;
mod syntax;
mod timeline;

use tympan_model::chart::{DataFiles, NoData};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Figure, UnarrangedFigure};
use tympan_model::pack::PackFiles;
use tympan_model::span::Span;

pub use crate::diff::differences;
pub use crate::inside::Repair;
pub use crate::sequence::{MAX_NESTING, MAX_PARTICIPANTS, MAX_STEPS};
use crate::sink::Sink;
pub use crate::structure::{Written, stated_colors};

/// The largest source accepted, in bytes: 1 MiB.
pub const MAX_BYTES: usize = 1 << 20;
/// The most boxes, edges and exceptions together; the same bound holds for waypoints.
pub const MAX_ITEMS: usize = 4096;
/// The most cells in all the `areas` of a figure together.
pub const MAX_CELLS: usize = 4 * MAX_ITEMS;
/// The most containers one inside another.
pub const MAX_DEPTH: usize = 32;
/// The most diagnostics of one run; the last says how many more there were.
pub const MAX_DIAGNOSTICS: usize = 100;

/// Parses a figure file that names no data file. `file_name` is only reported back.
///
/// # Errors
///
/// The `S` diagnostics of the file, in source order, never an empty list. Their slugs are empty
/// until they are put in a report.
#[tauten::pure]
pub fn parse(file_name: &str, bytes: &[u8]) -> Result<Figure, Vec<Diagnostic>> {
    parse_with(file_name, bytes, &NoData)
}

/// Adapter that lets any [`DataFiles`] provider also serve relative local pack files (`#427`).
struct DataAsPacks<'a>(&'a dyn DataFiles);

impl PackFiles for DataAsPacks<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.read(path)
    }
}

/// Parses a figure file, reading data files and relative pack imports through `data`.
///
/// # Errors
///
/// As [`parse`].
#[tauten::pure]
pub fn parse_with(
    file_name: &str,
    bytes: &[u8],
    data: &dyn DataFiles,
) -> Result<Figure, Vec<Diagnostic>> {
    parse_with_packs(file_name, bytes, data, &DataAsPacks(data))
}

/// Parses a figure file with both data files and hermetic relative pack imports (`#427`).
///
/// # Errors
///
/// As [`parse`].
#[tauten::pure]
pub fn parse_with_packs(
    file_name: &str,
    bytes: &[u8],
    data: &dyn DataFiles,
    packs: &dyn PackFiles,
) -> Result<Figure, Vec<Diagnostic>> {
    if bytes.len() > MAX_BYTES {
        let mut sink = Sink::new(file_name, "");
        let message = format!(
            "The file is {} bytes; at most {MAX_BYTES} are accepted.",
            bytes.len()
        );
        sink.whole_file(Code::S016, message);
        return Err(sink.finish());
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let at = error.valid_up_to();
            let valid = bytes.get(..at).and_then(|b| std::str::from_utf8(b).ok());
            let mut sink = Sink::new(file_name, valid.unwrap_or_default());
            sink.error(Code::S001, None, None, Span::new(at, at), || {
                format!("The file is not UTF-8: the byte at offset {at} cannot be read.")
            });
            return Err(sink.finish());
        }
    };
    let mut sink = Sink::new(file_name, text);
    let Some(root) = syntax::read(&mut sink, text) else {
        return Err(sink.finish());
    };
    structure::figure(sink, text, &root, file_name, data, packs, &mut Vec::new())
}

/// Parses a diagram whose `areas` may be omitted or incomplete, for `tympan arrange` (`#42`).
///
/// # Errors
///
/// Source diagnostics for syntax, unknown keys, bad references, or non-diagram kinds.
#[tauten::pure]
pub fn parse_unarranged(
    file_name: &str,
    bytes: &[u8],
) -> Result<UnarrangedFigure, Vec<Diagnostic>> {
    parse_unarranged_with(file_name, bytes, &NoData)
}

/// Parses an unarranged diagram, reading data files and relative pack imports through `data`.
///
/// # Errors
///
/// As [`parse_unarranged`].
#[tauten::pure]
pub fn parse_unarranged_with(
    file_name: &str,
    bytes: &[u8],
    data: &dyn DataFiles,
) -> Result<UnarrangedFigure, Vec<Diagnostic>> {
    parse_unarranged_with_packs(file_name, bytes, data, &DataAsPacks(data))
}

/// Parses an unarranged diagram with both data files and hermetic relative pack imports (`#42`).
///
/// # Errors
///
/// As [`parse_unarranged`].
#[tauten::pure]
pub fn parse_unarranged_with_packs(
    file_name: &str,
    bytes: &[u8],
    data: &dyn DataFiles,
    packs: &dyn PackFiles,
) -> Result<UnarrangedFigure, Vec<Diagnostic>> {
    if bytes.len() > MAX_BYTES {
        let mut sink = Sink::new(file_name, "");
        let message = format!(
            "The file is {} bytes; at most {MAX_BYTES} are accepted.",
            bytes.len()
        );
        sink.whole_file(Code::S016, message);
        return Err(sink.finish());
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let at = error.valid_up_to();
            let valid = bytes.get(..at).and_then(|b| std::str::from_utf8(b).ok());
            let mut sink = Sink::new(file_name, valid.unwrap_or_default());
            sink.error(Code::S001, None, None, Span::new(at, at), || {
                format!("The file is not UTF-8: the byte at offset {at} cannot be read.")
            });
            return Err(sink.finish());
        }
    };
    let mut sink = Sink::new(file_name, text);
    let Some(root) = syntax::read(&mut sink, text) else {
        return Err(sink.finish());
    };
    structure::unarranged_figure(sink, text, &root, file_name, data, packs)
}

/// The rewrites that might answer the findings of [`parse`], including keys from other
/// diagram languages, for the caller to try. Empty for a chart.
#[tauten::pure]
#[must_use]
pub fn repairs(file_name: &str, bytes: &[u8]) -> Vec<Repair> {
    let Some(text) = std::str::from_utf8(bytes)
        .ok()
        .filter(|text| text.len() <= MAX_BYTES)
    else {
        return Vec::new();
    };
    let mut sink = Sink::new(file_name, text);
    match syntax::read(&mut sink, text) {
        Some(root) => structure::repairs(sink, text, &root, file_name),
        None => Vec::new(),
    }
}
