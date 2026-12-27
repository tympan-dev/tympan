//! Reading rules: measured first, blocking by promotion ([reading rules RFC]).
//!
//! One file to a rule, called from [`crate::taste::warnings`]. Each rule is a pure, deterministic
//! function of [`Figure`] (and [`Placed`] for geometric rules) in integers, with no float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

mod crowded_side;
mod duplicate_edge;
mod duplicate_label;
mod isolated_box;

use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::placed::Placed;

use crate::taste::Tries;

/// Every reading-rule finding on a placed figure.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let mut found = duplicate_edge::findings(figure, placed, tries);
    found.extend(duplicate_label::findings(figure));
    found.extend(isolated_box::findings(figure));
    found.extend(crowded_side::findings(figure, placed));
    found
}
