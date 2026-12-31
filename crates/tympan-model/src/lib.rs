//! The contracts between the stages of the pipeline ([architecture RFC, "Pipeline" and
//! "Crates"]).
//!
//! Every type that crosses a stage boundary is here, so that `source`, `kit`, `text`, `layout`,
//! `export` and `engine` can be built against one another without depending on one another:
//!
//! ```text
//! TOML --source--> figure::Figure --+
//! kit  --kit-----> kit::Kit --------+--layout--> placed::Placed --export--> bytes
//! text --text----> text::Run -------+             |
//!                                                 +--kernel check--> diag::Report
//! ```
//!
//! # Units
//!
//! Lengths are `i32` **sub-units**, 1024 to a scene unit ([kernel RFC, "Numbers"]), with x to
//! the right and y downwards; the canvas starts at the origin. The exceptions are named where
//! they occur: glyph positions and outlines are in font units (y upwards, as fonts have it),
//! and a drawing snapped for a raster counts 1024 to a device pixel.
//!
//! # Invariants
//!
//! Where it is cheap, a type cannot hold a wrong value: it is built by a constructor that
//! checks, and its fields are private afterwards ([`id::Name`], [`diag::Code`],
//! [`figure::Areas`], [`figure::Figure`], [`kit::Kit`], [`placed::Placed`], [`diag::Report`]).
//!
//! [architecture RFC, "Pipeline" and "Crates"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#design-and-boundaries
//! [kernel RFC, "Numbers"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#numbers

pub mod border;
pub mod breaks;
pub mod chart;
pub mod chrome;
pub mod cloud;
pub mod color_clamp;
pub mod contrast;
pub mod diag;
mod diag_fix;
pub mod drawing;
pub mod figure;
pub mod geom;
pub mod head;
pub mod id;
pub mod kit;
pub mod near;
pub mod outline;
pub mod pack;
pub mod path;
pub mod placed;
pub mod plan;
pub mod refined;
pub mod scale;
pub mod sequence;
pub mod shape_pack;
pub mod span;
pub mod table;
pub mod text;
pub mod texts;
pub mod timeline;
