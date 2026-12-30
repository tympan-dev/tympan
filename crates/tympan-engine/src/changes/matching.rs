//! Which thing of the earlier version is which of the later one, and where each was.

use super::*;

/// Which edge of the earlier version each edge of the later one is: by `id`; then by `from`,
/// `to` and label; then by `from` and `to`; alike ones in their order.
pub(super) fn matched(old: &Figure, new: &Figure) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = vec![None; new.edges.len()];
    let mut free: BTreeSet<usize> = (0..old.edges.len()).collect();
    for round in 0..3 {
        // The earlier edges still free, by what this round compares, in their order.
        let mut by: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, edge) in old.edges.iter().enumerate().rev() {
            if free.contains(&i)
                && let Some(key) = key(round, edge)
            {
                by.entry(key).or_default().push(i);
            }
        }
        for (edge, slot) in new.edges.iter().zip(&mut found) {
            if slot.is_none()
                && let Some(i) = key(round, edge).and_then(|k| by.get_mut(&k)?.pop())
            {
                free.remove(&i);
                *slot = Some(i);
            }
        }
    }
    found
}

pub(super) fn key(round: u8, edge: &tympan_model::figure::EdgeDecl) -> Option<String> {
    let end = |name: &Name, row: Option<&str>| {
        row.map_or_else(|| name.to_string(), |row| format!("{name}.{row}"))
    };
    let ends = format!(
        "{}>{}",
        end(&edge.from.value, edge.row(false)),
        end(&edge.to.value, edge.row(true))
    );
    match round {
        0 => edge.id.as_ref().map(|id| id.value.to_string()),
        1 => Some(format!(
            "{ends}>{:?}",
            edge.labels.main.as_ref().map(|l| &l.value)
        )),
        _ => Some(ends),
    }
}

/// Which step of the later version each step of the earlier one is: the one with its id, which
/// follows from its ends and its words.
pub(super) fn matched_steps(old: &Figure, new: &Figure) -> BTreeMap<usize, usize> {
    let (Some(was), Some(is)) = (old.sequence(), new.sequence()) else {
        return BTreeMap::new();
    };
    let by: BTreeMap<String, usize> = is
        .steps
        .iter()
        .enumerate()
        .map(|(j, step)| (step.id.to_string(), j))
        .collect();
    was.steps
        .iter()
        .enumerate()
        .filter_map(|(i, step)| Some((i, *by.get(&step.id.to_string())?)))
        .collect()
}

/// Something with a rectangle. An edge is named by its index in the later version, or in the
/// earlier one when it is gone.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Thing {
    Item(ItemRef),
    Gone(ItemRef),
}

/// The rectangles of the boxes and of every text, in the order layout placed them.
pub(super) fn rects(placed: &Placed, named: impl Fn(&ItemRef) -> Thing) -> Vec<(Thing, Rect)> {
    let mut order: Vec<(Thing, Rect)> = Vec::new();
    let mut at: BTreeMap<Thing, usize> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if matches!(what, ItemRef::Edge(_) | ItemRef::EdgeMark(_)) {
            continue;
        }
        // The area of a sequence is as large as what is in it.
        if chart::counted_apart(what) || matches!(what, ItemRef::Sequence) {
            continue;
        }
        let thing = named(what);
        let r = item.rect;
        match at.get(&thing).and_then(|&i| order.get_mut(i)) {
            // A text of several lines is one thing.
            Some((_, all)) => {
                all.x0 = all.x0.min(r.x0);
                all.y0 = all.y0.min(r.y0);
                all.x1 = all.x1.max(r.x1);
                all.y1 = all.y1.max(r.y1);
            }
            None => {
                at.insert(thing.clone(), order.len());
                order.push((thing, r));
            }
        }
    }
    order
}

/// The pairs of edges that cross.
pub(crate) fn crossed(placed: &Placed) -> BTreeSet<(usize, usize)> {
    let mut scene = placed.scene().clone();
    scene.allows.clear();
    let Ok(admitted) = admit(scene) else {
        return BTreeSet::new();
    };
    let edge = |e: usize| {
        let first = admitted.scene().edges.get(e)?.first;
        let &ItemRef::Edge(n) = placed.items().get(first)? else {
            return None;
        };
        Some(n)
    };
    crossings(&admitted)
        .into_iter()
        .filter_map(|(a, b)| Some((edge(a)?, edge(b)?)))
        .collect()
}

/// Where each box stands in the pictures of the grids: its container and its cells.
pub(super) fn cells(figure: &Figure) -> BTreeMap<Name, (Option<Name>, [usize; 4])> {
    let mut found = BTreeMap::new();
    let mut grid = |of: Option<&Name>, grid: &Grid| {
        for area in grid.areas.value.areas() {
            let cells = [area.column, area.row, area.columns, area.rows];
            found.insert(area.name.clone(), (of.cloned(), cells));
        }
    };
    grid(None, &figure.grid);
    for decl in &figure.boxes {
        if let Some(container) = &decl.inside.container {
            grid(Some(&decl.name.value), &container.grid);
        }
    }
    found
}
