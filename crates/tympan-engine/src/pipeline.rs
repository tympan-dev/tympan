//! The pipeline: bytes to a report and, only when the figure passes, an artifact
//! ([architecture RFC, "Pipeline"]).
//!
//! [`run`] is pure: it takes the source and the kit's files and returns bytes. Writing them is
//! the caller's work.
//!
//! [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline

mod entry;
mod evaluate;
mod geometry;
mod judged;
mod kit;
mod mend;
mod want;
mod write;

pub use entry::{
    Before, Options, Outcome, failure, run, run_against, run_against_with, run_frames, run_with,
};
use entry::{failed, of_file, run_info};
pub(crate) use evaluate::{Run, carried_out};
use geometry::geometry;
pub(crate) use geometry::{routes, stems};
use judged::{Judged, box_sizes, candidate, judged, ran, trial, trial_in};
pub(crate) use judged::{canvas_of, unplaced};
pub use judged::{judge, judge_excusing};
use kit::{fonts_of, kit_of, offer_for_kit};
pub use mend::fix;
use mend::{Kind, Recording, earlier};
pub use want::{Bare, Want};
use want::{asked_width, page_units};
use write::{Written, narrow, output};

mod themes;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use tympan_export::{PngOptions, SvgOptions, hex_color, svg};
use tympan_kernel::{Finding, Item, Rect, Role, Scene, admit, check};
use tympan_kit::{KIT_FILE, KitFiles, resolve_with};
use tympan_model::chart::{DataFiles, NoData};
use tympan_model::diag::{
    Bounds, Code, Comparison, Diagnostic, Excused, FixOutcome, Geometry, JudgedSize, KitInfo,
    LeftOut, NoPaper, PlacedBorder, PlacedGrid, PlacedItem, PlacedRoute, Report, RunInfo,
    SequenceSummary, Severity, Shown, Size, Subject, Units,
};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, ItemTable, Name};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::span::Located;
use tympan_model::texts::TextEntry;
use tympan_text::Fonts;

use crate::allows;
use crate::apply::{self, LoopOutcome, Step};
use crate::catalogue;
use crate::changes::{self, Laid};
use crate::chart_embed;
use crate::colors;
use crate::contrast;
use crate::corners;
use crate::covered;
use crate::findings::from_findings;
use crate::fixes::{self, Ran};
use crate::frames;
use crate::keys;
use crate::kits;
use crate::legible;
use crate::markup;
use crate::math;
use crate::outlines;
use crate::plan;
use crate::raster;
use crate::report::build;
use crate::taste;
use crate::texts;
use crate::words;
use crate::wrap;

/// The version a report states.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The theme of a run that neither the caller nor the figure names one for.
const DEFAULT_THEME: &str = "light";

pub use crate::apply::{FixOptions, Fixed};
