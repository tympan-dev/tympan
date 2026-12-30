//! What is drawn beside the grid: zones, callouts and the key.

use crate::id::Name;
use crate::outline::BoxShape;
use crate::span::{Located, Span};

use super::{BoxRole, Heading, HeadingMode, Side, Surface};

/// Non-hierarchical backdrop zone (`[zone.<id>]`, Bluefish `Contain` / Bubble-Set overlay).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ZoneDecl {
    /// Zone id (`zone.<id>`).
    pub name: Located<Name>,
    /// Box ids enclosed by this backdrop zone.
    pub over: Vec<Located<Name>>,
    /// Optional shape name (e.g. `"cloud-backdrop"`).
    pub shape: Option<Located<Name>>,
    /// Surface mode (`wash` by default).
    pub surface: Option<Located<Surface>>,
    /// Colour role.
    pub color: Option<Located<Name>>,
    /// Border style (`none` by default on zones).
    pub border: Option<Located<Name>>,
    /// Optional heading label.
    pub label: Option<Located<String>>,
    /// Optional heading note.
    pub note: Option<Located<String>>,
    /// Heading placement.
    pub heading: Option<Located<Heading>>,
    /// Heading mode (`banner` by default on zones).
    pub heading_mode: Option<Located<HeadingMode>>,
    /// Optional bottom footer summary inside the zone.
    pub footer: Option<Located<String>>,
    /// Optional first reveal frame.
    pub reveal: Option<Located<u8>>,
}

/// Exterior box-anchored caption (`[callout.<id>]`, checked via `tympan_kernel::check_anchored_caption`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CalloutDecl {
    /// Callout id (`callout.<id>`).
    pub name: Located<Name>,
    /// Anchor box id.
    pub to: Located<Name>,
    /// Side of the anchor box where the callout sits.
    pub side: Located<Side>,
    /// Caption label.
    pub label: Located<String>,
    /// Optional secondary note.
    pub note: Option<Located<String>>,
    /// Optional accent/text colour role.
    pub color: Option<Located<Name>>,
    /// Optional attachment gap in sub-units (defaults to kit clearance).
    pub gap: Option<Located<i32>>,
    /// Draw a quiet leader tick from the callout to its anchor.
    pub leader: bool,
    /// Optional first reveal frame.
    pub reveal: Option<Located<u8>>,
}

/// Legend card presentation metadata (`[key]` table in Surface v2).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct KeyCard {
    /// Optional legend card title (e.g. `"Ownership boundary"`).
    pub title: Option<Located<String>>,
    /// Surface mode (`card` when placed in `areas`, `none` for bottom strip).
    pub surface: Option<Located<Surface>>,
    /// Optional explicit column count (`1` for vertical card, `2+` for compact grid).
    pub columns: Option<Located<usize>>,
    /// True when `key` is explicitly placed inside the figure's `areas`.
    pub in_grid: bool,
}

/// One `[[key]]` entry: a swatch of a colour, line style, border or shape, with its label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyDecl {
    /// The `[[key]]` table itself; its path is `key[n]`.
    pub span: Span,
    /// What the entry explains.
    pub label: Located<String>,
    /// A kit colour role or `[colors]` name.
    pub color: Option<Located<Name>>,
    /// An edge style (`"solid"`, `"dashed"`, `"dotted"`, `"thick"`, or another edge style).
    pub style: Option<Located<Name>>,
    /// A box border (`"dashed"`, `"dotted"`, `"thick"`, or another border).
    pub border: Option<Located<Name>>,
    /// A box shape (any [`BoxShape`] except [`BoxShape::Text`]).
    pub shape: Option<Located<BoxShape>>,
    /// Optional box emphasis role matched by this key swatch (`primary` / `quiet`).
    pub role: Option<Located<BoxRole>>,
    /// Optional visual surface matched by this key swatch (`card` / `tint` / `solid` / `wash`).
    pub surface: Option<Located<Surface>>,
}

/// What is drawn beside the grid.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Decor {
    /// Non-hierarchical backdrop zones (`[zone.<id>]`), in source order.
    pub zones: Vec<ZoneDecl>,
    /// Exterior box-anchored captions (`[callout.<id>]`), in source order.
    pub callouts: Vec<CalloutDecl>,
    /// The figure key entries, in source order.
    pub key: Vec<KeyDecl>,
    /// Legend card presentation metadata (`[key]`).
    pub key_card: KeyCard,
}
