//! Reading rules: measured first, blocking by promotion ([reading rules RFC]).
//!
//! One file to a rule, called from [`crate::taste::warnings`]. Each rule is a pure, deterministic
//! function of [`Figure`], [`Kit`] and [`Placed`] in integers, with no float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

mod against_flow;
mod crowded_side;
mod duplicate_edge;
mod duplicate_label;
mod empty_quarter;
mod fork_off_middle;
mod full_gap;
mod hollow_box;
mod isolated_box;
mod label_sides;
mod long_way_round;
mod many_hues;
mod more_bends;
mod parted_pair;
mod ragged_siblings;
mod through_stranger;
mod turns_away;
mod uneven_track_widths;

use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;

use crate::taste::Tries;

/// Every reading-rule finding on a placed figure.
pub(crate) fn findings(
    figure: &Figure,
    kit: &Kit,
    placed: &Placed,
    tries: &mut Tries<'_>,
) -> Vec<Diagnostic> {
    let mut found = duplicate_edge::findings(figure, placed, tries);
    found.extend(duplicate_label::findings(figure));
    found.extend(isolated_box::findings(figure));
    found.extend(crowded_side::findings(figure, placed));
    found.extend(more_bends::findings(figure, placed, tries));
    found.extend(long_way_round::findings(figure, placed, tries));
    found.extend(turns_away::findings(figure, placed));
    found.extend(through_stranger::findings(figure, placed));
    found.extend(parted_pair::findings(figure, placed));
    found.extend(ragged_siblings::findings(figure, placed));
    found.extend(hollow_box::findings(figure, kit, placed));
    found.extend(fork_off_middle::findings(figure, placed));
    found.extend(label_sides::findings(figure, placed));
    found.extend(full_gap::findings(figure, placed));
    found.extend(empty_quarter::findings(figure, placed));
    found.extend(uneven_track_widths::findings(figure, placed));
    found.extend(many_hues::findings(figure, kit));
    found.extend(against_flow::findings(figure, placed));
    found
}
