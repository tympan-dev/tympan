//! The knobs of a figure: what a search may turn to cure a group of errors, and which of them
//! bear on a given one.

use super::*;

/// An override the figure states.
#[derive(Clone)]
pub(super) struct Knob {
    pub(super) path: String,
    pub(super) span: Span,
    pub(super) owner: Owner,
    pub(super) kind: Kind,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Owner {
    Grid(Option<Name>),
    Box(Name),
    Edge(usize),
}

/// In the order in which one is preferred to another that explains the same errors.
#[derive(Clone)]
pub(super) enum Kind {
    /// `offset` of a box or `label_offset` of an edge, in sub-units.
    Nudge(Point),
    /// A fixed or least width (`x`) or height.
    Size {
        x: bool,
        value: i32,
    },
    Track(i32),
    Gap(i32),
    Padding,
    Port(Port),
    Lane(Lane),
    Via(Vec<Point>),
    LabelAt(usize),
    /// `align` or `heading`.
    Place,
}

impl Kind {
    pub(super) fn preference(&self) -> u8 {
        match self {
            Kind::Nudge(_) => 0,
            Kind::Size { .. } => 1,
            Kind::Track(_) | Kind::Gap(_) => 2,
            Kind::Padding => 3,
            Kind::Port(_) => 4,
            Kind::Lane(_) => 5,
            Kind::LabelAt(_) => 6,
            Kind::Via(_) => 7,
            Kind::Place => 8,
        }
    }
}

pub(super) fn knob<T>(
    out: &mut Vec<Knob>,
    value: Option<&Located<T>>,
    owner: &Owner,
    kind: impl Fn(&T) -> Kind,
) {
    if let Some(value) = value {
        out.push(Knob {
            path: value.path.clone(),
            span: value.span,
            owner: owner.clone(),
            kind: kind(&value.value),
        });
    }
}

pub(super) fn grid_knobs(out: &mut Vec<Knob>, grid: &Grid, name: Option<&Name>) {
    let owner = Owner::Grid(name.cloned());
    let lists = [
        (&grid.columns, false),
        (&grid.rows, false),
        (&grid.column_gaps, true),
        (&grid.row_gaps, true),
    ];
    for (list, gap) in lists {
        for entry in list.iter().flatten() {
            let TrackSpec::Fixed(size) = entry.value else {
                continue;
            };
            // A scalar `gap` stands in every entry: it is one override.
            if out.iter().any(|k| k.span == entry.span) {
                continue;
            }
            let of = |_: &TrackSpec| {
                if gap {
                    Kind::Gap(size)
                } else {
                    Kind::Track(size)
                }
            };
            knob(out, Some(entry), &owner, of);
        }
    }
    knob(out, grid.padding.as_ref(), &owner, |_| Kind::Padding);
}

/// Every override of the figure, in source order.
pub(super) fn knobs(figure: &Figure) -> Vec<Knob> {
    let mut out = Vec::new();
    grid_knobs(&mut out, &figure.grid, None);
    for decl in &figure.boxes {
        let owner = Owner::Box(decl.name.value.clone());
        let sizes = [
            (&decl.geometry.width, true),
            (&decl.geometry.height, false),
            (&decl.geometry.min_width, true),
            (&decl.geometry.min_height, false),
        ];
        for (size, x) in sizes {
            knob(&mut out, size.as_ref(), &owner, |&value| Kind::Size {
                x,
                value,
            });
        }
        knob(&mut out, decl.geometry.offset.as_ref(), &owner, |&p| {
            Kind::Nudge(p)
        });
        knob(&mut out, decl.geometry.align.as_ref(), &owner, |_| {
            Kind::Place
        });
        if let Some(container) = &decl.inside.container {
            grid_knobs(&mut out, &container.grid, Some(&decl.name.value));
            knob(&mut out, container.heading.as_ref(), &owner, |_| {
                Kind::Place
            });
        }
    }
    for (n, edge) in figure.edges.iter().enumerate() {
        let owner = Owner::Edge(n);
        let push_once = |out: &mut Vec<Knob>, span: Span| out.iter().all(|k| k.span != span);
        if let Some(p) = edge.from_end.port.as_ref()
            && push_once(&mut out, p.span)
        {
            knob(&mut out, Some(p), &owner, |&p| Kind::Port(p));
        }
        if let Some(p) = edge.to_end.port.as_ref()
            && push_once(&mut out, p.span)
        {
            knob(&mut out, Some(p), &owner, |&p| Kind::Port(p));
        }
        if let Some(l) = edge.routing.lane.as_ref()
            && push_once(&mut out, l.span)
        {
            knob(&mut out, Some(l), &owner, |&l| Kind::Lane(l));
        }
        if let Some(via) = edge.routing.via.as_ref()
            && push_once(&mut out, via.span)
        {
            knob(&mut out, Some(via), &owner, |v| Kind::Via(v.clone()));
        }
        if let Some(label_at) = edge.labels.at.as_ref()
            && push_once(&mut out, label_at.span)
        {
            knob(&mut out, Some(label_at), &owner, |n| Kind::LabelAt(n.get()));
        }
        if let Some(label_offset) = edge.labels.offset.as_ref()
            && push_once(&mut out, label_offset.span)
        {
            knob(&mut out, Some(label_offset), &owner, |&p| Kind::Nudge(p));
        }
    }
    out.sort_by_key(|k| k.span);
    out
}

/// Adds the numbers of the edges that the table or list entry of `path` states.
fn edges_at(figure: &Figure, path: &str, edges: &mut BTreeSet<usize>) {
    let Some((table_num, after)) = path
        .strip_prefix("edge[")
        .and_then(|rest| rest.split_once(']'))
    else {
        return;
    };
    let table = format!("edge[{table_num}]");
    let listed = after.starts_with(".to[") || after.starts_with(".from[");
    let states = |edge: &tympan_model::figure::EdgeDecl| {
        if listed {
            edge.list_entry() == Some(path)
        } else {
            edge.table_path() == Some(table.as_str())
        }
    };
    let mut matched = false;
    for (i, edge) in figure.edges.iter().enumerate() {
        if states(edge) {
            edges.insert(i);
            matched = true;
        }
    }
    if !matched && let Ok(n) = table_num.parse::<usize>() {
        edges.insert(n);
    }
}

/// The boxes and edges a diagnostic is about, by its subjects' paths.
pub(super) fn about<'a>(
    figure: &Figure,
    diagnostic: &'a Diagnostic,
) -> (BTreeSet<&'a str>, BTreeSet<usize>) {
    let (mut boxes, mut edges) = (BTreeSet::new(), BTreeSet::new());
    for path in diagnostic.subjects.iter().filter_map(|s| s.path.as_deref()) {
        if let Some(rest) = path.strip_prefix("box.") {
            boxes.insert(rest.split('.').next().unwrap_or(rest));
        }
        edges_at(figure, path, &mut edges);
    }
    (boxes, edges)
}

/// How likely `knob` is to bear on `diagnostic`: 3 it is named, 2 it is on what the diagnostic
/// is about, 1 it is a grid's, 0 neither.
pub(super) fn bears(figure: &Figure, knob: &Knob, diagnostic: &Diagnostic) -> u8 {
    let named = diagnostic.subjects.iter().any(|s| {
        s.path.as_deref() == Some(&knob.path) || s.location.is_some_and(|l| l.span() == knob.span)
    });
    if named {
        return 3;
    }
    let (boxes, edges) = about(figure, diagnostic);
    let ends = |n: usize, name: &Name| {
        figure
            .edges
            .get(n)
            .is_some_and(|e| &e.from.value == name || &e.to.value == name)
    };
    let on = match &knob.owner {
        Owner::Grid(_) => return 1,
        Owner::Box(name) => boxes.contains(name.as_str()) || edges.iter().any(|&n| ends(n, name)),
        Owner::Edge(n) => {
            edges.contains(n)
                || figure
                    .edges
                    .get(*n)
                    .and_then(tympan_model::figure::EdgeDecl::table_path)
                    .is_some_and(|table| {
                        edges.iter().any(|&m| {
                            figure
                                .edges
                                .get(m)
                                .and_then(tympan_model::figure::EdgeDecl::table_path)
                                == Some(table)
                        })
                    })
        }
    };
    if on { 2 } else { 0 }
}

/// G017's fix: the port of the end that misses its outline is put at the middle of a side, the
/// side it is on first, and offered if that run has the error gone and nothing new.
pub(super) fn centred(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    work: u64,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: budget(figure),
        most: budget(figure),
        work,
        stopped: false,
        uncovering: false,
    };
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::G017) {
        // The subject is the edge's `from` or `to`, whichever end misses.
        let Some((n, end)) = diagnostic.subjects.iter().find_map(|s| {
            let path = s.path.as_deref()?;
            figure.edges.iter().enumerate().find_map(|(i, edge)| {
                if edge.from.path == path {
                    Some((i, "from"))
                } else if edge.to.path == path {
                    Some((i, "to"))
                } else {
                    None
                }
            })
        }) else {
            continue;
        };
        let Some(edge) = figure.edges.get(n) else {
            continue;
        };
        let Some(table) = edge.table_path() else {
            continue;
        };
        let port = if end == "from" {
            edge.from_end.port.as_ref()
        } else {
            edge.to_end.port.as_ref()
        };
        let path = format!("{table}.{end}_port");
        let last = edge_end(source, edge);
        // The side the message names, then the others.
        let mut values: Vec<String> = diagnostic
            .message
            .split('"')
            .nth(1)
            .map(|v| format!("\"{v}\""))
            .into_iter()
            .collect();
        for side in ["n", "e", "s", "w"] {
            let value = format!("\"{side}:1/2\"");
            if !values.contains(&value) {
                values.push(value);
            }
        }
        let target = [key(diagnostic)];
        for value in values {
            if diagnostic.fixes.len() >= MAX_OFFERED {
                break;
            }
            let edit = match port {
                Some(port) => Some(trial.set(&path, port.span, value)),
                None => trial.add(&path, last, value),
            };
            let Some(edit) = edit else {
                continue;
            };
            let edits = vec![edit];
            if let Some(outcome) = trial.solved(&edits, &target) {
                let name = title(&edits);
                diagnostic
                    .fixes
                    .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
            }
        }
    }
}
