//! Export: the drawing to SVG ([export RFC]). PNG, with per-size pixel snapping, comes later.
//!
//! The crate does no I/O: it takes a [`tympan_model::drawing::Drawing`] and returns bytes.
//!
//! [export RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md

mod decimal;
mod svg;

pub use decimal::decimal;
pub use svg::{SvgError, SvgOptions, svg};
