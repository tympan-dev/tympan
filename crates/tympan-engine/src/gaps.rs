//! W003: two spaces in one run of boxes that differ a little, so that they look meant to be
//! equal and are not ([diagnostics RFC, "Diagnostic codes"]). Given only when pinning the
//! grid's gap was tried and makes them equal.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes

use tympan_kernel::Rect;
use tympan_model::diag::{Code, Diagnostic, Fix, Size};
use tympan_model::figure::{Figure, Grid};
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;

use crate::findings::number;
use crate::fixes::assign;
use crate::pipeline::canvas_of;
use crate::taste::Tries;

/// The least difference an eye catches, in sub-units.
const SEEN: i32 = 6 * 1024;

/// Three boxes side by side (or one under another) and the two spaces between them.
struct Uneven {
    names: [Name; 3],
    spaces: [i32; 2],
}

fn rect_of(placed: &Placed, name: &Name) -> Option<Rect> {
    let is = |item: &&ItemRef| matches!(item, ItemRef::Box(n) if n == name);
    let at = placed.items().iter().position(|item| is(&item))?;
    placed.scene().items.get(at).map(|item| item.rect)
}

/// The two spaces of three boxes in a run: along x, or along y when `down`.
fn spaces(rects: [Rect; 3], down: bool) -> [i32; 2] {
    let [a, b, c] = rects;
    if down {
        [b.y0.saturating_sub(a.y1), c.y0.saturating_sub(b.y1)]
    } else {
        [b.x0.saturating_sub(a.x1), c.x0.saturating_sub(b.x1)]
    }
}

fn a_little(spaces: [i32; 2]) -> bool {
    let [a, b] = spaces;
    let apart = a.saturating_sub(b).saturating_abs();
    apart >= SEEN && apart <= a.min(b) >> 2
}

/// The runs of three boxes of `grid` whose spaces differ a little.
fn uneven(figure: &Figure, grid: &Grid, placed: &Placed, down: bool) -> Vec<Uneven> {
    let boxes: Vec<(Name, Rect)> = grid
        .areas
        .value
        .areas()
        .iter()
        .filter_map(|area| Some((area.name.clone(), rect_of(placed, &area.name)?)))
        .collect();
    // The middle across the run, and where the box starts along it.
    let key = |r: &Rect| {
        if down {
            (i32::midpoint(r.x0, r.x1), r.y0)
        } else {
            (i32::midpoint(r.y0, r.y1), r.x0)
        }
    };
    let mut ordered: Vec<&(Name, Rect)> = boxes.iter().collect();
    ordered.sort_by_key(|(_, r)| key(r));
    let joined = |a: &Name, b: &Name| {
        figure.edges.iter().any(|e| {
            let (from, to) = (&e.from.value, &e.to.value);
            (from == a && to == b) || (from == b && to == a)
        })
    };
    let labelled = |a: &Name, b: &Name| {
        figure.edges.iter().any(|e| {
            let (from, to) = (&e.from.value, &e.to.value);
            let said = e.labels.main.is_some() || e.labels.from.is_some() || e.labels.to.is_some();
            said && ((from == a && to == b) || (from == b && to == a))
        })
    };
    ordered
        .windows(3)
        .filter_map(|run| {
            let [a, b, c] = run else {
                return None;
            };
            let line = key(&a.1).0;
            let level = key(&b.1).0 == line && key(&c.1).0 == line;
            // Nothing else of the grid reaches into either space.
            let clear = boxes.iter().all(|(name, r)| {
                let (lo, hi) = if down { (r.x0, r.x1) } else { (r.y0, r.y1) };
                let (from, to) = if down { (r.y0, r.y1) } else { (r.x0, r.x1) };
                let start = if down { a.1.y0 } else { a.1.x0 };
                let end = if down { c.1.y1 } else { c.1.x1 };
                [a, b, c].iter().any(|p| p.0 == *name)
                    || line < lo
                    || line > hi
                    || to <= start
                    || from >= end
            });
            let gaps = spaces([a.1, b.1, c.1], down);
            // A label in a space is a reason for its size that a reader sees.
            let alike = joined(&a.0, &b.0) == joined(&b.0, &c.0)
                && !labelled(&a.0, &b.0)
                && !labelled(&b.0, &c.0);
            (level && clear && alike && a_little(gaps)).then(|| Uneven {
                names: [a.0.clone(), b.0.clone(), c.0.clone()],
                spaces: gaps,
            })
        })
        .collect()
}

/// W003 for each grid whose gaps the author left to Tympan.
pub(crate) fn findings(figure: &Figure, placed: &Placed, tries: &mut Tries<'_>) -> Vec<Diagnostic> {
    let mut grids: Vec<(Option<&Name>, &Grid)> = vec![(None, &figure.grid)];
    grids.extend(figure.boxes.iter().filter_map(|b| {
        let container = b.inside.container.as_ref()?;
        Some((Some(&b.name.value), &container.grid))
    }));
    let mut found = Vec::new();
    for (container, grid) in grids {
        for down in [false, true] {
            let gaps = Gaps {
                container,
                grid,
                down,
            };
            gaps.findings(figure, placed, tries, &mut found);
        }
    }
    found
}

/// The gaps of one grid along one way.
struct Gaps<'a> {
    container: Option<&'a Name>,
    grid: &'a Grid,
    down: bool,
}

impl Gaps<'_> {
    fn findings(
        &self,
        figure: &Figure,
        placed: &Placed,
        tries: &mut Tries<'_>,
        found: &mut Vec<Diagnostic>,
    ) {
        let &Gaps {
            container,
            grid,
            down,
        } = self;
        let (key, stated) = if down {
            ("row_gap", &grid.row_gaps)
        } else {
            ("column_gap", &grid.column_gaps)
        };
        if stated.is_some() {
            return;
        }
        let runs = uneven(figure, grid, placed, down);
        if runs.is_empty() {
            return;
        }
        let sizes = placed
            .grids()
            .iter()
            .find(|g| g.container.as_ref() == container);
        let tracks = sizes.map(|g| if down { &g.row_gaps } else { &g.column_gaps });
        let Some(widest) = tracks.and_then(|t| t.iter().copied().max()) else {
            return;
        };
        let value = number(widest);
        let table = container.map_or("figure".to_owned(), |c| format!("box.{}", c.as_str()));
        let path = format!("{table}.{key}");
        let after_line = grid.areas.span.end();
        let Some(edit) = assign(tries.source, &path, None, after_line, value.clone()) else {
            return;
        };
        let edits = vec![edit];
        let Some(after) = tries.run(&edits) else {
            return;
        };
        // The first run is the one said; after a run that an exception excuses, the next.
        for run in runs {
            let rects = run.names.clone().map(|n| rect_of(&after, &n));
            let [Some(a), Some(b), Some(c)] = rects else {
                break;
            };
            let [first, second] = spaces([a, b, c], down);
            let (old, new): (Size, Size) = (canvas_of(placed), canvas_of(&after));
            // At most a tenth larger.
            let larger = |was: i32, is: i32| is > was.saturating_add(was.saturating_div(10));
            if first.saturating_sub(second).saturating_abs() >= SEEN
                || larger(old.width.0, new.width.0)
                || larger(old.height.0, new.height.0)
            {
                break;
            }
            let [x, y, z] = run.names.each_ref().map(Name::as_str);
            let [one, two] = run.spaces.map(number);
            let mut diagnostic = Diagnostic::new(
                Code::W003,
                format!(
                    "The spaces from '{x}' to '{y}' to '{z}' are {one} and {two} units: set \
                     {path} = {value} to make them equal."
                ),
            );
            for name in &run.names {
                if let Some(decl) = figure.box_named(name) {
                    let item = ItemRef::Box(name.clone());
                    let id = figure.report_id(&item);
                    diagnostic
                        .subjects
                        .push(figure.subject(Some(&item), &id, decl.label.span));
                }
            }
            diagnostic.fixes.push(Fix::tried(
                format!("Set {path} = {value}"),
                edits.clone(),
                0,
                Some(new),
            ));
            let excused = figure.accepting(&diagnostic).is_some();
            found.push(diagnostic);
            if !excused {
                break;
            }
        }
    }
}
