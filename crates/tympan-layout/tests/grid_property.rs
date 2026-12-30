//! With nothing fixed, a placed figure always passes `check`, whatever is in it.

mod grid_support;

use grid_support::*;
use tympan_kernel::{Rect, Role};
use tympan_layout::{Demand, arrange, layout};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{BoxDecl, Container, FigureParts, Grid, Heading};
use tympan_model::geom::Insets;
use tympan_model::kit::{Kit, KitParts};

/// A small deterministic generator (SplitMix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    /// Sub-units from 0 to `units`, often not whole.
    fn length(&mut self, units: i32) -> i32 {
        let max = u64::try_from(units * U).expect("positive");
        match self.below(4) {
            0 => 0,
            1 => i32::try_from(self.below(max + 1)).expect("small"),
            _ => i32::try_from(self.below(max / 1024 + 1)).expect("small") * U,
        }
    }

    fn insets(&mut self, units: i32) -> Insets {
        Insets {
            top: self.length(units),
            right: self.length(units),
            bottom: self.length(units),
            left: self.length(units),
        }
    }

    fn text(&mut self, lines: u64, longest: u64) -> String {
        const LETTERS: [char; 8] = ['a', 'b', ' ', 'j', 'f', 'Â', 'q', 'm'];
        let lines = 1 + self.below(lines);
        let mut text = String::new();
        for line in 0..lines {
            if line > 0 {
                text.push('\n');
            }
            for _ in 0..self.below(longest) {
                text.push(LETTERS[usize::try_from(self.below(8)).expect("small")]);
            }
        }
        text
    }
}

struct Build {
    rng: Rng,
    boxes: Vec<BoxDecl>,
}

impl Build {
    /// A grid of random rectangles, some cells left empty, and its boxes. `deep` asks the
    /// first box to be a container until no depth is left.
    fn grid(&mut self, depth: u32, deep: bool) -> Grid {
        let (columns, rows) = (1 + self.rng.below(4), 1 + self.rng.below(3));
        let size = |n: u64| usize::try_from(n).expect("small");
        let (columns, rows) = (size(columns), size(rows));
        let mut cells = vec![vec![".".to_owned(); columns]; rows];
        let mut taken = vec![vec![false; columns]; rows];
        let mut first = true;
        for row in 0..rows {
            for column in 0..columns {
                if taken[row][column] || (!first && self.rng.chance(15)) {
                    continue;
                }
                let mut wide = 1;
                while column + wide < columns && !taken[row][column + wide] && self.rng.chance(30) {
                    wide += 1;
                }
                let mut high = 1;
                while row + high < rows
                    && (column..column + wide).all(|c| !taken[row + high][c])
                    && self.rng.chance(25)
                {
                    high += 1;
                }
                let id = format!("b{}", self.boxes.len());
                for r in row..row + high {
                    for c in column..column + wide {
                        taken[r][c] = true;
                        cells[r][c].clone_from(&id);
                    }
                }
                self.decl(&id, depth, deep && first);
                first = false;
            }
        }
        let rows: Vec<String> = cells.iter().map(|row| row.join(" ")).collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let mut made = grid(&rows);
        if self.rng.chance(20) {
            made.padding = Some(at(self.rng.insets(24), "padding"));
        }
        made
    }

    fn decl(&mut self, id: &str, depth: u32, forced: bool) {
        let mut decl = leaf(id, &self.rng.text(3, 14));
        if self.rng.chance(35) {
            decl.note = Some(at(self.rng.text(2, 24), "note"));
        }
        if self.rng.chance(20) {
            decl.look.symbol = Some(at(name("store"), "symbol"));
        }
        if self.rng.chance(30) {
            decl.look.color = Some(at(name("blue"), "color"));
        }
        if self.rng.chance(10) {
            decl.geometry.min_width = Some(at(self.rng.length(200), "min_width"));
        }
        if self.rng.chance(10) {
            decl.geometry.min_height = Some(at(self.rng.length(150), "min_height"));
        }
        let index = self.boxes.len();
        self.boxes.push(decl);
        let small = self.boxes.len() < 40;
        if depth > 0 && (forced || (small && self.rng.chance(25))) {
            let grid = self.grid(depth - 1, forced);
            let heading = [
                Heading::Nw,
                Heading::N,
                Heading::Ne,
                Heading::Sw,
                Heading::S,
                Heading::Se,
            ][usize::try_from(self.rng.below(6)).expect("small")];
            self.boxes[index].inside.container = Some(Container {
                grid,
                heading: Some(at(heading, "heading")),
            });
        }
    }
}

fn a_kit(rng: &mut Rng) -> Kit {
    let mut kit: KitParts = kit_parts();
    for style in [&mut kit.boxes.plain, &mut kit.boxes.container] {
        style.padding = rng.insets(20);
        style.stroke = rng.length(3);
        style.heading_gap = rng.length(12);
    }
    for style in [
        &mut kit.typography.text.title,
        &mut kit.typography.text.label,
        &mut kit.typography.text.note,
        &mut kit.typography.text.group,
    ] {
        // Sometimes tighter than the font's ascent and descent.
        style.line_height = style.size / 2 + rng.length(24);
        if rng.chance(20) {
            style.tracking = rng.length(2) - U;
        }
    }
    kit.spacing.column_gap = rng.length(48);
    kit.spacing.row_gap = rng.length(48);
    kit.spacing.clearance = rng.length(20);
    kit.spacing.margin = rng.insets(30);
    kit.spacing.title_gap = rng.length(24);
    Kit::new(kit).expect("a kit")
}

fn a_figure(seed: u64) -> (FigureParts, Kit) {
    let mut build = Build {
        rng: Rng(seed),
        boxes: Vec::new(),
    };
    let kit = a_kit(&mut build.rng);
    let deep = build.rng.chance(40);
    let made = build.grid(3, deep);
    let mut figure = parts(&["b0"], build.boxes);
    figure.grid = made;
    if build.rng.chance(50) {
        figure.header.title = Some(at(build.rng.text(2, 90), "figure.title"));
    }
    (figure, kit)
}

fn inside(outer: Rect, inner: Rect) -> bool {
    tympan_kernel::geom::contains(outer, inner)
}

fn depth_of(parts: &FigureParts) -> usize {
    let figure = figure(parts.clone());
    figure
        .boxes
        .iter()
        .map(|b| std::iter::successors(Some(&b.name.value), |n| figure.parent_of(n)).count())
        .max()
        .unwrap_or(0)
}

#[test]
fn what_fixes_nothing_passes_the_check() {
    let (mut deepest, mut spans) = (0, 0);
    for seed in 0..1_500 {
        let (parts, kit) = a_figure(seed);
        deepest = deepest.max(depth_of(&parts));
        spans += parts
            .grid
            .areas
            .value
            .areas()
            .iter()
            .filter(|a| a.columns > 1 || a.rows > 1)
            .count();
        let lines: usize = parts
            .boxes
            .iter()
            .flat_map(|b| std::iter::once(&b.label).chain(b.note.as_ref()))
            .chain(parts.header.title.as_ref())
            .flat_map(|text| text.value.split('\n'))
            .filter(|line| !line.trim().is_empty())
            .count();
        let figure = figure(parts);
        let placed =
            layout(&figure, &kit, &Fake).unwrap_or_else(|found| panic!("seed {seed}: {found:?}"));
        assert_eq!(findings(&placed), [], "seed {seed}");

        let scene = placed.scene();
        for item in scene.items.iter().filter(|i| i.role == Role::Box) {
            let r = item.rect;
            assert!(
                [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v % U == 0),
                "{seed}"
            );
        }
        assert_eq!((scene.canvas.x1 % U, scene.canvas.y1 % U), (0, 0));

        // Every line is drawn, and inside the item that answers for it.
        let mut drawn = 0;
        for op in &placed.drawing().ops {
            let holder = scene.items[op.item].rect;
            match &op.kind {
                OpKind::Glyphs { line, origin, .. } => {
                    drawn += 1;
                    let ink = Rect {
                        x0: origin.x + line.ink.x0,
                        y0: origin.y + line.ink.y0,
                        x1: origin.x + line.ink.x1,
                        y1: origin.y + line.ink.y1,
                    };
                    assert!(inside(holder, ink), "seed {seed}");
                }
                OpKind::Rect { rect, .. } => assert_eq!(*rect, holder),
                OpKind::Symbol { origin, .. } => {
                    let painted = Rect {
                        x0: origin.x - 16 * U,
                        y0: origin.y - 16 * U,
                        x1: origin.x + 16 * U,
                        y1: origin.y + 16 * U,
                    };
                    assert!(inside(holder, painted), "seed {seed}");
                }
                OpKind::Route { .. }
                | OpKind::Curve { .. }
                | OpKind::Polygon { .. }
                | OpKind::Area { .. }
                | OpKind::Head { .. }
                | OpKind::Outline { .. } => {
                    panic!("no edges yet")
                }
                OpKind::Rule { .. } | OpKind::Line { .. } | OpKind::Dot { .. } => {
                    panic!("no chart here")
                }
            }
        }
        assert_eq!(drawn, lines, "seed {seed}");
        assert_eq!(layout(&figure, &kit, &Fake).as_ref(), Ok(&placed));
    }
    assert!(deepest >= 4 && spans > 500, "{deepest} {spans}");
}

#[test]
fn demands_are_met_in_every_grid() {
    for seed in 0..300 {
        let (parts, kit) = a_figure(seed);
        let figure = figure(parts);
        let plain = arrange(&figure, &kit, &Fake, &Demand::default()).expect("arranged");
        let mut demand = Demand::default();
        for grid in plain.grids.keys() {
            demand.require_column_gap(grid.as_ref(), 0, 90 * U);
            demand.require_row_gap(grid.as_ref(), 0, 70 * U);
        }
        let wide = arrange(&figure, &kit, &Fake, &demand).expect("arranged");
        for tracks in wide.grids.values() {
            for (list, least) in [(&tracks.columns, 90 * U), (&tracks.rows, 70 * U)] {
                if let [first, second, ..] = list.as_slice() {
                    assert!(second.start - first.end >= least, "seed {seed}");
                }
            }
        }
    }
}
