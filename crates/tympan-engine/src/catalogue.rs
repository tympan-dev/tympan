//! The catalogue of diagnostic codes, `diagnostics.toml`, embedded when the engine is built
//! ([diagnostics RFC, "The report"]).
//!
//! The file is a narrow form of TOML, read here without a TOML parser: a `[CODE]` header, then
//! `key = "value"` lines whose values hold no quote and no backslash. A test refuses any other
//! line.
//!
//! [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1

use tympan_model::diag::Code;

/// The text of `diagnostics.toml`.
pub const CATALOGUE: &str = include_str!("../../../diagnostics.toml");

/// The value of `key` in the table of `code`.
fn value(code: &str, key: &str) -> Option<&'static str> {
    CATALOGUE
        .lines()
        .skip_while(|line| table_of(line) != Some(code))
        .skip(1)
        .take_while(|line| table_of(line).is_none())
        .find_map(|line| {
            line.strip_prefix(key)?
                .strip_prefix(" = \"")?
                .strip_suffix('"')
        })
}

/// The code a header line opens the table of.
fn table_of(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.strip_suffix(']')
}

/// What `tympan explain CODE` prints: what the code means and how it is normally resolved.
/// `None` for a code the catalogue does not list.
#[must_use]
pub fn explain(code: &str) -> Option<&'static str> {
    value(code, "description")
}

/// The readable name of a code, or `unlisted` for one the catalogue does not have.
#[must_use]
pub fn slug(code: Code) -> &'static str {
    value(&code.to_string(), "slug").unwrap_or("unlisted")
}

/// The release in which a promoted warning began blocking, or `None` when it does not block.
#[must_use]
pub fn promoted(code: Code) -> Option<&'static str> {
    value(&code.to_string(), "promoted")
}
