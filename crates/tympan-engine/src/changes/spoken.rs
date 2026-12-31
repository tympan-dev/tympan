//! What the source changes speak of.

use super::*;

/// What the source changes speak of.
pub(super) struct Spoken {
    pub(super) boxes: BTreeSet<Name>,
    /// By index in the later version.
    pub(super) edges: BTreeSet<usize>,
    /// The steps of the later version that the earlier one has not.
    pub(super) steps: BTreeSet<usize>,
    /// Key entries touched by the source changes.
    pub(super) keys: BTreeSet<usize>,
    pub(super) title: bool,
    pub(super) subtitle: bool,
    pub(super) key_card: bool,
}

impl Spoken {
    pub(super) fn new(
        old: &Figure,
        new: &Figure,
        pairs: &[Option<usize>],
        source: &[SourceChange],
    ) -> Spoken {
        let touched = |path: &str| {
            source.iter().any(|c| {
                c.path
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('.'))
            })
        };
        let was = cells(old);
        let is = cells(new);
        let boxes = is
            .iter()
            .filter(|(name, at)| {
                was.get(*name) != Some(*at)
                    || touched(&format!("box.{name}"))
                    || touched(&format!("chart.{name}"))
            })
            .map(|(name, _)| name.clone())
            .collect();
        let moved_edges: BTreeSet<&str> = source
            .iter()
            .filter(|c| c.op == tympan_model::diag::ChangeOp::Move)
            .map(|c| c.path.as_str())
            .collect();
        let table_touched = |table: &str| {
            source.iter().any(|c| {
                c.path
                    .strip_prefix(table)
                    .and_then(|rest| rest.strip_prefix('.'))
                    .is_some_and(|key| !key.starts_with("to[") && !key.starts_with("from["))
            })
        };
        let edges = pairs
            .iter()
            .enumerate()
            .filter(|(j, was)| {
                let path = new.edge_path(*j);
                let by_table = new
                    .edges
                    .get(*j)
                    .and_then(tympan_model::figure::EdgeDecl::table_path)
                    .is_some_and(table_touched);
                was.is_none() || touched(&path) || by_table || moved_edges.contains(path.as_str())
            })
            .map(|(j, _)| j)
            .collect();
        let kept: BTreeSet<usize> = matched_steps(old, new).into_values().collect();
        let steps = new.sequence().map_or(0, |s| s.steps.len());
        let keys = (0..new.decor.key.len())
            .filter(|&k| {
                let path = format!("key[{k}]");
                source.iter().any(|c| {
                    c.path == path
                        || c.path
                            .strip_prefix(&path)
                            .is_some_and(|rest| rest.starts_with('.'))
                })
            })
            .collect();
        Spoken {
            steps: (0..steps).filter(|j| !kept.contains(j)).collect(),
            keys,
            boxes,
            edges,
            title: source.iter().any(|c| c.path == "figure.title"),
            subtitle: source.iter().any(|c| c.path == "figure.subtitle"),
            key_card: source.iter().any(|c| c.path.starts_with("key.")),
        }
    }

    pub(super) fn of(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Figure(FigurePart::Title) => self.title,
            ItemRef::Figure(FigurePart::Subtitle) => self.subtitle,
            ItemRef::Figure(FigurePart::KeyCard | FigurePart::KeyTitle) => self.key_card,
            ItemRef::Box(name)
            | ItemRef::BoxLabel(name)
            | ItemRef::BoxNote(name)
            | ItemRef::Row(name, ..) => self.boxes.contains(name),
            ItemRef::Chart(name, _) => self.boxes.contains(name),
            ItemRef::Edge(n)
            | ItemRef::EdgeLabel(n)
            | ItemRef::EndLabel(n, _)
            | ItemRef::EdgeMark(n) => self.edges.contains(n),
            ItemRef::Step(n) => self.steps.contains(n),
            ItemRef::Key(n, _) => self.keys.contains(n),
            ItemRef::Sequence => false,
        }
    }
}
