//! The parts of a figure that are about the file as a whole and not about one of its things.

use std::collections::BTreeMap;

use crate::id::Name;
use crate::pack::{ImportSpec, ShapeTemplate};
use crate::span::{LineIndex, Located};

use super::{EdgeColor, FlowDir, StatedColor, Target};

/// The file a figure was read from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceFile {
    /// The file name as reported.
    pub name: String,
    /// The source's lines, so that any stage can point into it.
    pub lines: LineIndex,
}

/// A figure's title, subtitle and description.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Header {
    /// Drawn at the top and given to the SVG.
    pub title: Option<Located<String>>,
    /// Quiet narrative thesis line drawn directly beneath `title`.
    pub subtitle: Option<Located<String>>,
    /// The description given to the SVG.
    pub alt: Option<Located<String>>,
}

/// What a figure chooses of its look.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct FigureStyle {
    /// The kit, by name or directory; the built-in one when absent.
    pub kit: Option<Located<String>>,
    /// The kit theme.
    pub theme: Option<Located<String>>,
    /// What colour an edge takes when it states no `color`.
    pub edge_color: Option<Located<EdgeColor>>,
    /// The figure's own colours, `[colors]`, in source order.
    pub colors: Vec<StatedColor>,
}

/// The switches of `[figure]` that steer layout and text.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Settings {
    /// The declared print size.
    pub target: Option<Target>,
    /// Text between dollar signs is math ([math RFC]).
    ///
    /// [math RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md
    pub math: bool,
    /// Whether labels wrap automatically at the kit's `wrap_width`; absent, `true`.
    pub wrap: Option<Located<bool>>,
    /// Primary reading direction hint (`right` or `down`) for `tympan arrange` (`#42`).
    pub flow: Option<Located<FlowDir>>,
}

/// The imports of a figure, resolved.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Imports {
    /// Hermetic imported pack specs (`[figure].imports`).
    pub specs: Vec<ImportSpec>,
    /// Resolved custom parametric shapes from kits or imported packs.
    pub shapes: BTreeMap<Name, ShapeTemplate>,
    /// Transitive SHA-256 digest of all imported packs (empty when no packs were imported).
    pub digest: String,
}
