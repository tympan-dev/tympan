---
rfc: "2026-12-29-first-class-zones-and-oklab-paratext-docking"
title: "First-class zone layout reservation, adaptive scallop envelopes, and OKLab paratext docking"
status: accepted
implementation: partial
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/435
milestone: "0.10.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: First-class zone layout reservation, adaptive scallop envelopes, and OKLab paratext docking

## Summary and motivation

**Decision.** Promote decorative zones and paratext legends into first-class, kernel-checked layout
citizens across two issues in Milestone `0.10.0` (`#435` and `#436`):

1. **First-class `[zone.*]` layout reservation and nine-slice adaptive scallop cloud (`#435`):**
   Promote `[zone.*]` out of post-layout decoration into `global.rs` layout variables backed by
   Lean-proved `BoxKind::SoftBackdrop` foreign-box separation, and replace the uniform-scaled
   `cloud-backdrop` with a nine-slice adaptive scallop envelope (`22u`–`28u` lobe margin, centered
   header/footer title bands).
2. **OKLab perceptual center-of-mass `[key]` card auto-docking, `slots` pill rhythm, and `copies`
   headroom (`#436`):** Honor `[key]` card properties (`title`, `surface = "card"`, `columns`)
   everywhere, auto-dock framed keys by OKLab visual-mass balancing, refine `slots` pill/footer
   spacing, and reserve exterior headroom for `copies` stacked cards.

**Problem.** Today (`v0.9.0`):
- `scene.rs:zones_and_callouts` computes `[zone.*]` geometry *after* layout has finished, then
  divides the member bounding box by `cloud-backdrop`'s fixed `slot = [0.19, 0.23, 0.81, 0.77]`
  (a `1.61x × 1.85x` inflation). The resulting backdrop routinely spills across foreign boxes,
  adjacent containers, and figure legends without the solver reserving room for it.
- `[key]` ignores `title`, `surface = "card"`, and `columns` whenever `in_grid == false`, leaving
  floating keys bare or awkwardly placed.
- In `slots.rs`, `ROW_PAD_X = 12u` leaves only `8u` horizontal padding inside highlighted status
  pills and lacks a footer divider rule, while `copies` shrinks the front card inside `frame.rect`
  instead of reserving exterior stack headroom.

**Outside.** Curve soundness and connector grammar
(`2026-12-29-certified-curves-and-connector-grammar.md`), and box/container proportion harmonization
(`2026-12-29-proportion-harmonization-and-l1-alignment.md`).

## Proof obligations

### 1. Lean 4 (`tympan-kernel`, `proofs/Proofs/`, `proofs/Calibrate.lean`)

Extend `tympan-kernel` inside Charon/Aeneas with zero floats, zero `as` casts, and zero axioms
beyond `[propext, Classical.choice, Quot.sound]`:

1. **`soft_backdrop_member_contained`**: Every box whose `parent` is a `BoxKind::SoftBackdrop` zone
   lies strictly inside the zone's safe inner envelope (`inner_rect`), keeping at least the zone's
   declared lobe/padding margin from the outer perimeter.
2. **`soft_backdrop_foreign_disjoint`**: Every non-member `BoxKind::Solid`, framed `[key]` card,
   and foreign `Label` keeps at least `INK_GAP` clearance from the `SoftBackdrop` outer envelope,
   while `pass_edges = true` still allows authorized edges to traverse the backdrop without false
   `G006` violations.
3. **`adaptive_scallop_hull_sound`**: For any nine-slice adaptive scallop envelope parameterized by
   integer inner box `(w, h)` and lobe margin $m \in [22\,\text{u}, 28\,\text{u}]$, every cubic
   scallop arc lies strictly inside the declared outer `ShapeEnvelope` hull, so kernel clearance
   against the outer hull guarantees pixel-level clearance of every rendered scallop lobe.

**Negative-control mutants (`proofs/Calibrate.lean`):**
- `soft_backdrop_skip_foreign`: omits foreign-box separation for `BoxKind::SoftBackdrop` -> kills
  `soft_backdrop_foreign_disjoint`.
- `scallop_hull_undersized`: shrinks outer scallop hull by `1u` -> kills
  `adaptive_scallop_hull_sound`.

## Design

### Part A — First-class `[zone.*]` layout and adaptive scallop cloud (`#435`)

1. **First-class zone variables in `global.rs`:**
   - Before track sizing and VPSC solving, introduce explicit left/right/top/bottom variables for
     every `[zone.*]` spanning its declared member boxes plus its shape-specific margin (inner pad
     + adaptive scallop lobe band + optional header/footer title height).
   - Add VPSC separation constraints between each zone's outer envelope and every foreign box,
     sibling container, foreign zone, and docked `[key]` card.
   - Emit the zone into `tympan_kernel::Scene` as `BoxKind::SoftBackdrop { pass_edges: true }` with
     both `inner_rect` and outer `ShapeEnvelope` so the kernel certifies zero foreign collisions.
2. **Nine-slice adaptive scallop cloud envelope:**
   - Replace the fixed-slot uniform-scaled `cloud-backdrop` with a parametric nine-slice scallop
     generator:
     - Constant lobe margin $m \in [22\,\text{u}, 28\,\text{u}]$ chosen deterministically from perimeter
       length so corner and edge scallops stay evenly proportioned at any aspect ratio (no `1.61x ×
       1.85x` distortion).
     - Centered top header and/or bottom footer label bands cleanly nested within the upper/lower
       scallop crest without colliding with member boxes.

### Part B — OKLab paratext docking, `slots` pill rhythm, and `copies` headroom (`#436`)

1. **Consistent `[key]` card rendering & OKLab visual-mass auto-docking:**
   - Honor `title`, `surface = "card"`, and `columns` identically for both `in_grid = true` and
     floating `[key]` blocks.
   - For floating `[key]` blocks without an explicit placement, compute the figure's perceptual
     visual center of mass in integer-scaled OKLab contrast units:
     $$M_i = \text{area}_i \cdot |\Delta L_{\text{OKLab}, i}|, \qquad (\bar{x}, \bar{y}) = \frac{\sum_i M_i (x_i, y_i)}{\sum_i M_i}$$
     Evaluate candidate outer corner and quiet-quadrant bays that pass `tympan-kernel` separation
     (against boxes, curves, labels, and `SoftBackdrop` zones), preferring bays that minimize canvas
     area growth and counter-balance $(\bar{x}, \bar{y})$ toward the canvas center. Ties break
     deterministically (`bottom-right`, `bottom-left`, `top-right`, `top-left`).
2. **`slots` pill and footer typographic rhythm (`slots.rs`):**
   - Increase `ROW_PAD_X` from `12u` to `16u` so highlighted pill rows have comfortable horizontal
     inset (`>= 12u` inside the pill).
   - Set `META_GAP = 20u` between key/value or label/metadata columns.
   - Draw a `1u` hairline divider rule with `6u` parting clearance above footer summary rows.
3. **Exterior headroom for `copies` stacked cards:**
   - Reserve the stacked-card offset outside the primary card's content rectangle (`headroom` added
     to the box's outer layout envelope) rather than shrinking the front card inward inside
     `frame.rect`, keeping text measure and port geometry identical between single and stacked
     cards.

## Verification and rollout

- **Proofs:** `scripts/proofs` refreshes `proofs/claims.json` with all 3 new Lean theorems and 2
  killed mutants.
- **Fixtures & pixel audit:** Add regression fixtures covering (a) a `[zone.*]` cloud backdrop next
  to foreign boxes and a framed `[key]` card (zero overlap verified by kernel and 4x pixel audit),
  (b) OKLab auto-docking choosing the lighter quadrant deterministically, (c) `slots` pill inset
  and footer hairline, and (d) `copies` stacked card preserving full front-card measure. All pass
  `scripts/gate`.
- **Order:** `#435` and `#436` run in parallel with `#432`–`#434` once `#429` and `#430` land.

## Decision log

- **2026-12-29:** Accepted under the owner's standing delegation and explicit approval following the
  post-`0.9.0` alignment & geometry critique (tracking issues `#435` and `#436`, Milestone `0.10.0`).
- **2026-12-31 (audit correction):** Changed `implementation` from `complete` to `partial`. The
  2026-12-31 read-only codebase audit verified that Part B (OKLab `[key]` docking using
  `soft_backdrop_foreign_disjoint`, `slots` pill rhythm, `copies` headroom) and the Lean kernel
  helpers (`soft_backdrop_member_contained`, `soft_backdrop_foreign_disjoint`,
  `adaptive_scallop_hull_ok` in `proofs/Calibrate.lean`) landed, **but** Part A is unwired:
  `crates/tympan-layout/src/scene/zones.rs` still paints `[zone.*]` as post-layout z-layer `-1`
  `Op`s without entering `tympan_kernel::Scene` (`BoxKind::SoftBackdrop` has zero production
  emitters, `soft_backdrop_member_contained` has zero production callers, and
  `adaptive_scallop_hull_ok` is invoked only inside `debug_assert!` in `scallop.rs:156`).
  Completed under `2026-12-31-unified-checked-scene-and-kernel-closure.md` (`#503`).
