//! The checker: every rule about boxes and labels, and the declared exceptions.
//!
//! An empty result from [`check`] is what `ok` means, so each rule is one function that reads
//! like its row in the kernel RFC ("Checker semantics"), with one loop per function.
//!
//! Two words are used throughout:
//!
//! - the **room** of an item is the smallest rectangle containing its `rect` and its `slot`.
//!   The two are equal except for a label, and a label whose ink stays in its slot has its
//!   slot as its room;
//! - a box is **foreign** to an item when it is not one of the item's ancestors.
//!
//! Each rule reports in order of `(a, b)` and the rules run in the order of [`Rule`], so the
//! result is sorted by `(rule, a, b)` without sorting it.
//!
//! The route rules (G006 to G009) are not written yet (#18). Until they are, a scene with an
//! edge is never passed: see [`unchecked_routes`].

use alloc::vec::Vec;

use crate::geom::{self, Rect};
use crate::scene::{Admitted, Allow, Finding, Item, Role, Rule, Scene};

/// Every violation in the scene that no exception excuses, then every exception that excuses
/// nothing. Empty means `ok`. Sorted by `(rule, a, b)`.
#[must_use]
pub fn check(scene: &Admitted) -> Vec<Finding> {
    let scene = scene.scene();
    let mut violations: Vec<Finding> = Vec::new();
    outside_canvas(scene, &mut violations);
    outside_parent(scene, &mut violations);
    box_overlap(scene, &mut violations);
    label_overflow(scene, &mut violations);
    label_collision(scene, &mut violations);
    // Route rules (#18) are called here, on `violations`, so that exceptions apply to them.
    let mut findings = unexcused(scene, &violations);
    unchecked_routes(scene, &mut findings);
    unused_allows(scene, &violations, &mut findings);
    findings
}

/// G001: the room of an item is not inside the canvas. `dx` and `dy` are how far it sticks out,
/// on the worse side of each axis.
fn outside_canvas(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i) {
            require_inside(Rule::OutsideCanvas, i, None, scene.canvas, room(*item), out);
        }
        i = i.saturating_add(1);
    }
}

/// G002: the room of a box or a label is not inside its parent's `rect`. The finding names the
/// child and then the parent.
fn outside_parent(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i) {
            inside_parent(scene, i, *item, out);
        }
        i = i.saturating_add(1);
    }
}

fn inside_parent(scene: &Scene, i: usize, item: Item, out: &mut Vec<Finding>) {
    if (item.role == Role::Box || item.role == Role::Label)
        && let Some(p) = item.parent
        && let Some(parent) = scene.items.get(p)
    {
        require_inside(
            Rule::OutsideParent,
            i,
            Some(p),
            parent.rect,
            room(item),
            out,
        );
    }
}

/// G003: two boxes, neither an ancestor of the other, are closer than the clearance on both
/// axes. `dx` and `dy` are the missing clearance, which for overlapping boxes is the clearance
/// plus the depth of the overlap.
fn box_overlap(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && item.role == Role::Box
        {
            overlaps_of(scene, i, item.rect, out);
        }
        i = i.saturating_add(1);
    }
}

/// The G003 findings between box `i` and the boxes after it. A later item is never an ancestor
/// of an earlier one, so one direction of the ancestor test is enough.
fn overlaps_of(scene: &Scene, i: usize, rect: Rect, out: &mut Vec<Finding>) {
    let mut j = i.saturating_add(1);
    while j < scene.items.len() {
        if let Some(other) = scene.items.get(j)
            && other.role == Role::Box
            && !is_ancestor(scene, i, j)
        {
            require_apart(scene.clearance, i, j, rect, other.rect, out);
        }
        j = j.saturating_add(1);
    }
}

fn require_apart(clearance: i32, i: usize, j: usize, a: Rect, b: Rect, out: &mut Vec<Finding>) {
    let gap_x = geom::gap_x(a, b);
    let gap_y = geom::gap_y(a, b);
    if gap_x < clearance && gap_y < clearance {
        out.push(Finding {
            rule: Rule::BoxOverlap,
            a: i,
            b: Some(j),
            dx: clearance.saturating_sub(gap_x),
            dy: clearance.saturating_sub(gap_y),
        });
    }
}

/// G004: a label's ink is not inside its slot. `dx` and `dy` are how far it sticks out, on the
/// worse side of each axis.
fn label_overflow(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && item.role == Role::Label
        {
            require_inside(Rule::LabelOverflow, i, None, item.slot, item.rect, out);
        }
        i = i.saturating_add(1);
    }
}

/// G005: the room of a label meets the room of another label, or a box foreign to the label.
/// `dx` and `dy` are the size of the common rectangle. Two labels are named lower index first; a
/// label and a box are named label first.
fn label_collision(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if let Some(item) = scene.items.get(i)
            && item.role == Role::Label
        {
            collisions_of(scene, i, room(*item), out);
        }
        i = i.saturating_add(1);
    }
}

fn collisions_of(scene: &Scene, i: usize, label: Rect, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < scene.items.len() {
        if let Some(other) = scene.items.get(j)
            && obstructs(scene, i, j, other.role)
            && let Some(common) = geom::intersection(label, room(*other))
        {
            out.push(Finding {
                rule: Rule::LabelCollision,
                a: i,
                b: Some(j),
                dx: geom::width(common),
                dy: geom::height(common),
            });
        }
        j = j.saturating_add(1);
    }
}

/// Whether item `j` is one that label `i` must stay clear of, and this is the turn to say so:
/// a later label (an earlier one has already been paired with `i`) or a foreign box.
fn obstructs(scene: &Scene, i: usize, j: usize, role: Role) -> bool {
    match role {
        Role::Label => i < j,
        Role::Box => !is_ancestor(scene, j, i),
        Role::Segment | Role::Mark => false,
    }
}

/// Whether item `a` is reached from item `d` by following `parent` one or more times. Parents
/// come before their children, so the walk ends.
fn is_ancestor(scene: &Scene, a: usize, d: usize) -> bool {
    let mut next = parent_of(scene, d);
    while let Some(p) = next {
        if p == a {
            return true;
        }
        next = parent_of(scene, p);
    }
    false
}

fn parent_of(scene: &Scene, i: usize) -> Option<usize> {
    match scene.items.get(i) {
        Some(item) => item.parent,
        None => None,
    }
}

/// The smallest rectangle containing an item's `rect` and `slot`.
fn room(item: Item) -> Rect {
    Rect {
        x0: lesser(item.rect.x0, item.slot.x0),
        y0: lesser(item.rect.y0, item.slot.y0),
        x1: greater(item.rect.x1, item.slot.x1),
        y1: greater(item.rect.y1, item.slot.y1),
    }
}

fn lesser(a: i32, b: i32) -> i32 {
    if a <= b { a } else { b }
}

fn greater(a: i32, b: i32) -> i32 {
    if a >= b { a } else { b }
}

/// Reports `rule` when `inner` is not inside `outer`, with the excess on each axis.
fn require_inside(
    rule: Rule,
    a: usize,
    b: Option<usize>,
    outer: Rect,
    inner: Rect,
    out: &mut Vec<Finding>,
) {
    if !geom::contains(outer, inner) {
        out.push(Finding {
            rule,
            a,
            b,
            dx: excess(outer.x0, outer.x1, inner.x0, inner.x1),
            dy: excess(outer.y0, outer.y1, inner.y0, inner.y1),
        });
    }
}

/// How far the interval `[low, high)` reaches beyond `[from, to)` on its worse side, or zero.
fn excess(from: i32, to: i32, low: i32, high: i32) -> i32 {
    greater(
        0,
        greater(from.saturating_sub(low), high.saturating_sub(to)),
    )
}

/// The violations that no exception names.
fn unexcused(scene: &Scene, violations: &[Finding]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let mut n: usize = 0;
    while n < violations.len() {
        if let Some(finding) = violations.get(n)
            && !is_excused(scene, *finding)
        {
            out.push(*finding);
        }
        n = n.saturating_add(1);
    }
    out
}

fn is_excused(scene: &Scene, finding: Finding) -> bool {
    let mut k: usize = 0;
    while k < scene.allows.len() {
        if let Some(allow) = scene.allows.get(k)
            && names(*allow, finding)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

/// Whether an exception names exactly this finding: its rule and its items, a pair in either
/// order.
fn names(allow: Allow, finding: Finding) -> bool {
    let straight = allow.a == finding.a && allow.b == finding.b;
    let swapped = allow.b == Some(finding.a) && finding.b == Some(allow.a);
    allow.rule == finding.rule && (straight || swapped)
}

/// Stands in for the route rules until #18 writes them: every edge is reported as
/// [`Rule::RouteBroken`] on its first segment, with no amounts, and no exception excuses it.
/// A route nobody has looked at must not pass. #18 removes this and [`is_deferred`].
fn unchecked_routes(scene: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < scene.items.len() {
        if starts_a_route(scene, i) {
            out.push(Finding {
                rule: Rule::RouteBroken,
                a: i,
                b: None,
                dx: 0,
                dy: 0,
            });
        }
        i = i.saturating_add(1);
    }
}

/// Whether item `i` is the first segment of its edge.
fn starts_a_route(scene: &Scene, i: usize) -> bool {
    if let Some(item) = scene.items.get(i)
        && item.role == Role::Segment
        && let Some(e) = item.edge
        && let Some(edge) = scene.edges.get(e)
    {
        edge.first == i
    } else {
        false
    }
}

/// A001: an exception that names no violation. `a` is the index of the exception.
fn unused_allows(scene: &Scene, violations: &[Finding], out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < scene.allows.len() {
        if let Some(allow) = scene.allows.get(k)
            && !is_deferred(scene, *allow)
            && !is_used(*allow, violations)
        {
            out.push(Finding {
                rule: Rule::UnusedAllow,
                a: k,
                b: None,
                dx: 0,
                dy: 0,
            });
        }
        k = k.saturating_add(1);
    }
}

/// Whether an exception cannot be judged yet: it is for a route rule and the scene has routes.
/// Such a scene is not passed anyway. Without an edge no route rule can ever fire, so the
/// exception is judged, and is unused.
fn is_deferred(scene: &Scene, allow: Allow) -> bool {
    !scene.edges.is_empty() && is_route_rule(allow.rule)
}

fn is_route_rule(rule: Rule) -> bool {
    matches!(
        rule,
        Rule::EdgeThroughBox | Rule::EdgeOverlap | Rule::EdgeOverLabel | Rule::RouteBroken
    )
}

fn is_used(allow: Allow, violations: &[Finding]) -> bool {
    let mut n: usize = 0;
    while n < violations.len() {
        if let Some(finding) = violations.get(n)
            && names(allow, *finding)
        {
            return true;
        }
        n = n.saturating_add(1);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Edge, admit};
    use alloc::vec;

    fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    fn boxed(rect: Rect, parent: Option<usize>) -> Item {
        Item {
            role: Role::Box,
            rect,
            slot: rect,
            parent,
            edge: None,
        }
    }

    fn label(rect: Rect, slot: Rect, parent: Option<usize>) -> Item {
        Item {
            role: Role::Label,
            rect,
            slot,
            parent,
            edge: None,
        }
    }

    fn scene(items: Vec<Item>, allows: Vec<Allow>) -> Scene {
        Scene {
            canvas: r(0, 0, 100, 100),
            clearance: 4,
            items,
            edges: Vec::new(),
            allows,
        }
    }

    fn run(scene: Scene) -> Vec<Finding> {
        match admit(scene) {
            Ok(admitted) => check(&admitted),
            Err(refusal) => panic!("refused: {refusal:?}"),
        }
    }

    fn found(items: Vec<Item>) -> Vec<Finding> {
        run(scene(items, Vec::new()))
    }

    fn finding(rule: Rule, a: usize, b: Option<usize>, dx: i32, dy: i32) -> Finding {
        Finding { rule, a, b, dx, dy }
    }

    fn allow(rule: Rule, a: usize, b: Option<usize>) -> Allow {
        Allow { rule, a, b }
    }

    fn unused(k: usize) -> Finding {
        finding(Rule::UnusedAllow, k, None, 0, 0)
    }

    #[test]
    fn outside_canvas_rule() {
        let out = vec![boxed(r(-3, 90, 10, 107), None)];
        let hit = finding(Rule::OutsideCanvas, 0, None, 3, 7);
        assert_eq!(found(out.clone()), [hit]);
        assert_eq!(found(vec![boxed(r(0, 0, 100, 100), None)]), []);
        let excused = vec![allow(Rule::OutsideCanvas, 0, None)];
        assert_eq!(run(scene(out, excused)), []);
        // Only the slot of this label is outside.
        let slot_out = vec![label(r(90, 0, 99, 5), r(90, 0, 102, 5), None)];
        assert_eq!(
            found(slot_out),
            [finding(Rule::OutsideCanvas, 0, None, 2, 0)]
        );
        // Without area, but still out of place.
        let point = vec![boxed(r(101, 5, 101, 5), None)];
        assert_eq!(found(point), [finding(Rule::OutsideCanvas, 0, None, 1, 0)]);
        // One axis alone is enough.
        let low = vec![boxed(r(5, 90, 9, 101), None)];
        assert_eq!(found(low), [finding(Rule::OutsideCanvas, 0, None, 0, 1)]);
    }

    #[test]
    fn outside_parent_rule() {
        let outer = boxed(r(10, 10, 50, 50), None);
        let out = vec![outer, boxed(r(8, 20, 30, 51), Some(0))];
        assert_eq!(
            found(out.clone()),
            [finding(Rule::OutsideParent, 1, Some(0), 2, 1)]
        );
        assert_eq!(found(vec![outer, boxed(r(10, 10, 50, 50), Some(0))]), []);
        let swapped = vec![allow(Rule::OutsideParent, 0, Some(1))];
        assert_eq!(run(scene(out, swapped)), []);
        let slot_out = vec![outer, label(r(20, 20, 30, 30), r(20, 20, 53, 30), Some(0))];
        assert_eq!(
            found(slot_out),
            [finding(Rule::OutsideParent, 1, Some(0), 3, 0)]
        );
    }

    #[test]
    fn box_overlap_rule() {
        let first = boxed(r(0, 0, 10, 10), None);
        // Three apart where four are wanted.
        assert_eq!(
            found(vec![first, boxed(r(13, 0, 20, 10), None)]),
            [finding(Rule::BoxOverlap, 0, Some(1), 1, 14)]
        );
        assert_eq!(found(vec![first, boxed(r(14, 0, 20, 10), None)]), []);
        assert_eq!(found(vec![first, boxed(r(0, 14, 10, 20), None)]), []);
        // Touching is not overlapping once no clearance is wanted.
        let mut touching = scene(vec![first, boxed(r(10, 0, 20, 10), None)], Vec::new());
        touching.clearance = 0;
        assert_eq!(run(touching), []);
        // A grandchild is related to its grandparent; two siblings are not.
        let nest = vec![
            boxed(r(0, 0, 90, 90), None),
            boxed(r(0, 0, 80, 80), Some(0)),
            boxed(r(0, 0, 10, 10), Some(1)),
            boxed(r(10, 0, 20, 10), Some(1)),
        ];
        assert_eq!(found(nest), [finding(Rule::BoxOverlap, 2, Some(3), 4, 14)]);
        let pair = vec![first, boxed(r(5, 5, 20, 20), None)];
        for excused in [
            allow(Rule::BoxOverlap, 0, Some(1)),
            allow(Rule::BoxOverlap, 1, Some(0)),
        ] {
            assert_eq!(run(scene(pair.clone(), vec![excused])), []);
        }
    }

    #[test]
    fn an_absurd_clearance_saturates() {
        let mut far = scene(
            vec![boxed(r(0, 0, 9, 9), None), boxed(r(5, 5, 9, 9), None)],
            Vec::new(),
        );
        far.clearance = i32::MAX;
        assert_eq!(
            run(far),
            [finding(Rule::BoxOverlap, 0, Some(1), i32::MAX, i32::MAX)]
        );
    }

    #[test]
    fn label_overflow_rule() {
        let slot = r(10, 10, 20, 20);
        let out = vec![label(r(9, 12, 20, 23), slot, None)];
        assert_eq!(
            found(out.clone()),
            [finding(Rule::LabelOverflow, 0, None, 1, 3)]
        );
        assert_eq!(found(vec![label(slot, slot, None)]), []);
        let excused = vec![allow(Rule::LabelOverflow, 0, None)];
        assert_eq!(run(scene(out, excused)), []);
    }

    #[test]
    fn label_collision_rule() {
        let a = r(10, 10, 20, 20);
        let b = r(18, 13, 30, 30);
        let pair = vec![label(a, a, None), label(b, b, None)];
        assert_eq!(
            found(pair.clone()),
            [finding(Rule::LabelCollision, 0, Some(1), 2, 7)]
        );
        let c = r(20, 10, 30, 20);
        assert_eq!(found(vec![label(a, a, None), label(c, c, None)]), []);
        assert_eq!(found(vec![label(c, c, None), boxed(a, None)]), []);
        let excused = vec![allow(Rule::LabelCollision, 1, Some(0))];
        assert_eq!(run(scene(pair, excused)), []);
        // A free label must stay clear of every box; the label is named first.
        assert_eq!(
            found(vec![boxed(a, None), label(b, b, None)]),
            [finding(Rule::LabelCollision, 1, Some(0), 2, 7)]
        );
        // The owner and its ancestors are not foreign.
        let owned = vec![
            boxed(r(0, 0, 90, 90), None),
            boxed(r(5, 5, 80, 80), Some(0)),
            label(a, a, Some(1)),
        ];
        assert_eq!(found(owned), []);
        // A container's label must stay clear of the container's own children.
        let heading = vec![
            boxed(r(0, 0, 90, 90), None),
            boxed(r(15, 15, 40, 40), Some(0)),
            label(a, a, Some(0)),
        ];
        assert_eq!(
            found(heading),
            [finding(Rule::LabelCollision, 2, Some(1), 5, 5)]
        );
    }

    #[test]
    fn ink_outside_the_slot_still_collides_when_the_overflow_is_allowed() {
        let ink = r(10, 10, 25, 20);
        let items = vec![
            label(ink, r(10, 10, 20, 20), None),
            boxed(r(22, 10, 40, 20), None),
        ];
        let excused = vec![allow(Rule::LabelOverflow, 0, None)];
        assert_eq!(
            run(scene(items, excused)),
            [finding(Rule::LabelCollision, 0, Some(1), 3, 10)]
        );
    }

    #[test]
    fn an_allow_excuses_only_what_it_names() {
        let items = vec![boxed(r(0, 0, 10, 10), None), boxed(r(5, 5, 20, 20), None)];
        let hit = finding(Rule::BoxOverlap, 0, Some(1), 9, 9);
        for wrong in [
            allow(Rule::LabelCollision, 0, Some(1)),
            allow(Rule::BoxOverlap, 0, None),
            allow(Rule::BoxOverlap, 1, Some(1)),
            allow(Rule::BoxOverlap, 0, Some(0)),
            allow(Rule::UnusedAllow, 0, None),
        ] {
            assert_eq!(run(scene(items.clone(), vec![wrong])), [hit, unused(0)]);
        }
        let twice = vec![
            allow(Rule::BoxOverlap, 0, Some(1)),
            allow(Rule::OutsideCanvas, 0, None),
            allow(Rule::BoxOverlap, 1, Some(0)),
        ];
        assert_eq!(run(scene(items, twice)), [unused(1)]);
    }

    #[test]
    fn findings_are_sorted_by_rule_then_items() {
        let items = vec![boxed(r(0, 0, 101, 10), None), boxed(r(0, 0, 101, 10), None)];
        let result = run(scene(items, vec![allow(Rule::LabelOverflow, 1, None)]));
        assert_eq!(
            result,
            [
                finding(Rule::OutsideCanvas, 0, None, 1, 0),
                finding(Rule::OutsideCanvas, 1, None, 1, 0),
                finding(Rule::BoxOverlap, 0, Some(1), 105, 14),
                unused(0),
            ]
        );
    }

    #[test]
    fn a_route_is_not_passed_before_the_route_rules_exist() {
        let segment = Item {
            role: Role::Segment,
            rect: r(10, 4, 60, 6),
            slot: r(10, 4, 60, 6),
            parent: None,
            edge: Some(0),
        };
        let mut joined = scene(
            vec![
                boxed(r(0, 0, 10, 10), None),
                boxed(r(60, 0, 70, 10), None),
                segment,
            ],
            vec![
                allow(Rule::RouteBroken, 2, None),
                allow(Rule::EdgeThroughBox, 2, Some(0)),
            ],
        );
        joined.edges = vec![Edge {
            from: 0,
            to: 1,
            first: 2,
            count: 1,
            trunk: None,
        }];
        assert_eq!(run(joined), [finding(Rule::RouteBroken, 2, None, 0, 0)]);
        // With no edge there is no route, so such an exception is plainly unused.
        let stale = vec![allow(Rule::EdgeOverLabel, 0, None)];
        assert_eq!(
            run(scene(vec![boxed(r(0, 0, 10, 10), None)], stale)),
            [unused(0)]
        );
    }
}
