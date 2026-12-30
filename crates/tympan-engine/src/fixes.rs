//! Tried fixes and causes ([diagnostics RFC, "Tried fixes"]).
//!
//! Everything here is one operation: replace some bytes of the figure's source, run the whole
//! pipeline on the new text and compare the errors. Nothing is offered that was not run
//! (hard rule 8), and what is offered is the very bytes that were run.
//!
//! - **Cause.** For each override that bears on an error, the figure is run without it. The
//!   errors that are then gone, with nothing new, follow from that override. They are one
//!   group: the most basic of them carries the fixes and the others name it as their `cause`.
//! - **Fixes.** A fix removes every error of its group and adds none. The override's value is
//!   corrected first, by the smallest step that works; removing it comes after. Where no
//!   override is at fault, an edge may be given a lane or another leg for its label.
//!
//! A fix never removes a box or an edge, never changes a text a reader sees and never adds an
//! `[[allow]]`. At most [`MAX_RUNS`] candidate figures are run for one report, and fewer for a
//! large figure ([`budget`]). Runs also stop once they have taken as much routing work as one
//! figure may ([`ROUTING_LIMIT`]), the first run included: a figure that is slow to route is not
//! run again and again. There is no clock: the same figure gets the same report.
//!
//! [diagnostics RFC, "Tried fixes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#tried-fixes

mod chart;
mod edits;
mod grouped;
mod knobs;
mod offer;
mod search;
mod stated;
mod trial;
mod wrapping;

use chart::{both_sizes, broken, enlarge, from_zero, lie_down};
pub use chart::{offer_left_out, offer_unix_time};
use edits::widen;
pub(crate) use edits::{assign, edge_end, unassign};
use grouped::{Group, basic, grouped, name_cause, unbundled};
use knobs::{Kind, Knob, Owner, about, bears, centred, knobs};
pub use offer::offer_timeline;
use offer::suggested;
pub(crate) use offer::{Broken, First, offer};
use search::{Found, additions, ceiling, corrected, offered, removal, title};
pub(crate) use stated::offer_math;
use stated::suggestions;
pub use stated::{offer_for_source, offer_named, offer_repairs, theme_subject};
pub(crate) use trial::{Key, key};
use trial::{Outcome, Trial, errors, subject_key};
pub use trial::{Pipeline, Ran, apply};
use wrapping::{Sizes, fixes_of};
pub(crate) use wrapping::{offer_wrapped, too_small};

use std::collections::{BTreeMap, BTreeSet};

use tympan_layout::ROUTING_LIMIT;
use tympan_model::chart::{Chart, Kind as ChartKind};
use tympan_model::diag::{Class, Code, Diagnostic, Edit, EditOp, Fix, Severity, Size, Subject};
use tympan_model::figure::{Figure, Grid, Lane, Port, PortAt, Side, TrackSpec};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, Name};
use tympan_model::span::{LineIndex, Located, Span};
use tympan_model::timeline::Timeline;

use crate::findings::number;
use crate::math::Repair;
use crate::pipeline::unplaced;
use crate::wrap;

/// The most candidate figures run for one report.
pub const MAX_RUNS: usize = 64;
/// Boxes and edges times runs that a report may spend: a large figure takes longer to run.
const WORK: usize = 4_000;
/// The fewest runs a large figure gets.
const FEWEST_RUNS: usize = 10;
/// The most spent on finding which override an error follows from.
const MAX_CAUSE_RUNS: usize = 12;
/// The most spent on the fixes of one group.
const MAX_GROUP_RUNS: usize = 24;
/// The most fixes offered for one diagnostic.
const MAX_OFFERED: usize = 2;
/// Sizes and gaps are not searched beyond this many units.
const FAR: i64 = 20_000;

/// The candidate runs a report of this figure may spend.
#[must_use]
pub fn budget(figure: &Figure) -> usize {
    let items = figure.boxes.len().saturating_add(figure.edges.len());
    WORK.checked_div(items)
        .unwrap_or(MAX_RUNS)
        .clamp(FEWEST_RUNS, MAX_RUNS)
}
