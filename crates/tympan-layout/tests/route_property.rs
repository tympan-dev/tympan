//! On generated figures with containers and several edges, whatever layout draws passes
//! `check` with every edge in it, and whatever it does not draw it says.

mod grid_support;

use std::collections::BTreeMap;

use grid_support::*;
use tympan_kernel::Rule;
use tympan_layout::layout;
use tympan_model::diag::Code;
use tympan_model::figure::{Area, BoxDecl, Container, EdgeDecl, Figure, FigureParts, Grid};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{ArrowHead, Kit, KitParts};
use tympan_model::span::Span;

/// A small deterministic generator (SplitMix64).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn units(&mut self, from: i32, to: i32) -> i32 {
        let span = u64::try_from(to - from + 1).expect("a range");
        (from + i32::try_from(self.below(span)).expect("small")) * U
    }

    fn pick(&mut self, n: usize) -> usize {
        usize::try_from(self.below(u64::try_from(n).expect("small"))).expect("small")
    }
}

struct Build {
    rng: Rng,
    boxes: Vec<BoxDecl>,
}

impl Build {
    fn grid(&mut self, depth: u32) -> Grid {
        let (columns, rows) = (1 + self.rng.pick(3), 1 + self.rng.pick(3));
        let mut cells = vec![vec![".".to_owned(); columns]; rows];
        let mut first = true;
        for row in 0..rows {
            for column in 0..columns {
                if cells[row][column] != "." || (!first && self.rng.chance(25)) {
                    continue;
                }
                let id = format!("b{}", self.boxes.len());
                cells[row][column].clone_from(&id);
                if column + 1 < columns && cells[row][column + 1] == "." && self.rng.chance(12) {
                    cells[row][column + 1].clone_from(&id);
                } else if row + 1 < rows && self.rng.chance(12) {
                    cells[row + 1][column].clone_from(&id);
                }
                first = false;
                let mut decl = leaf(
                    &id,
                    ["a", "abcdef", "ab\ncd", "abcdefghijkl"][self.rng.pick(4)],
                );
                if self.rng.chance(20) {
                    decl.note = Some(at("note".to_owned(), "note"));
                }
                if self.rng.chance(10) {
                    decl.geometry.min_height = Some(at(self.rng.units(40, 120), "min_height"));
                }
                let index = self.boxes.len();
                self.boxes.push(decl);
                if depth > 0 && self.boxes.len() < 14 && self.rng.chance(20) {
                    let grid = self.grid(depth - 1);
                    self.boxes[index].inside.container = Some(Container {
                        grid,
                        heading: None,
                    });
                }
            }
        }
        let rows: Vec<String> = cells.iter().map(|row| row.join(" ")).collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        grid(&rows)
    }
}

/// The kit's distances, varied around the built-in ones.
fn a_kit(rng: &mut Rng) -> Kit {
    let mut kit: KitParts = kit_parts();
    kit.edges.default.stroke = rng.units(1, 3);
    kit.edges.default.corner = rng.units(0, 10);
    kit.edges.default.head = rng.chance(85).then(|| ArrowHead {
        length: rng.units(4, 14),
        width: rng.units(4, 12),
    });
    kit.boxes.plain.radius = rng.units(0, 10);
    kit.spacing.column_gap = rng.units(8, 56);
    kit.spacing.row_gap = rng.units(8, 48);
    kit.spacing.clearance = rng.units(0, 12);
    kit.spacing.lane_pitch = rng.units(4, 20);
    Kit::new(kit).expect("a kit")
}

/// The grid each box is in, by name, and its area there.
fn places(figure: &Figure) -> BTreeMap<Name, (Option<Name>, Area)> {
    let mut places = BTreeMap::new();
    let grids = std::iter::once((None, &figure.grid)).chain(figure.boxes.iter().filter_map(|b| {
        Some((
            Some(b.name.value.clone()),
            &b.inside.container.as_ref()?.grid,
        ))
    }));
    for (container, grid) in grids {
        for area in grid.areas.value.areas() {
            places.insert(area.name.clone(), (container.clone(), area.clone()));
        }
    }
    places
}

/// Whether the boxes are neighbours with the gap between them open: no box of the grid lies
/// across it anywhere between the two.
fn open(areas: &[&Area], a: &Area, b: &Area) -> bool {
    let gap = |columns: bool| {
        let span = |x: &Area| {
            if columns {
                (x.column, x.column + x.columns, x.row, x.row + x.rows)
            } else {
                (x.row, x.row + x.rows, x.column, x.column + x.columns)
            }
        };
        let (a, b) = (span(a), span(b));
        let at = if a.1 == b.0 {
            b.0
        } else if b.1 == a.0 {
            a.0
        } else {
            return false;
        };
        // The tracks the turning leg passes from the one box to the other.
        let (from, to) = (a.3.min(b.3), a.2.max(b.2));
        !areas.iter().any(|x| {
            let x = span(x);
            x.0 < at && at < x.1 && x.2 < to && from < x.3
        })
    };
    gap(true) || gap(false)
}

/// Whether nothing lies between the box and the given side of the container that is in the
/// outer grid, at every level on the way out: the box's line to the gap is clear.
fn bare(
    figure: &Figure,
    places: &BTreeMap<Name, (Option<Name>, Area)>,
    from: &Name,
    to: &Name,
    right: bool,
) -> bool {
    let mut name = from.clone();
    while name != *to {
        let (grid, a) = &places[&name];
        let beyond = places.values().any(|(g, x)| {
            g == grid
                && x.row < a.row + a.rows
                && a.row < x.row + x.rows
                && if right {
                    x.column >= a.column + a.columns
                } else {
                    x.column + x.columns <= a.column
                }
        });
        if beyond {
            return false;
        }
        name = figure
            .parent_of(&name)
            .expect("inside the outer box")
            .clone();
    }
    true
}

/// Edges whose ends are neighbours: in one grid, or (with `across`) as the containers that
/// hold them in the nearest common grid are.
fn routable(figure: &Figure, across: bool, facing: bool) -> Vec<(Name, Name)> {
    let places = places(figure);
    let chain = |name: &Name| -> Vec<Name> {
        std::iter::successors(Some(name), |n| figure.parent_of(n))
            .cloned()
            .collect()
    };
    let mut found = Vec::new();
    for a in places.keys() {
        for b in places.keys() {
            let (ca, cb) = (chain(a), chain(b));
            if a == b || ca.contains(b) || cb.contains(a) {
                continue;
            }
            let pair = ca.iter().find_map(|x| {
                let other = cb.iter().find(|y| places[x].0 == places[*y].0)?;
                Some((x, other))
            });
            let Some((x, y)) = pair else { continue };
            let same = x == a && y == b;
            let grid: Vec<&Area> = places
                .values()
                .filter(|(c, _)| *c == places[x].0)
                .map(|(_, area)| area)
                .collect();
            let (u, v) = (&places[x].1, &places[y].1);
            // In neighbouring columns, with each end bare on the side that faces the other.
            let clear = || {
                let right = v.column == u.column + u.columns;
                (right || u.column == v.column + v.columns)
                    && bare(figure, &places, a, x, right)
                    && bare(figure, &places, b, y, !right)
            };
            if same != across && open(&grid, u, v) && (!facing || clear()) {
                found.push((a.clone(), b.clone()));
            }
        }
    }
    found
}

fn a_figure(seed: u64, across: bool, facing: bool, edges: usize) -> Option<(FigureParts, Kit)> {
    let mut build = Build {
        rng: Rng(seed),
        boxes: Vec::new(),
    };
    let kit = a_kit(&mut build.rng);
    let made = build.grid(if across { 2 } else { 1 });
    let mut parts = parts(&["b0"], build.boxes);
    parts.grid = made;
    let mut pairs = routable(&figure(parts.clone()), across, facing);
    if pairs.is_empty() {
        return None;
    }
    let count = 1 + build.rng.pick(edges);
    for _ in 0..count.min(pairs.len()) {
        let (a, b) = pairs.swap_remove(build.rng.pick(pairs.len()));
        let mut edge = EdgeDecl::new(Span::new(0, 0), at(a, "from"), at(b, "to"));
        let text = ["a", "a label", "two\nlines", "a rather long label"][build.rng.pick(4)];
        edge.labels.main = Some(at(text.to_owned(), "label"));
        parts.edges.push(edge);
    }
    Some((parts, kit))
}

/// Lays out every figure; returns how many there were, how many were given up, and the edges
/// in all of them and lost. Figures drawn but with a label in the way of something are few.
fn run(seeds: u64, across: bool, facing: bool, edges: usize) -> (u32, u32, usize, usize) {
    let (mut figures, mut given_up, mut all, mut lost) = (0, 0, 0, 0);
    let mut crowded = 0;
    for seed in 0..seeds {
        let Some((parts, kit)) = a_figure(seed, across, facing, edges) else {
            continue;
        };
        figures += 1;
        all += parts.edges.len();
        let wanted = parts.edges.len();
        let figure = figure(parts);
        let result = layout(&figure, &kit, &Fake);
        assert_eq!(result, layout(&figure, &kit, &Fake), "seed {seed}");
        match result {
            Ok(placed) => {
                // Only a label may be left without a clear place, and `check` says so.
                let found = findings(&placed);
                assert!(
                    found.iter().all(|f| matches!(
                        f.rule,
                        Rule::LabelCollision
                            | Rule::EdgeOverLabel
                            | Rule::OutsideCanvas
                            | Rule::LabelOverflow
                    )),
                    "seed {seed}: {found:?}"
                );
                crowded += u32::from(!found.is_empty());
                let labels = placed
                    .items()
                    .iter()
                    .filter(|r| matches!(r, ItemRef::EdgeLabel(_)))
                    .count();
                assert_eq!(labels, wanted, "seed {seed}: a label is gone");
                assert_eq!(placed.scene().edges.len(), wanted, "seed {seed}");
                for n in 0..wanted {
                    let drawn = placed.items().iter().any(|r| *r == ItemRef::Edge(n));
                    assert!(drawn, "seed {seed}: edge {n} is gone");
                }
                for op in &placed.drawing().ops {
                    for item in op.items() {
                        assert!(item < placed.items().len(), "seed {seed}");
                    }
                }
            }
            Err(found) => {
                given_up += 1;
                lost += found.len();
                assert!(
                    found.iter().all(|d| d.code() == Code::G012),
                    "seed {seed}: {found:?}"
                );
            }
        }
    }
    println!("{crowded} of {figures} figures with a label in the way");
    assert!(crowded * 20 < figures, "{crowded} of {figures}");
    (figures, given_up, all, lost)
}

#[test]
fn neighbours_in_one_grid_are_nearly_always_routed() {
    let (figures, given_up, edges, lost) = run(1_500, false, false, 6);
    println!("one grid: {given_up} of {figures} figures given up, {lost} of {edges} edges");
    assert!(
        figures > 800 && lost * 100 < edges,
        "{figures} {lost} {edges}"
    );
}

#[test]
fn boxes_in_neighbouring_containers_are_drawn_or_said() {
    let (figures, given_up, edges, lost) = run(1_500, true, false, 3);
    println!(
        "across containers: {given_up} of {figures} figures given up, {lost} of {edges} edges"
    );
    assert!(figures > 200, "{figures}");
}

#[test]
fn bare_boxes_in_neighbouring_containers_are_mostly_routed() {
    let (figures, given_up, edges, lost) = run(1_500, true, true, 3);
    println!(
        "facing containers: {given_up} of {figures} figures given up, {lost} of {edges} edges"
    );
    assert!(
        figures > 100 && lost * 10 < edges,
        "{figures} {lost} {edges}"
    );
}
