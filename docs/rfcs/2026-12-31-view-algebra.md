---
rfc: "2026-12-31-view-algebra"
title: "The view algebra, closure, and a notation that must earn its place"
status: superseded
implementation: n/a
authors:
  - fable
  - opus
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/458
milestone: null
supersedes: []
superseded_by:
  - "2026-12-31-order-invariant-layout-and-ported-view-ir"
blocked_on: []
---

# RFC: The view algebra, closure, and a notation that must earn its place

## Summary and motivation

**Decision, in two parts that stand apart.**

1. **The algebra is the engine's model.** Every figure is a term over six combinators, and any view
   stands where a box stands. This is decided.
2. **The notation** in which such a term is written, close to `a -> b: label` and Markdown, replaces
   the TOML source **only if** E2 and E3 hold ([the gate](2026-12-31-reachability-gate.md), #474).
   If they do not, the algebra stands under today's source.

**Problem.** Four forms exclude each other: a sequence or a timeline in a diagram is S003. A line
ends on a box only. Lists cannot stand in a box.

## Observable behaviour

```
V ::= text | mark | image                     leaves
    | seq(axis, V ... V)                      order              by position along an axis
    | nest(frame, V)                          membership, tree   by enclosure
    | link(a, b, words?)                      graph              by a line between two anchors
    | scale(attribute -> axis, marks)         quantity, time     by position or length
    | over(V, V)                              a remark, a region by a layer
    | style(V, channel = attribute)           class, rank        by hue, weight, shape
    | V ? V                                   the first that fits the medium
    | for row in table: V                     one for each row of a table that is written out
```

A grid is a `seq` of `seq`s that share tracks; a table is a grid of text; a sequence diagram is
`scale(x: actor, y: step)` with links; a timeline is `scale(x: time, y: lane)` with spans. The last
two are a claim that E4 tests.

The notation proposed, for the same support flow that takes 193 tokens today and 71 here:

````
```graph support "A support request"
alt: A request is triaged, then answered or escalated; escalations return to triage.
inbox -> triage
triage -> answer: yes
triage -> escalate: no
answer -> close
escalate -> engineer
engineer -> triage: new article
triage = "Known issue?" {decision}
```
````

Nothing has been drawn from this notation yet. The other examples are in
[the review](../foundation/review/examples/).

## Proof obligations

[`Forme.lean`](../foundation/Forme.lean) proves, for leaves, `seq` on both axes and `nest` with
alignment to the start: every item lies inside its view's rectangle; items of different branches
are apart; any two items are apart or one frame holds the other; placing commutes with moving; an
edit that keeps a part's size changes nothing outside it; `seq` with one gap is associative;
patches on different names commute. **It is a sketch in Lean, not a proof about our code.**

Owed over the translated Rust (#475): the same, with alignment and unequal gaps, and one more that
the sketch does not have: *when an edit changes a part's size, every pair of items outside it keeps
its order on both axes and its nesting.* That is the property authors feel; keeping the size is
rare.

## Design and boundaries

**Interface of a view**: its size for a width offered, its anchors, and its assumptions (least
scale, ground). A parent uses nothing else.

**Alternatives and cost.** `a ? b` takes `a` if it fits the width that is offered, decided once,
from the outside in, with no return. So layout stays polynomial, and an edit may flip an
alternative: locality holds up to the nearest one, and the change report names a flip.

**No recursion**, no arithmetic beyond a scale, `for` only over a table that is written out.

The types go into `tympan-model`; the stage crates keep to themselves. An anchor is any placed,
named view.

## Compatibility and reversibility

Part 1 keeps the source and the bytes. Part 2, if taken, replaces D2 of the
[decision log](../spec/decisions.md) (TOML with grid areas), which is the owner's own decision:
the owner takes it in #474 with the results in hand. Then a converter moves the gallery, and there
are no outside users before 1.0.

## Alternatives

**Write D2 or Mermaid.** Agents know them. They state no arrangement, and neither can say `ok`.
**Keep the forms and add cases.** Each pair is a new special case; there are more pairs than cases.
**A library in a general language**, as Bluefish or `diagrams`: no check before running.

## Evidence and rollout

#472 on paper first; then #475, #476, #477; #478 only after #474; #479 along the way.

## Unresolved questions

Whether the special sequence language is terser than its term, in which case it stays as sugar with
a stated rewrite.

## Decision log

- 2026-12-31: Proposed from the [review](../foundation/review/REPORT.md) of Tympan 0.12.1 and Frisket 1.2.1. **Accepted by the owner**
  the same day, who asked for the model in the [wiki](https://github.com/tympan-dev/tympan/wiki) to read and criticise it. Splitting the algebra from the notation, the rule for alternatives and the theorem on order were added on acceptance.
- 2026-12-31 (superseded): Superseded by [Order-invariant derived layout, mental-map stability, closed Ported View IR, and relational projections](2026-12-31-order-invariant-layout-and-ported-view-ir.md), which repairs the broken 3-tuple interface with the closed 4-tuple `(Measure, Tracks(t_X, t_Y), Ports, Floor)` and retires Forme's unified prose notation.
