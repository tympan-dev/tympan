---
rfc: "2026-12-31-unified-checked-scene-and-kernel-closure"
title: "Unified CheckedScene, Euler zone closure, Voronoi label attribution, and Calibrate.lean live-caller gate"
status: accepted
implementation: partial
authors:
  - owner
  - antigravity
created: 2026-12-31
updated: 2026-12-31
issue: https://github.com/tympan-dev/tympan/issues/502
milestone: "0.13-M1: Unified Checked Scene & Kernel Closure"
supersedes:
  - "2026-12-31-fidelity"
superseded_by: []
blocked_on: []
---

# RFC: Unified `CheckedScene`, Euler zone closure, Voronoi label attribution, and `Calibrate.lean` live-caller gate

## Summary and motivation

**Decision.** Enforce Axiom **A1 (Zero Unchecked Ink)** and the geometric core of Axiom **A3
(Voronoi Attribution & Transverse Crossings)** in Milestone `0.13-M1`:

1. **Single Checked Choke Point & Local-Tangent Curve Crossings (`#502`, `#523`):** Promote
   `CurvePiece` segments, curved arrowheads, and `ShapeEnvelope` departures into
   `tympan_kernel::Scene` (`CheckedScene`). Delete `Line::draw_free` and
   `crates/tympan-engine/src/curve_check.rs`, re-check snapped curves and arrowheads inside
   `crates/tympan-engine/src/raster.rs`, verify at runtime that every painted `Op`'s control hull
   lies inside its checked `Scene` item, and **close kernel bug `#523`** so meeting curve pieces
   require $\ge 30^\circ$ along their **local tangent cones** (or bounded chord-deviation pieces),
   never merely between straight endpoint chords `p0 -> p3`.
2. **First-Class Kernel-Checked `SoftBackdrop` Euler Zones (`#503`):** Wire `[zone.*]` out of
   post-layout `zones.rs` into `global.rs` VPSC reservation and `CheckedScene` with proved member
   containment, **foreign-box (stranger) exclusion**, overlapping contour transversality
   ($\ge 30^\circ$), and honored `[zone.*].heading` placement (fixing the partial implementation of
   `2026-12-29-first-class-zones-and-oklab-paratext-docking.md`).
3. **Proved Voronoi & Leader Label Attribution (`#504`):** Prove and check that every floating label
   without an explicit leader or direct series-colour tie sits strictly closer to its bound target
   than to any non-incident foreign entity/edge by at least $\delta_{\text{attr}}$ (excluding the
   connector's own incident boxes and ancestors).
4. **`Calibrate.lean` Live-Property Gate (`#505`):** Mechanically fail `scripts/gate` /
   `scripts/proofs` if any public calibrated kernel entrypoint has zero non-test,
   non-`debug_assert!` production callers or if its return verdict is discarded.
5. **Zero Ignored Source Keys (`#463`):** Every parsed key either changes semantics or is refused
   at parse time.

**Evidence (2026-12-31 read-only audit):**
- `crates/tympan-layout/src/route/paint/line.rs:95-115` (`draw_free`) explicitly bypasses the
  checked scene (`/// Neither is an item of the checked scene.`), leaving `raster.rs::attempt()`
  blind to curve/arrowhead collisions created by pixel snapping.
- `crates/tympan-engine/src/curve_check.rs` attempts to check curves outside the kernel using an
  unproved `ENDPOINT_TOL = 16 * U` heuristic and emits `location: None` diagnostics.
- `crates/tympan-layout/src/scene/zones.rs` paints `[zone.*]` as post-layout z-layer `-1` `Op`s;
  `BoxKind::SoftBackdrop` has zero production emitters, `soft_backdrop_member_contained` has zero
  production callers, and `adaptive_scallop_hull_ok` is called only in `debug_assert!` (`scallop.rs:156`).

## Observable behaviour

- Curved routes (`route = "curve"` / `~>` / `join = "whisker"`) and direct connectors (`route = "direct"`)
  and their arrowheads are verified by `tympan_kernel::check` on both sub-unit and snapped pixel
  grids; a snap-induced curve collision now reports `X002` instead of silently emitting broken PNG/SVG.
- A `[zone.*]` enclosing a non-member (`t12-zone-foreign.toml`) either routes a truthful notched
  Euler contour excluding the stranger or fails with a geometry error naming the stranger box.
- Two overlapping `[zone.*]` regions (`t02-zone.toml`) keep both outlines traceable with transverse
  crossings ($\ge 30^\circ$) or fail with a geometry error.
- Ambiguous labels sitting nearly equidistant between two edges or scatter points fail with a
  Voronoi attribution geometry diagnostic naming both the target and the competing foreign item.
- `scripts/gate` prints `KERNEL_REACHABILITY ok: N/N calibrated functions live`.

## Proof obligations

All functions stay in `tympan-kernel` (`no_std`, no floats, no `as` casts, Charon/Aeneas-clean,
standard three Lean axioms only, calibrated in `proofs/Calibrate.lean`):

| Kernel Function | Lean Theorems (`proofs/Proofs/`) | Required Mutants (`Calibrate.lean`) |
|---|---|---|
| `check::check` (curves & heads) | `check_sound_curves_canvas`, `check_sound_curves_box`, `check_sound_curves_label`, `check_sound_curves_pair`, `check_sound_curves_heads`, `check_exact` extended | Skip curved head vs foreign box; allow acute `< 30°` curve pair; drop curve canvas check |
| `check::check` (shape departures) | `check_sound_shape_departures` wiring `slot_in_shape` & `port_departure_ok` | Skip `port_departure_ok`; accept inward cubic departure |
| `zone::euler_zone_contours_transverse` + `check::check` (`SoftBackdrop`) | `check_sound_soft_backdrop_members`, `check_sound_soft_backdrop_foreign`, `euler_zone_contours_transverse_spec`, `check_exact` extended | Skip stranger separation; accept collinear/occluded overlapping zone segments |
| `check::check_label_voronoi` | `check_label_voronoi_total`, `check_label_voronoi_sound`, `check_label_voronoi_exact` | Drop `delta_attr` margin; ignore foreign edge segments |

**Tested / trusted boundary:** `tests/audit/tests/pixels.rs` (4x pixel audit) continues to verify
that exported SVG/PNG ink stays within every checked `CheckedScene` rectangle/curve hull.

## Design and boundaries

- **`tympan-kernel` (Ring 0):** Owns extended `Scene` (`curves`, `curve_heads`, `SoftBackdrop`
  contours, `ShapeEnvelope` slots/ports, `voronoi_margin`), `admit`, `check`, and `check_merged`.
- **`tympan-layout` (Core):** Emits every curve, arrowhead, zone contour, and shape departure into
  `Scene`; reserves zone envelopes and `heading`/footer bands in `global.rs` VPSC constraints.
- **`tympan-export` / `tympan-engine` (Core):** `snapped_scene` snaps `CurvePiece` control points
  and curved arrowheads outward/monotonically so `raster.rs::attempt()` re-runs `tympan_kernel::check`
  over the complete snapped scene.
- **`scripts/`:** Live-caller reachability check parses `proofs/Calibrate.lean` and verifies every
  calibrated entrypoint is reachable from non-test, non-`debug_assert!` production code.

## Compatibility and reversibility

Figures that previously passed with a hidden curve collision, a zone swallowing a stranger, an
occluded overlapping zone, or an ambiguous label now fail cleanly with exact geometry diagnostics
and source `Loc`s. No false alarms may be introduced on the 56 committed figures. Existing `W018`
code number stays reserved forever (Hard Rule 7).

## Alternatives

- **Patch `curve_check.rs` and add an out-of-kernel `zone_check.rs`:** rejected because out-of-kernel
  checks cannot be proved over `Scene`, drift from `raster.rs` snapping, and invite bypasses.

## Evidence and rollout

Sequential/parallel packets in `0.13-M1`:
1. `#502` — Curves, curved arrowheads, and `ShapeEnvelope` departures in `CheckedScene`; delete
   `draw_free` and `curve_check.rs`.
2. `#503` — First-class `SoftBackdrop` Euler zones + contour transversality + `heading` (closes
   `#453`, `#461`, `#462`, completes `2026-12-29-first-class-zones-and-oklab-paratext-docking.md`).
3. `#504` — Voronoi label attribution margin in `tympan-kernel` (retires `W018`).
4. `#505` — `Calibrate.lean` live-caller gate in `scripts/gate`.
5. `#463` — Zero ignored source keys.

## Unresolved questions

Exact default value of `delta_attr` in `tympan-kit` (calibrated against the 56 committed figures
in `#504` so zero legitimate figures regress).

## Decision log

- **2026-12-31 (`#502`, under the owner's delegation):** Curves and outlines are in the scene, with
  these differences from the design above. A curve is an item of role `Curve`, whose rectangle holds all
  its ink, and an entry of `Scene.curved` with its two ends, pieces and heads; so the canvas rule and the
  exceptions hold for it as for any item, and there is no tolerance for where a line ends.
  `check_sound_curves_route`, `check_sound_curves_joined`, `check_sound_route_outline` and
  `check_sound_shape_slot` are proved besides the theorems listed. Two lines that share a contact may
  touch within four clearances of it, and have to have parted beyond. A crossing is judged along both
  pieces and not between their ends (`#523`): `transverse_crossing_sound` says so of every
  two chords of the pieces, which is what "local tangent cones" asks. The kernel is not given the convex
  parts of a shape, so `slot_in_shape` proves that no ink of the outline is in the slot, not on which
  side of it the slot is. That painted entries lie inside their checked items is asked at run time in
  the engine (`covered.rs`), of the figure and of each pixel grid, and a failure is I001; the backdrops
  of zones are excepted until `#503`, and so is the paper round a sequence's bars, which is no ink.
  G006 also covers the boxes a curve belongs to: it does not come back to one it joins, does not leave
  one it goes into, and does not run along the border of one round an end of it. The piece at the
  contact is excused from that and held to the outer side of its port by G009. The theorems are
  `check_sound_curves_own_box`, `_own_heads`, `_own_outline`, `_first_piece`, `_inward` and `_border`.

- **2026-12-31:** Accepted by the owner under $\mathcal{M}_{\text{tympan}}$ (`#501`, `#502`),
  superseding the kernel-check half of `2026-12-31-fidelity.md`.
