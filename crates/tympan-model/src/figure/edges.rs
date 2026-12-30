//! What a figure says of an edge: `[[edge]]`, its ends, ports and way around.

use std::num::NonZeroUsize;

use crate::geom::Point;
use crate::head::HeadKind;
use crate::id::Name;
use crate::span::{Located, Span};

/// Connector geometry routing style ([Editorial Kit v2.1 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RouteStyle {
    /// Strict orthogonal Manhattan route (default).
    #[default]
    Ortho,
    /// Smooth cubic Bézier curve checked by `tympan-kernel::curve`.
    Curve,
    /// Straight angled connector checked by `tympan-kernel::curve`.
    Direct,
}

/// How multiple edges sharing an endpoint merge ([Editorial Kit v2.1 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum JoinStyle {
    /// Independent routes (default).
    #[default]
    Separate,
    /// Shared orthogonal trunk stem.
    Trunk,
    /// Tangential quarter-circle whisker fan-in/fan-out sharing one stem and single head.
    Whisker,
}

/// A side of a box ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Top.
    N,
    /// Right.
    E,
    /// Bottom.
    S,
    /// Left.
    W,
}

/// A share of a side, from its left or top end: `1/3` ([source and kit RFC, "Overrides"]).
/// At most 1, with a denominator of at least 1.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fraction {
    numerator: u16,
    denominator: u16,
}

impl Fraction {
    /// The fraction, or `None` when the denominator is 0 or the value is above 1.
    #[must_use]
    pub fn new(numerator: u16, denominator: u16) -> Option<Fraction> {
        (denominator > 0 && numerator <= denominator).then_some(Fraction {
            numerator,
            denominator,
        })
    }

    /// The numerator.
    #[must_use]
    pub fn numerator(self) -> u16 {
        self.numerator
    }

    /// The denominator, at least 1.
    #[must_use]
    pub fn denominator(self) -> u16 {
        self.denominator
    }
}

/// Where on its side a port is ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortAt {
    /// `"e"`: layout chooses.
    Auto,
    /// `"e:1/3"`.
    Fraction(Fraction),
    /// `"n:+12"`: from the middle of the side, positive to the right or downwards.
    Offset(i32),
}

/// `from_port` or `to_port` ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Port {
    /// The side.
    pub side: Side,
    /// The place on it.
    pub at: PortAt,
}

/// The way around or through the grid that holds both ends of an edge ([source and kit RFC,
/// "Overrides"]). For a self-loop, the side the loop is on.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    /// Outside, above the grid.
    Above,
    /// Outside, below the grid.
    Below,
    /// Outside, to the left.
    Left,
    /// Outside, to the right.
    Right,
    /// `row:n`: the gap after row `n`, counted from 1.
    Row(NonZeroUsize),
    /// `column:n`: the gap after column `n`, counted from 1.
    Column(NonZeroUsize),
}

/// One `[[edge]]` ([source and kit RFC, "Rules of the format" and "Overrides"]). `from` equal
/// to `to` is a self-loop.
///
/// [source and kit RFC, "Rules of the format" and "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdgeDecl {
    /// The `[[edge]]` table itself; its path is `edge[n]`.
    pub span: Span,
    /// A name to report the edge by.
    pub id: Option<Located<Name>>,
    /// The box it leaves.
    pub from: Located<Name>,
    /// The box it enters.
    pub to: Located<Name>,
    /// What is said of the end at `from`.
    pub from_end: EdgeEnd,
    /// What is said of the end at `to`.
    pub to_end: EdgeEnd,
    /// Whether a row states the edge, by `->`, and not an `[[edge]]` table: every key it has is
    /// its row's.
    pub by_row: bool,
    /// The words on the line and how they are set.
    pub labels: EdgeLabels,
    /// How the line is drawn.
    pub look: EdgeLook,
    /// Which way the line goes.
    pub routing: EdgeRouting,
    /// The first frame the edge is in, as written.
    pub reveal: Option<Located<u8>>,
}

/// What an edge says of one of its ends: the row, the port and the head.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EdgeEnd {
    /// The row of the box that the edge leaves or enters, where the end names one.
    pub row: Option<Located<String>>,
    /// Where it leaves or arrives.
    pub port: Option<Located<Port>>,
    /// The head there. Absent, the edge style's at `to` and none at `from`; `None`, there is
    /// none.
    pub head: Option<Located<Option<HeadKind>>>,
}

/// The labels of an edge and how they are set.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EdgeLabels {
    /// The text; lines are separated by `\n`.
    pub main: Option<Located<String>>,
    /// A short text beside the line next to its start.
    pub from: Option<Located<String>>,
    /// The same next to its end.
    pub to: Option<Located<String>>,
    /// A kit text role for the label.
    pub role: Option<Located<Name>>,
    /// The leg of the route that carries the label, counted from 1.
    pub at: Option<Located<NonZeroUsize>>,
    /// A nudge of the label.
    pub offset: Option<Located<Point>>,
    /// Whether this edge's labels wrap automatically; overrides `[figure].wrap`.
    pub wrap: Option<Located<bool>>,
}

/// What an edge chooses of its look.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EdgeLook {
    /// A kit colour role. Absent, layout chooses.
    pub color: Option<Located<Name>>,
    /// A kit edge style.
    pub style: Option<Located<Name>>,
    /// True for quiet structural ties (`--` in `edges = '''...'''`).
    pub quiet: bool,
}

/// The way an edge's line goes.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EdgeRouting {
    /// The way around.
    pub lane: Option<Located<Lane>>,
    /// Edges of one trunk that share an end may run as one line.
    pub trunk: Option<Located<Name>>,
    /// Waypoints in scene coordinates.
    pub via: Option<Located<Vec<Point>>>,
    /// Connector geometry style (`ortho`, `curve`, `direct`).
    pub style: Option<Located<RouteStyle>>,
    /// Multi-edge join style (`separate`, `trunk`, `whisker`).
    pub join: Option<Located<JoinStyle>>,
}

impl EdgeDecl {
    /// An edge between two boxes and nothing else.
    #[must_use]
    pub fn new(span: Span, from: Located<Name>, to: Located<Name>) -> EdgeDecl {
        EdgeDecl {
            span,
            id: None,
            from,
            to,
            from_end: EdgeEnd::default(),
            to_end: EdgeEnd::default(),
            by_row: false,
            labels: EdgeLabels::default(),
            look: EdgeLook::default(),
            routing: EdgeRouting::default(),
            reveal: None,
        }
    }

    /// The row one end names: of `to` when `target`, else of `from`.
    #[must_use]
    pub fn row(&self, target: bool) -> Option<&str> {
        let end = if target { &self.to_end } else { &self.from_end };
        end.row.as_ref().map(|row| row.value.as_str())
    }

    /// The path of the entry when this edge comes from a list in `from` or `to`
    /// (`edge[0].to[1]` or `edge[0].from[1]`), or `None` for a single-end edge.
    #[must_use]
    pub fn list_entry(&self) -> Option<&str> {
        if self.to.path.ends_with(']') {
            Some(self.to.path.as_str())
        } else if self.from.path.ends_with(']') {
            Some(self.from.path.as_str())
        } else {
            None
        }
    }

    /// The path of the `[[edge]]` table that states this edge (`edge[0]`), or `None` for a
    /// row-stated edge or one built without a source path.
    #[must_use]
    pub fn table_path(&self) -> Option<&str> {
        if self.by_row {
            return None;
        }
        self.from
            .path
            .strip_suffix(".from")
            .or_else(|| self.to.path.strip_suffix(".to"))
            .filter(|p| p.starts_with("edge[") && p.ends_with(']'))
    }
}
