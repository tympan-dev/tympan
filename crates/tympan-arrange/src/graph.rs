//! Container hierarchy extraction, Network-Simplex tight layering, and Barycenter/Median
//! crossing minimization ([arrange RFC], #42).

mod hierarchy;
mod layers;

use tympan_model::figure::{Areas, RankHint};
use tympan_model::id::Name;

use crate::score::SiblingEdge;
pub(crate) use hierarchy::extract_hierarchy;
pub(crate) use layers::layer_and_order;

/// One container (or the top-level figure when `owner == None`) to be arranged.
#[derive(Clone, Debug)]
pub(crate) struct ContainerProblem {
    /// `None` for `[figure]`, `Some(name)` for `[box.<name>]`.
    pub owner: Option<Name>,
    /// Direct child box ids in deterministic source order.
    pub children: Vec<Name>,
    /// Rank hints aligned with `children`.
    pub ranks: Vec<Option<RankHint>>,
    /// Sibling edges lifted into this container's children.
    pub edges: Vec<SiblingEdge>,
    /// Zone membership groups (indices of `children` that share a `[zone.*]`).
    pub zone_groups: Vec<Vec<usize>>,
    /// Existing `areas` if this container already stated one.
    pub prior: Option<Areas>,
}
