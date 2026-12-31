//! Where things were put, as `check --geometry` states it.

use super::*;

/// The drawn line stops under its arrowheads, but an author reasons about where the edge leaves
/// and arrives: the borders of the boxes, which is where the route's first and last segment items
/// end.
pub(super) fn reach_the_border(points: &mut [[Units; 2]], first: usize, items: &[Item]) {
    let Some(last) = points.len().checked_sub(2) else {
        return;
    };
    let leg = |number: usize| {
        let item = items.get(first.saturating_add(number))?;
        (item.role == Role::Segment).then_some(item.rect)
    };
    if let ([.., next, end], Some(leg)) = (&mut *points, leg(last)) {
        stretch(end, *next, leg);
    }
    if let ([end, next, ..], Some(leg)) = (points, leg(0)) {
        stretch(end, *next, leg);
    }
}

/// Moves the end of a line, away from the point before it, to where its leg ends.
pub(super) fn stretch(end: &mut [Units; 2], next: [Units; 2], leg: Rect) {
    let (axis, low, high) = if next[1].0 == end[1].0 {
        (0, leg.x0, leg.x1)
    } else {
        (1, leg.y0, leg.y1)
    };
    if let (Some(&Units(start)), Some(end)) = (next.get(axis), end.get_mut(axis)) {
        *end = Units(if end.0 >= start { high } else { low });
    }
}

/// For every edge that runs as one line with others, the first of those edges in the file.
pub(crate) fn stems(placed: &Placed) -> BTreeMap<usize, usize> {
    let mut sharing: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for edge in &placed.scene().edges {
        let what = placed.items().get(edge.first);
        if let (Some(trunk), Some(&ItemRef::Edge(number))) = (edge.trunk, what) {
            sharing.entry(trunk).or_default().push(number);
        }
    }
    let mut stems = BTreeMap::new();
    for numbers in sharing.into_values() {
        if let (Some(&first), true) = (numbers.iter().min(), numbers.len() > 1) {
            stems.extend(numbers.into_iter().map(|number| (number, first)));
        }
    }
    stems
}

/// The border of item `item` as it is drawn: `None` where it is no box, or one that names none.
pub(super) fn border(
    figure: &Figure,
    placed: &Placed,
    what: &ItemRef,
    item: usize,
) -> Option<PlacedBorder> {
    let ItemRef::Box(name) = what else {
        return None;
    };
    figure.box_named(name)?.look.border.as_ref()?;
    let mut own = placed.drawing().ops.iter().filter(|op| op.item == item);
    own.find_map(|op| match &op.kind {
        OpKind::Rect { stroke, dash, .. } | OpKind::Outline { stroke, dash, .. } => {
            Some(PlacedBorder {
                stroke: Units((*stroke)?.width),
                dash: dash.as_ref().map(|b| [Units(b.dash.on), Units(b.dash.off)]),
            })
        }
        OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    })
}

/// Every item and route of a placed figure, by the ids an author knows.
pub(super) fn geometry(figure: &Figure, placed: &Placed) -> Geometry {
    let items = placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .enumerate()
        .map(|(n, (item, what))| PlacedItem {
            id: match (what, item.role) {
                (ItemRef::Box(_), Role::Label) => format!("{}.symbol", figure.report_id(what)),
                _ => figure.report_id(what),
            },
            role: match item.role {
                Role::Box => "box",
                Role::Label => "label",
                Role::Segment => "segment",
                Role::Mark => "mark",
                Role::Curve => "curve",
            },
            rect: Bounds::from(item.rect),
            slot: (item.role == Role::Label).then(|| Bounds::from(item.slot)),
            border: border(figure, placed, what, n).filter(|_| item.role == Role::Box),
        })
        .collect();
    let stems = stems(placed);
    let routes = routes(placed)
        .into_iter()
        .map(|(edge, points)| PlacedRoute {
            id: figure.report_id(&ItemRef::Edge(edge)),
            points,
            stem: stems
                .get(&edge)
                .map(|&first| figure.report_id(&ItemRef::Edge(first))),
        })
        .collect();
    let sizes = |list: &[i32]| list.iter().map(|&size| Units(size)).collect();
    let grids = placed
        .grids()
        .iter()
        .map(|grid| PlacedGrid {
            id: grid
                .container
                .as_ref()
                .map(|name| figure.report_id(&ItemRef::Box(name.clone()))),
            columns: sizes(&grid.columns),
            column_gaps: sizes(&grid.column_gaps),
            rows: sizes(&grid.rows),
            row_gaps: sizes(&grid.row_gaps),
        })
        .collect();
    Geometry {
        items,
        routes,
        grids,
    }
}

/// Each edge's corners, from the border it leaves to the border it reaches.
pub(crate) fn routes(placed: &Placed) -> Vec<(usize, Vec<[Units; 2]>)> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| {
            let OpKind::Route { points, .. } = &op.kind else {
                return None;
            };
            let &ItemRef::Edge(edge) = placed.items().get(op.item)? else {
                return None;
            };
            let mut points: Vec<_> = points.iter().map(|p| [Units(p.x), Units(p.y)]).collect();
            reach_the_border(&mut points, op.item, &placed.scene().items);
            Some((edge, points))
        })
        .collect()
}
