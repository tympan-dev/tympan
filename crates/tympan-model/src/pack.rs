//! Hermetic packs: reusable `[preset.*]`, static `[component.*]` subgraphs and declarative
//! parametric `[shape.<name>]` templates ([shape libraries RFC]).
//!
//! Stage crates never touch the filesystem (`tauten.v2.toml`). The CLI reads relative local pack
//! files through [`PackFiles`] and passes them to `tympan-source` and `tympan-kit`.
//!
//! [shape libraries RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-29-shape-libraries-and-hermetic-imports.md

use std::collections::BTreeMap;

use crate::geom::Insets;
use crate::id::Name;
use crate::span::Located;

/// Source of imported pack files beside a figure (zero I/O in stage crates).
pub trait PackFiles {
    /// Reads the relative pack path (normalized forward slashes), returning `None` if absent.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

/// No external pack files are available (built-in packs such as `"editorial"` still resolve).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPacks;

impl PackFiles for NoPacks {
    fn read(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

/// One entry in `[figure].imports`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportSpec {
    /// Relative path (e.g. `"../packs/editorial.toml"`) or built-in pack name (`"editorial"`).
    pub path: Located<String>,
    /// Optional SHA-256 hex pin (`sha256:...` or 64 hex chars).
    pub sha256: Option<Located<String>>,
}

/// How a declarative [`ShapeTemplate`] sizes itself around its content slot.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ShapeSizing {
    /// Axis-aligned / slanted polygon with fixed corner/edge insets and optional slant (sub-units).
    NineSlice {
        /// Content padding insets inside `[0, W] x [0, H]`.
        insets: Insets,
        /// Optional horizontal slant or fold length in sub-units.
        slant: i32,
    },
    /// Normalized `[0..1000]` contour scaled proportionally to `[0..W] x [0..H]`.
    Proportional {
        /// Safe inner slot fraction in permille `[x0, y0, x1, y1]` (0..=1000).
        slot_permille: [i32; 4],
        /// Optional `[min_aspect_permille, max_aspect_permille]` (e.g. `[1300, 3200]`).
        aspect_permille: Option<[i32; 2]>,
    },
    /// Extruded top/bottom cap shape (e.g. cylinder, ribbon, folded header).
    Extruded {
        /// Content padding insets.
        insets: Insets,
        /// Cap height in sub-units.
        cap: i32,
    },
}

/// Declared port attachment rule for one side of a [`ShapeTemplate`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ShapePortRule {
    /// Full flat side (`[0, W]` or `[0, H]`).
    All,
    /// Single midpoint (`W/2` or `H/2`).
    Mid,
    /// Range `[from, to]` in scene units, optionally inset from the far edge (`from_end`).
    Span {
        /// Start offset from near corner (sub-units).
        start: i32,
        /// Inset from far corner (sub-units).
        end_inset: i32,
    },
    /// Slanted east/west edge of a parallelogram (`slant` inset).
    SlantEast,
    /// Slanted west edge of a parallelogram (`slant` inset).
    SlantWest,
}

/// Port rules on the four sides of a [`ShapeTemplate`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShapePorts {
    /// Top side.
    pub n: ShapePortRule,
    /// Right side.
    pub e: ShapePortRule,
    /// Bottom side.
    pub s: ShapePortRule,
    /// Left side.
    pub w: ShapePortRule,
}

impl Default for ShapePorts {
    fn default() -> Self {
        Self {
            n: ShapePortRule::All,
            e: ShapePortRule::All,
            s: ShapePortRule::All,
            w: ShapePortRule::All,
        }
    }
}

/// One declarative `[shape.<name>]` definition from a kit or imported pack.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShapeTemplate {
    /// Shape name (`parallelogram`, `folded-note`, `cloud-backdrop`, ...).
    pub name: Name,
    /// Sizing mode and safe content slot specification.
    pub sizing: ShapeSizing,
    /// Outline SVG path template (using `{W}`, `{H}`, `{W - N}`, `{H - N}` or normalized 0..1000).
    pub path: String,
    /// Optional interior detail stroke path (e.g. folded-corner crease, browser title bar).
    pub detail: Option<String>,
    /// True when `path` is in normalized `[0..1000]` coordinates (`contour_1000`).
    pub normalized_1000: bool,
    /// Valid port spans on each side.
    pub ports: ShapePorts,
}

/// One resolved `[preset.<name>]` attribute bundle (shallow-merged onto boxes/zones/edges).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PresetDecl {
    /// Raw TOML key/value entries (strings, numbers, booleans) merged when absent on the target.
    pub entries: BTreeMap<String, PresetValue>,
}

/// Scalar value stored in a [`PresetDecl`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PresetValue {
    /// String value.
    String(String),
    /// Integer value.
    Int(i64),
    /// Boolean value.
    Bool(bool),
}

/// Static, loop-free `[component.<name>]` container fragment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ComponentDecl {
    /// Parameter names substituted via `{param}` in labels/notes/colors.
    pub params: Vec<String>,
    /// Inner `areas` grid string.
    pub areas: String,
    /// Child box templates (`child_id -> PresetDecl`).
    pub boxes: BTreeMap<String, PresetDecl>,
    /// Optional internal `edges` string (using child ids).
    pub edges: Option<String>,
}

/// A parsed hermetic pack file (`pack = 1`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Pack {
    /// Declarative parametric shapes (`[shape.<name>]`).
    pub shapes: BTreeMap<Name, ShapeTemplate>,
    /// Reusable attribute bundles (`[preset.<name>]`).
    pub presets: BTreeMap<Name, PresetDecl>,
    /// Static subgraph fragments (`[component.<name>]`).
    pub components: BTreeMap<Name, ComponentDecl>,
    /// Hex SHA-256 digest of the pack bytes (for `md check` staleness).
    pub digest: String,
}
