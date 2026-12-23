//! Identifiers: names from the source, references to drawn things, and the table that leads
//! from a kernel item index back to the figure.

use std::fmt;

/// A name matching `[a-z][a-z0-9_-]*` ([source and kit RFC, "Rules of the format"]): a box id,
/// an edge id, a trunk, or a kit role.
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Name(String);

impl Name {
    /// The name, or `None` when the text does not match the pattern.
    #[must_use]
    pub fn new(text: &str) -> Option<Name> {
        let mut bytes = text.bytes();
        let first = bytes.next()?;
        let rest = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
        (first.is_ascii_lowercase() && bytes.all(rest)).then(|| Name(text.to_owned()))
    }

    /// The text of the name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a kernel item, or a subject of a diagnostic or exception, stands for
/// ([diagnostics RFC, "The report"]; [source and kit RFC, "Declared exceptions"]).
///
/// Edges are numbered from 0 in source order. `Display` gives the form used in reports and in
/// `[[allow]]`: `badge`, `badge.label`, `badge.note`, `edge[3]`, `edge[3].label`,
/// `edge[3].mark`, `figure.title`. An edge with an id is reported by its id instead.
///
/// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
/// [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ItemRef {
    /// The figure's title, a label owned by no box.
    Figure,
    /// A box or container.
    Box(Name),
    /// A box's label; for a container, its heading.
    BoxLabel(Name),
    /// A box's note, the quieter second line.
    BoxNote(Name),
    /// An edge's route: every segment and every bend of it.
    Edge(usize),
    /// An edge's label.
    EdgeLabel(usize),
    /// An arrowhead or other mark an edge paints.
    EdgeMark(usize),
}

impl fmt::Display for ItemRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ItemRef::Figure => f.write_str("figure.title"),
            ItemRef::Box(name) => write!(f, "{name}"),
            ItemRef::BoxLabel(name) => write!(f, "{name}.label"),
            ItemRef::BoxNote(name) => write!(f, "{name}.note"),
            ItemRef::Edge(n) => write!(f, "edge[{n}]"),
            ItemRef::EdgeLabel(n) => write!(f, "edge[{n}].label"),
            ItemRef::EdgeMark(n) => write!(f, "edge[{n}].mark"),
        }
    }
}

/// For each kernel item, by its index in `Scene::items`, what it stands for
/// ([architecture RFC, "Pipeline"]). Several items may stand for one thing: a route has one
/// segment item per leg and one mark item per bend.
///
/// [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ItemTable {
    refs: Vec<ItemRef>,
}

impl ItemTable {
    /// Records the next item and returns its index.
    pub fn push(&mut self, item: ItemRef) -> usize {
        self.refs.push(item);
        self.refs.len().saturating_sub(1)
    }

    /// What item `index` stands for.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&ItemRef> {
        self.refs.get(index)
    }

    /// The number of items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.refs.len()
    }

    /// Whether there is no item.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.refs.is_empty()
    }

    /// The references in item order.
    pub fn iter(&self) -> impl Iterator<Item = &ItemRef> {
        self.refs.iter()
    }
}
