//! The checker: every rule about boxes and labels, and the declared exceptions. The route rules
//! are in [`crate::route`].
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

use alloc::vec::Vec;

use crate::curves::check_curves;
use crate::geom::{self, Rect};
use crate::route::check_routes;
use crate::scene::{Admitted, Allow, Finding, Item, Role, Rule, Scene, same_index};
use crate::stroke::check_strokes;

/// Every violation in the scene that no exception excuses, then every exception that excuses
/// nothing. Empty means `ok`. Sorted by `(rule, a, b)`.
#[must_use]
pub fn check(admitted: &Admitted) -> Vec<Finding> {
    let whole = admitted.scene();
    let mut violations: Vec<Finding> = Vec::new();
    outside_canvas(whole, &mut violations);
    outside_parent(whole, &mut violations);
    box_overlap(whole, &mut violations);
    label_overflow(whole, &mut violations);
    label_collision(whole, &mut violations);
    check_routes(admitted, &mut violations);
    check_strokes(admitted, &mut violations);
    check_curves(admitted, &mut violations);
    let mut findings = unexcused(whole, &violations);
    unused_allows(whole, &violations, &mut findings);
    findings
}

/// G001: the room of an item is not inside the canvas. `dx` and `dy` are how far it sticks out,
/// on the worse side of each axis.
fn outside_canvas(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i) {
            require_inside(Rule::OutsideCanvas, i, None, whole.canvas, room(*item), out);
        }
        i = i.saturating_add(1);
    }
}

/// G002: the room of a box or a label is not inside its parent's border, which is the parent's
/// `slot`. The finding names the child and then the parent.
fn outside_parent(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i) {
            inside_parent(whole, i, *item, out);
        }
        i = i.saturating_add(1);
    }
}

fn inside_parent(whole: &Scene, i: usize, item: Item, out: &mut Vec<Finding>) {
    if (item.role == Role::Box || item.role == Role::Label)
        && let Some(p) = item.parent
        && let Some(parent) = whole.items.get(p)
    {
        require_inside(
            Rule::OutsideParent,
            i,
            Some(p),
            parent.slot,
            room(item),
            out,
        );
    }
}

/// G003: two boxes, neither an ancestor of the other, are closer than the clearance on both
/// axes. On each axis `dx` and `dy` are the clearance less the signed gap between the nearer
/// sides: the least that one of the two must move along that axis to clear. For one box inside
/// another that is more than the depth of the overlap.
fn box_overlap(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && item.role == Role::Box
        {
            overlaps_of(whole, i, item.rect, out);
        }
        i = i.saturating_add(1);
    }
}

/// The G003 findings between box `i` and the boxes after it. A later item is never an ancestor
/// of an earlier one, so one direction of the ancestor test is enough.
fn overlaps_of(whole: &Scene, i: usize, rect: Rect, out: &mut Vec<Finding>) {
    let mut j = i.saturating_add(1);
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && other.role == Role::Box
            && !is_ancestor(whole, i, j)
        {
            require_apart(whole.clearance, i, j, rect, other.rect, out);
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
fn label_overflow(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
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
fn label_collision(whole: &Scene, out: &mut Vec<Finding>) {
    let mut i: usize = 0;
    while i < whole.items.len() {
        if let Some(item) = whole.items.get(i)
            && item.role == Role::Label
        {
            collisions_of(whole, i, room(*item), out);
        }
        i = i.saturating_add(1);
    }
}

fn collisions_of(whole: &Scene, i: usize, label: Rect, out: &mut Vec<Finding>) {
    let mut j: usize = 0;
    while j < whole.items.len() {
        if let Some(other) = whole.items.get(j)
            && obstructs(whole, i, j, other.role)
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
fn obstructs(whole: &Scene, i: usize, j: usize, role: Role) -> bool {
    match role {
        Role::Label => i < j,
        Role::Box => !is_ancestor(whole, j, i),
        Role::Segment | Role::Mark | Role::Curve => false,
    }
}

/// Whether item `a` is reached from item `d` by following `parent` one or more times. Parents
/// come before their children, so the walk ends.
pub(crate) fn is_ancestor(whole: &Scene, a: usize, d: usize) -> bool {
    let mut next = parent_of(whole, d);
    while let Some(p) = next {
        if p == a {
            return true;
        }
        next = parent_of(whole, p);
    }
    false
}

fn parent_of(whole: &Scene, i: usize) -> Option<usize> {
    match whole.items.get(i) {
        Some(item) => item.parent,
        None => None,
    }
}

/// The smallest rectangle containing an item's `rect` and `slot`.
pub(crate) fn room(item: Item) -> Rect {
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
fn unexcused(whole: &Scene, violations: &[Finding]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let mut n: usize = 0;
    while n < violations.len() {
        if let Some(finding) = violations.get(n)
            && !is_excused(whole, *finding)
        {
            out.push(*finding);
        }
        n = n.saturating_add(1);
    }
    out
}

fn is_excused(whole: &Scene, finding: Finding) -> bool {
    let mut k: usize = 0;
    while k < whole.allows.len() {
        if let Some(allow) = whole.allows.get(k)
            && names(*allow, finding)
        {
            return true;
        }
        k = k.saturating_add(1);
    }
    false
}

/// Whether an exception names exactly this finding: its rule and its indexes, a pair of items in
/// either order.
fn names(allow: Allow, finding: Finding) -> bool {
    let straight = allow.a == finding.a && same_index(allow.b, finding.b);
    let swapped = either_order(finding.rule)
        && same_index(allow.b, Some(finding.a))
        && same_index(finding.b, Some(allow.a));
    allow.rule == finding.rule && (straight || swapped)
}

/// Whether a rule's two indexes are of one kind. A stroke rule that names a group names it beside
/// an item, and the two are not interchangeable.
fn either_order(rule: Rule) -> bool {
    !matches!(
        rule,
        Rule::StrokeOutsideParent | Rule::LabelOnStroke | Rule::StrokeThroughBox
    )
}

/// A001: an exception that names no violation. `a` is the index of the exception.
fn unused_allows(whole: &Scene, violations: &[Finding], out: &mut Vec<Finding>) {
    let mut k: usize = 0;
    while k < whole.allows.len() {
        if let Some(allow) = whole.allows.get(k)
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
    use crate::scene::admit;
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
            strokes: Vec::new(),
            groups: Vec::new(),
            curved: crate::scene::Curved::default(),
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

    /// A parent holds what is in it within its border: at the border is inside, one sub-unit
    /// over it is not, for a box and for a label, at every level of nesting.
    #[test]
    fn a_parent_holds_its_children_inside_its_border() {
        let framed = |rect: Rect, slot: Rect, parent| Item {
            slot,
            ..boxed(rect, parent)
        };
        let nest = |inner: Rect, text: Rect| {
            vec![
                framed(r(0, 0, 100, 100), r(2, 2, 98, 98), None),
                framed(r(2, 2, 60, 60), r(4, 4, 58, 58), Some(0)),
                boxed(inner, Some(1)),
                label(text, text, Some(1)),
            ]
        };
        let (inner, text) = (r(4, 4, 20, 20), r(30, 30, 58, 40));
        assert_eq!(found(nest(inner, text)), []);
        assert_eq!(
            found(nest(r(3, 4, 20, 20), text)),
            [finding(Rule::OutsideParent, 2, Some(1), 1, 0)]
        );
        assert_eq!(
            found(nest(inner, r(30, 30, 59, 40))),
            [finding(Rule::OutsideParent, 3, Some(1), 1, 0)]
        );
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
}
