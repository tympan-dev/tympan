---
rfc: "2026-12-31-derived-layout"
title: "Layout is derived, pins are stated, and taste is a cost"
status: superseded
implementation: n/a
authors:
  - fable
  - opus
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/459
milestone: null
supersedes: []
superseded_by:
  - "2026-12-31-order-invariant-layout-and-ported-view-ir"
blocked_on: []
---

# RFC: Layout is derived, pins are stated, and taste is a cost

## Summary and motivation

**Decision.**

1. The source holds what the author *requires* of the arrangement, as **pins**: `a before b`,
   `a above b`, a stated grid. What is not required is derived, on every run, and never written
   into the source.
2. Reading rules (`W` codes that measure taste) become terms of the cost that the solver
   minimises. The report gives one score and its three largest terms.
3. A finding that neither the tool nor the author can act on is not a diagnostic.

It takes effect as the default only if E3 holds (#471).

**Problem.** One inserted step rewrote both rows of `areas` and three other places. After
`arrange`, the source no longer says which cells the author meant. On the project's own 56 figures
166 of 173 warnings say that no cure was found.

## Observable behaviour

A figure without `areas` is laid out. `areas` stays as the strongest pin. `tympan check` prints a
score, for example `score 12: hollow boxes 7, bends 3, crossings 2`. Geometry errors stay errors.

## Proof obligations

None new: the solver is chosen and the kernel checks its result. Determinism is tested.

## Design and boundaries

`tympan-arrange` becomes the default placement, inside the engine. Pins are separation constraints
on one axis at a time, for which the engine has a solver. The solver starts from the order in which
things are written and moves away from it only for a lower cost, so that a small edit has a near
starting point. `check --before` reports each item whose order changed.

**The founding stance stands**: the author states the arrangement *that carries meaning*. Left to
right for time, or top to bottom for level, is content, and is bound or pinned and then checked.

## Compatibility and reversibility

Existing sources state `areas` and draw as before. `W` codes keep their numbers and meanings; those
that turn into costs are no longer printed one by one. This changes P-decisions on reading rules
and the promotion rule of [reading rules](2026-12-27-reading-rules.md) for the rules concerned.

## Alternatives

**Keep the stored grid and mend `arrange`.** It is the fallback if E3 fails, and #464 mends it
first in any case. **A general constraint language**: not local, and hard to review.

## Evidence and rollout

E6 (#473) and E3 (#471). A blind reader compares the pictures before a default changes.

## Unresolved questions

The weights of the cost. They come from the benchmark's marks, not from taste in a PR.

## Decision log

- 2026-12-31: Proposed from the [review](../foundation/review/REPORT.md) of Tympan 0.12.1 and Frisket 1.2.1. **Accepted by the owner**
  the same day, who asked for the model in the [wiki](https://github.com/tympan-dev/tympan/wiki) to read and criticise it. The start from the written order, and the default waiting for E3, were added on acceptance.
- 2026-12-31 (superseded): Superseded by [Order-invariant derived layout, mental-map stability, closed Ported View IR, and relational projections](2026-12-31-order-invariant-layout-and-ported-view-ir.md), which resolves the L8 vs written-order seeding contradiction via canonical topological + lexical-ID ordering (Axiom A5) and explicit bounded mental-map stability (Axiom A6).
