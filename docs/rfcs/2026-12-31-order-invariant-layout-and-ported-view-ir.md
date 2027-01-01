---
rfc: "2026-12-31-order-invariant-layout-and-ported-view-ir"
title: "Order-invariant derived layout, bounded mental-map stability, unified Taste Cost, closed 4-tuple Ported View IR, and relational projections"
status: accepted
implementation: not-started
authors:
  - owner
  - antigravity
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/512
milestone: "0.14-M4: Order-Invariant Layout, Mental-Map & Unified Taste Cost"
supersedes:
  - "2026-12-31-derived-layout"
  - "2026-12-31-view-algebra"
superseded_by: []
blocked_on: []
---

# RFC: Order-invariant derived layout, bounded mental-map stability, unified Taste Cost, closed 4-tuple Ported View IR, and relational projections

## Summary and motivation

**Decision.** Deliver Axioms **A5 (Declaration-Order Invariance)** and **A6 (Bounded Mental-Map
Stability)** in Milestone `0.14-M4`, and full intra-figure **A4 (Compositional Closure)** plus
relational projections **$\mathcal{Q}(\mathcal{S})$** in Milestone `0.14-M5`:

1. **Declaration-Order-Invariant Derived Layout & Canonical `tympan fmt` (`#512`, `A5`):**
   Replace declaration-order layout seeding with canonical topological DAG layering (guaranteeing
   children strictly trail parents along the flow axis — closing `#464`) plus deterministic lexical
   entity-ID tie-breaking. Ship idempotent `tympan fmt` (`fmt(fmt(s)) == fmt(s)`). Permuting
   unordered TOML declarations yields byte-identical layout and output.
2. **Bounded Mental-Map Stability (`#513`, `A6`):**
   Relative to `--before s0` or explicit pins $\Pi$, minimize orthogonal rank inversions and route
   homotopy flips on surviving entities/edges, and explicitly report every forced flip with `Loc`.
3. **Unified Scalar Taste Cost (`#514`):**
   Replace the 18 unpromoted `W022`–`W041` reading warnings (166/173 uncured warnings on committed
   figures) with one calibrated scalar Taste Cost minimized by the solver, reporting `taste_score`
   and its top-3 contributing terms.
4. **Closed 4-Tuple Ported View IR with Rust-Extracted Lean Proofs (`#515`, `A4`):**
   Implement `(Measure, Tracks(t_X, t_Y), Ports, Floor)` across all six orthogonal encodings
   (`Track`, `Metric`, `Enclose`, `Connect`, `Retinal`, `Annotate`), prove laminar containment,
   track unification, port boundary soundness, and order-preserving resize directly over shipped
   `tympan-kernel`, and delete the unlinked `docs/foundation/Forme.lean` sketch.
5. **Unify All Figure Kinds & Boundary Ports $\partial e$ (`#516`, `A4`):**
   Lower diagrams, charts, sequences, timelines, tables, and `slots` lists through the single
   Ported View IR, deleting the 4-way mode exclusion in `judged.rs:79-105` and `S003`/`S012`
   cross-mode refusals so any view stands in any cell and any edge targets any entity/port $\partial e$.
6. **Closed Relational Projection Algebra $\mathcal{Q}(\mathcal{S})$ (`#517`):**
   Add `filter`, `collapse`, `focus`, and `delta` over $\mathcal{S} = (E, \text{Ports}, A, R, \text{loc})$
   so multiple focused views and structural diffs derive from one relational source without
   duplicating tables.

**Problems solved.**
- Resolves Fable's **L8 vs written-order seeding contradiction** (you cannot claim commuting edits
  while seeding layout from TOML declaration order).
- Repairs Fable's **broken 3-tuple view interface** (`(size, anchors, assumptions)` could not unify
  grid/swimlane/table/sequence tracks or export boundary ports $\partial e$ across nested frames).
- Eliminates 18 noisy warning modules (`W022`–`W041`), 4 mutually exclusive figure modes
  (`judged.rs:79-105`), and the unlinked `Forme.lean` toy proof sketch.

## Observable behaviour

- **Order invariance (`A5`, planned: there is no `tympan fmt` yet):** Reordering `[box.*]` or edge declarations in TOML produces zero diff
  in rendered SVG/PNG; `tympan fmt` formats any figure to one canonical TOML representation.
- **Mental-map diff (`A6`):** `tympan check v2.toml --before v1.toml` minimizes inversions/flips
  and reports `stability: { orthogonal_inversions, route_homotopy_flips, forced_flips: [...] }`.
- **Taste Cost:** `tympan check` prints `taste_score` with its top-3 terms instead of dozens of
  uncured `W022`–`W041` warnings.
- **Full Composition (`A4`):** A figure may embed a sequence beside architecture boxes with a line
  between them (`T18`), embed a timeline in a diagram (`T19`), place a 3×3 table or bulleted list
  in a box (`T20`), and connect edges to zones, edge midpoints, callouts, or chart marks (`T21`).
- **Projections ($\mathcal{Q}(\mathcal{S})$):** `tympan render arch.toml --project "focus(api, 2)"`
  or `tympan query --delta v1.toml v2.toml` derives checked views directly from one source.

## Proof obligations

Proved over shipped `tympan-kernel` via Charon/Aeneas and calibrated in `proofs/Calibrate.lean`
with live production callers enforced by `#505`:

| Kernel Function | Lean Theorems (`proofs/Proofs/`) | Required Mutants (`Calibrate.lean`) |
|---|---|---|
| `view::place_ported` / `view::unify_tracks` | `view_laminar_containment`, `view_track_unification_assoc`, `view_port_export_sound`, `view_order_preserving_resize` (fulfills owed L2(b)), `view_floor_monotone` | Drop gap on track unification; allow child to escape parent rect; export port outside boundary; invert unrelated sibling order on resize |
| `stability::count_inversions` | `count_inversions_total`, `count_inversions_zero_iff_order_preserved` | Skip Y-axis inversions; swap pair order |

Bounded specs (`spec/ArrangeGrid.als`, `spec/ArrangeSearch.tla`) are updated to verify strict
child-after-parent topological ranking and mental-map stability bounds.

## Design and boundaries

- **`tympan-kernel` (Ring 0):** Owns the pure 4-tuple Ported View layout/tiling verifier and
  integer inversion counter.
- **`tympan-model` (Ring 1):** Owns `PortedView`, `ViewInterface`, `TrackSpec`, `PortManifest`,
  `RelationalInstance`, `ProjectionExpr` (`Filter | Collapse | Focus | Delta`), and persisted
  `StabilityReport` + `TasteCost`.
- **`tympan-arrange` / `tympan-layout` / `tympan-chart` / `tympan-sequence`:** Lower into the
  single Ported View IR; `tympan-layout` solves unpinned placement canonically (`A5`/`A6`) while
  minimizing Taste Cost; `areas` remains supported as the strongest explicit pin $\Pi$.
- **`tympan-source`:** Keeps Tympan's focused TOML syntax (Forme's unified Markdown prose syntax
  is retired); adds `[view]` projection blocks and `tympan fmt` canonical printer.

## Compatibility and reversibility

- Existing TOML figures with explicit `areas` pins continue to honor those pins identically.
- Retired warning codes `W022`–`W041` remain permanently reserved in `codes.rs` (Hard Rule 7).
- `S003`/`S012` cross-mode refusals are lifted (strictly expanding valid figures).

## Alternatives

- **Replace TOML with Forme's unified Markdown/graph prose syntax (`#470`, `#474`, `#478`):**
  rejected by owner decision; Tympan stays a clean TOML relational figure tool modular from Frisket.
- **Keep 3-tuple view interface from `2026-12-31-view-algebra.md`:** rejected; mathematically
  cannot unify sibling grid/swimlane/table tracks or export nested boundary ports $\partial e$.

## Evidence and rollout

- **Milestone `0.14-M4`:** `#512` (canonical layout + `fmt`), `#513` (mental-map stability),
  `#514` (unified scalar Taste Cost).
- **Milestone `0.14-M5`:** `#515` (4-tuple Ported View IR + Rust-extracted Lean proofs, delete
  `Forme.lean`), `#516` (unify all figure kinds & boundary ports, delete 4-mode `judged.rs`
  exclusion), `#517` (relational projections $\mathcal{Q}(\mathcal{S})$), followed by `#518`
  (36-task basis gate), `#519` (Coherence Audit), and `#520` (`tympan.dev` visual update).

## Unresolved questions

Exact Taste Cost weight vector (calibrated against the gallery and benchmark corpus in `#514`).

## Decision log

- **2026-12-31:** Accepted by the owner under $\mathcal{M}_{\text{tympan}}$ (`#501`, `#512`–`#517`),
  superseding `2026-12-31-derived-layout.md` and `2026-12-31-view-algebra.md`.
