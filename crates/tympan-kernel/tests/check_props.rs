//! Compares `check` with an oracle written from the definitions in the kernel RFC, over a few
//! thousand generated scenes. The oracle shares no arithmetic with the kernel: it counts unit
//! cells for intersections and containment, and finds each amount by trying 0, 1, 2 and so on.
//! The generator is seeded, so a failure repeats.

use std::collections::BTreeSet;

use tympan_kernel::{Admitted, Allow, Edge, Finding, Item, Rect, Role, Rule, Scene, admit, check};

/// The rules in report order.
const RULES: [Rule; 10] = [
    Rule::OutsideCanvas,
    Rule::OutsideParent,
    Rule::BoxOverlap,
    Rule::LabelOverflow,
    Rule::LabelCollision,
    Rule::EdgeThroughBox,
    Rule::EdgeOverlap,
    Rule::EdgeOverLabel,
    Rule::RouteBroken,
    Rule::UnusedAllow,
];

/// (rank of the rule, a, b, dx, dy): tuples sort in report order.
type Row = (usize, usize, Option<usize>, i32, i32);

fn rank(rule: Rule) -> usize {
    RULES.iter().position(|r| *r == rule).unwrap()
}

fn row(f: &Finding) -> Row {
    (rank(f.rule), f.a, f.b, f.dx, f.dy)
}

/// G006 to G009, which `route_props.rs` judges.
fn is_route_rank(rank: usize) -> bool {
    (5..=8).contains(&rank)
}

/// What `check` says about everything but routes.
fn without_routes(scene: &Scene, findings: &[Finding]) -> Vec<Row> {
    let about_routes = |f: &Finding| match f.rule {
        Rule::UnusedAllow => is_route_rank(rank(scene.allows[f.a].rule)),
        rule => is_route_rank(rank(rule)),
    };
    findings
        .iter()
        .filter(|f| !about_routes(f))
        .map(row)
        .collect()
}

// ---- the oracle -------------------------------------------------------------------------

/// The smallest amount, from zero, for which `enough` holds.
fn least(enough: impl Fn(i32) -> bool) -> i32 {
    (0..10_000).find(|d| enough(*d)).unwrap()
}

/// What an item takes up: everything between the outermost sides of its ink and its slot.
fn taken(item: &Item) -> Rect {
    let (r, s) = (item.rect, item.slot);
    Rect {
        x0: r.x0.min(s.x0),
        y0: r.y0.min(s.y0),
        x1: r.x1.max(s.x1),
        y1: r.y1.max(s.y1),
    }
}

/// How far `inner` sticks out of `outer` per axis, or `None` when it is inside.
fn sticks_out(outer: Rect, inner: Rect) -> Option<(i32, i32)> {
    let dx = least(|d| outer.x0 - d <= inner.x0 && inner.x1 <= outer.x1 + d);
    let dy = least(|d| outer.y0 - d <= inner.y0 && inner.y1 <= outer.y1 + d);
    (dx > 0 || dy > 0).then_some((dx, dy))
}

/// The columns and rows of unit cells that both rectangles cover.
fn shared(a: Rect, b: Rect) -> Option<(i32, i32)> {
    let mut columns = BTreeSet::new();
    let mut rows = BTreeSet::new();
    for x in a.x0..a.x1 {
        for y in a.y0..a.y1 {
            if b.x0 <= x && x < b.x1 && b.y0 <= y && y < b.y1 {
                columns.insert(x);
                rows.insert(y);
            }
        }
    }
    (!columns.is_empty()).then(|| {
        (
            i32::try_from(columns.len()).unwrap(),
            i32::try_from(rows.len()).unwrap(),
        )
    })
}

/// How far the second interval must move, one way or the other, to be `clearance` away.
fn missing(a: (i32, i32), b: (i32, i32), clearance: i32) -> i32 {
    least(|d| b.0 + d - a.1 >= clearance || a.0 - (b.1 - d) >= clearance)
}

fn ancestors(scene: &Scene, i: usize) -> BTreeSet<usize> {
    let mut seen = BTreeSet::new();
    let mut at = i;
    while let Some(p) = scene.items[at].parent {
        seen.insert(p);
        at = p;
    }
    seen
}

/// Every violation of a box or label rule, excused or not.
fn violations(scene: &Scene) -> Vec<Row> {
    let mut out = Vec::new();
    let mut add = |rule: Rule, a, b, by: Option<(i32, i32)>| {
        if let Some((dx, dy)) = by {
            out.push((rank(rule), a, b, dx, dy));
        }
    };
    for (i, item) in scene.items.iter().enumerate() {
        add(
            Rule::OutsideCanvas,
            i,
            None,
            sticks_out(scene.canvas, taken(item)),
        );
        if let (Role::Box | Role::Label, Some(p)) = (item.role, item.parent) {
            let by = sticks_out(scene.items[p].rect, taken(item));
            add(Rule::OutsideParent, i, Some(p), by);
        }
        if item.role == Role::Label {
            add(
                Rule::LabelOverflow,
                i,
                None,
                sticks_out(item.slot, item.rect),
            );
        }
        for (j, other) in scene.items.iter().enumerate() {
            let related = ancestors(scene, i).contains(&j) || ancestors(scene, j).contains(&i);
            if i < j && item.role == Role::Box && other.role == Role::Box && !related {
                let (a, b) = (item.rect, other.rect);
                let dx = missing((a.x0, a.x1), (b.x0, b.x1), scene.clearance);
                let dy = missing((a.y0, a.y1), (b.y0, b.y1), scene.clearance);
                add(
                    Rule::BoxOverlap,
                    i,
                    Some(j),
                    (dx > 0 && dy > 0).then_some((dx, dy)),
                );
            }
            let other_label = other.role == Role::Label && i < j;
            let foreign_box = other.role == Role::Box && !ancestors(scene, i).contains(&j);
            if item.role == Role::Label && (other_label || foreign_box) {
                add(
                    Rule::LabelCollision,
                    i,
                    Some(j),
                    shared(taken(item), taken(other)),
                );
            }
        }
    }
    out
}

fn oracle(scene: &Scene) -> Vec<Row> {
    let all = violations(scene);
    let names = |allow: &Allow, v: &Row| {
        let mut named: Vec<usize> = std::iter::once(allow.a).chain(allow.b).collect();
        let mut hit: Vec<usize> = std::iter::once(v.1).chain(v.2).collect();
        named.sort_unstable();
        hit.sort_unstable();
        rank(allow.rule) == v.0 && named == hit
    };
    let mut out: Vec<Row> = all
        .iter()
        .filter(|v| !scene.allows.iter().any(|a| names(a, v)))
        .copied()
        .collect();
    // The route rules have their own oracle (`route_props.rs`); here they are left out.
    for (k, allow) in scene.allows.iter().enumerate() {
        if !is_route_rank(rank(allow.rule)) && !all.iter().any(|v| names(allow, v)) {
            out.push((rank(Rule::UnusedAllow), k, None, 0, 0));
        }
    }
    out.sort_unstable();
    out
}

// ---- the generator ----------------------------------------------------------------------

/// xorshift64.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n).unwrap()).unwrap()
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    /// An interval with ends in `[low, high]`, sometimes empty.
    fn span(&mut self, low: i32, high: i32) -> (i32, i32) {
        let width = usize::try_from(high - low).unwrap() + 1;
        let a = low + i32::try_from(self.below(width)).unwrap();
        let b = low + i32::try_from(self.below(width)).unwrap();
        (a.min(b), a.max(b))
    }

    /// A rectangle near `around`: mostly inside, sometimes a little or wholly outside.
    fn rect(&mut self, around: Rect) -> Rect {
        let slack = if self.one_in(4) { 2 } else { 0 };
        let (x0, x1) = self.span(around.x0 - slack, around.x1 + slack);
        let (y0, y1) = self.span(around.y0 - slack, around.y1 + slack);
        Rect { x0, y0, x1, y1 }
    }
}

const CANVAS: Rect = Rect {
    x0: 0,
    y0: 0,
    x1: 16,
    y1: 16,
};

fn add_item(random: &mut Random, items: &mut Vec<Item>) {
    let boxes: Vec<usize> = (0..items.len())
        .filter(|i| items[*i].role == Role::Box)
        .collect();
    let parent = (!boxes.is_empty() && !random.one_in(3)).then(|| {
        // Favour the latest box, so that chains grow deep.
        if random.one_in(2) {
            boxes[boxes.len() - 1]
        } else {
            boxes[random.below(boxes.len())]
        }
    });
    let around = parent.map_or(CANVAS, |p| items[p].rect);
    let rect = random.rect(around);
    let label = random.one_in(3);
    let slot = if label && !random.one_in(2) {
        random.rect(around)
    } else {
        rect
    };
    items.push(Item {
        role: if label { Role::Label } else { Role::Box },
        rect,
        slot,
        parent,
        edge: None,
    });
}

fn add_edges(random: &mut Random, items: &mut Vec<Item>, edges: &mut Vec<Edge>) {
    let boxes: Vec<usize> = (0..items.len())
        .filter(|i| items[*i].role == Role::Box)
        .collect();
    if boxes.is_empty() {
        return;
    }
    for e in 0..=random.below(2) {
        let first = items.len();
        let count = 1 + random.below(2);
        for n in 0..=count {
            let rect = random.rect(CANVAS);
            items.push(Item {
                role: if n < count { Role::Segment } else { Role::Mark },
                rect,
                slot: rect,
                parent: None,
                edge: Some(e),
            });
        }
        edges.push(Edge {
            from: boxes[random.below(boxes.len())],
            to: boxes[random.below(boxes.len())],
            first,
            count,
            trunk: None,
        });
    }
}

/// Exceptions that name real violations (some in the other order), near misses and noise.
fn allows_for(random: &mut Random, scene: &Scene) -> Vec<Allow> {
    let mut out = Vec::new();
    for v in violations(scene) {
        if !random.one_in(3) {
            continue;
        }
        let (mut a, mut b) = (v.1, v.2);
        if let Some(second) = b
            && random.one_in(2)
        {
            (a, b) = (second, Some(a));
        }
        let mut rule = RULES[v.0];
        match random.below(6) {
            0 => rule = RULES[random.below(RULES.len())],
            1 => a = random.below(scene.items.len()),
            2 => b = (!random.one_in(2)).then(|| random.below(scene.items.len())),
            _ => {}
        }
        out.push(Allow { rule, a, b });
    }
    while !scene.items.is_empty() && random.one_in(4) {
        out.push(Allow {
            rule: RULES[random.below(RULES.len())],
            a: random.below(scene.items.len()),
            b: random.one_in(2).then(|| random.below(scene.items.len())),
        });
    }
    out
}

fn generate(random: &mut Random) -> Scene {
    let mut items = Vec::new();
    for _ in 0..random.below(8) {
        add_item(random, &mut items);
    }
    let mut edges = Vec::new();
    if random.one_in(8) {
        add_edges(random, &mut items, &mut edges);
    }
    let mut scene = Scene {
        canvas: CANVAS,
        clearance: i32::try_from(random.below(4)).unwrap(),
        items,
        edges,
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
    };
    scene.allows = allows_for(random, &scene);
    scene
}

#[test]
fn check_agrees_with_the_oracle() {
    let mut random = Random(0x7479_6d70_616e_0008);
    let mut seen = [0_u32; RULES.len()];
    let mut passed = 0_u32;
    let mut excused = 0_u32;
    for case in 0..20_000 {
        let scene = generate(&mut random);
        let admitted: Admitted = admit(scene.clone()).unwrap();
        let got = without_routes(&scene, &check(&admitted));
        assert_eq!(got, oracle(&scene), "case {case}: {scene:?}");
        passed += u32::from(got.is_empty() && !scene.items.is_empty());
        excused += u32::from(got.is_empty() && !scene.allows.is_empty());
        for finding in &got {
            seen[finding.0] += 1;
        }
    }
    // The comparison means nothing unless the generator reaches every outcome.
    for rule in [0, 1, 2, 3, 4, 9] {
        assert!(seen[rule] > 100, "{:?}: {}", RULES[rule], seen[rule]);
    }
    assert!(passed > 100, "clean scenes: {passed}");
    assert!(excused > 100, "scenes passed through exceptions: {excused}");
}
