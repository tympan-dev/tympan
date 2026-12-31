---
rfc: "2026-12-31-one-engine"
title: "One engine for figures, pages and slides"
status: superseded
implementation: n/a
authors:
  - fable
  - opus
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/460
milestone: null
supersedes: []
superseded_by:
  - "2026-12-31-tympan-model-and-completeness-basis"
  - "2026-12-31-ast-blind-reader-and-host-offer"
blocked_on: []
---

# RFC: One engine for figures, pages and slides

## Summary and motivation

**Decision.** One engine: one kernel, one kit, one catalogue of codes, one model. Tympan and
Frisket stay as two doors to it, figures out and pages or decks out. A page and a slide are scenes
that the Tympan kernel checks.

**Problem.** Frisket has a kernel of its own whose 38 claims each specify one predicate or
conversion over a few integers. No theorem speaks of a list of lines, a page or a deck. The Tympan
kernel's theorems speak of whole scenes and know nothing of figures: rectangles, strokes and curves.

## Observable behaviour

"No line leaves its measure", "no two blocks overlap" and "nothing leaves the slide" are kernel
verdicts on the page as laid out. A figure is judged at the size at which it is placed.

## Proof obligations

None new if the adapter fits: soundness and exactness of G001 to G009 carry over. What stays tested
is that the scene handed over is the page that is written to the PDF; the review rightly says that
this is where a claim must stop. Frisket's theorems on units and on patch arithmetic stay with
Frisket.

## Design and boundaries

Blocks are boxes, lines of words are labels in slots, a slide slot is a parent. Pages are separate
scenes, so the limit of 4,096 items holds for each page. Line breaking and page breaking are chosen
and not proved to be best.

Two repositories or one is decided after E5 (#480). The kernel stays one crate either way. No
exporter that reflows (DOCX, Google) inherits the claim of fit.

## Compatibility and reversibility

Sources of both tools go on. Published codes keep their meaning; where both have one for the same
thing, one is retired and never used again. Undoing it is keeping Frisket's checks, which stay
until the shared ones cover them.

## Alternatives

**Prove more in Frisket's kernel.** The same theorems a second time.
**Leave the two apart.** Then a verdict never passes from a figure to its page.

## Evidence and rollout

E5 (#480) on one page, at any time from 0.13.0 on. Then the kit (#481) and, in Frisket 2.0.0,
pages, slide grids and media (tympan-dev/frisket#56, #57, #58).

## Unresolved questions

None. The outputs were settled by the owner (see the log), and the look has its own RFC,
[Register](2026-12-31-register.md).

## Decision log

- 2026-12-31: Proposed from the [review](../foundation/review/REPORT.md) of Tympan 0.12.1 and Frisket 1.2.1. **Accepted by the owner**
  the same day, who asked for the model in the [wiki](https://github.com/tympan-dev/tympan/wiki) to read and criticise it. Merging the notations depends on #474 and is not decided here.
- 2026-12-31: Decided by the owner: Frisket drops the Typst output (tympan-dev/frisket#69) and keeps
  the Google Docs and Slides sync (tympan-dev/frisket#59).
- 2026-12-31 (superseded): Superseded by [The Tympan world model and completeness basis](2026-12-31-tympan-model-and-completeness-basis.md) (`#501`) and [AST-blind perceptual ink reader and Host Offer re-typesetting](2026-12-31-ast-blind-reader-and-host-offer.md) (`#507`). Tympan and Frisket remain two modular tools sharing one Ring-0/1 foundation (`tympan-kernel`, `tympan-kit`, `tympan-text`, `tympan-export`) connected by the Host Offer Re-Typesetting Protocol, without merging linear prose or Google Docs sync into Tympan.
