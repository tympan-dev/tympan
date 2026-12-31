---
rfc: "2026-12-29-certified-curves-and-connector-grammar"
title: "Certified curves in the kernel, de Casteljau labels, and unified connector grammar"
status: accepted
implementation: complete
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-29
issue: https://github.com/tympan-dev/tympan/issues/430
milestone: "0.10.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Certified curves in the kernel, de Casteljau labels, and unified connector grammar

## Summary and motivation

**Decision.** Close the remaining soundness and visual-grammar gap for curved and direct connectors
across two sequenced `0.10.0` issues (`#430` and `#431`):

1. **Certified curves inside `tympan-kernel::check` (`#430`):** Wire `curves: Vec<Curve>` directly
   into `tympan_kernel::Scene` so every curved and angled connector is certified by the Lean-proved
   kernel for `G006` (curve-crosses-box), `G007` (curve-crosses-label), and `G008`
   (curve-crosses-curve), replacing the partial post-check `pipeline::check_curves` shim. Pair this
   with exact de Casteljau normal-offset label placement that never falls back to a colliding
   position.
2. **Unified connector grammar (`#431`):** Replace fragile handle-length heuristics and corner-port
   hijacking with aspect-aware Hobby/Hermite cubics (backed by a kernel-pruned $12 \times 12$
   handle lattice), centroid-clipped `route = "direct"` rays gated by a proved integer incidence
   cone ($|\theta_n| \le 32^\circ$), and sibling fan-out grammar coherence.

**Problem.** Today (`v0.9.0`):
- `tympan-kernel` already proves exact integer Wang-trisection $L_\infty$ flatness, Bernstein
  control-hull containment, and 4-axis Helly SAT (`#423`), yet `tympan_kernel::Scene` still holds
  only orthogonal segments. `pipeline::check_curves` only checks canvas bounds and adjacent
  `pieces_meet`, leaving `G006`/`G007`/`G008` unchecked for curves—violating Hard Rule 1's spirit
  whenever a curve clips a box, label, or sibling curve.
- `route/paint.rs` places curved-edge labels around the chord midpoint rather than along the actual
  Bézier arc and falls back to the first candidate even when it collides with the curve stroke (as
  observed on gallery labels near curved edges).
- `route = "direct"` reuses orthogonal corner ports instead of clipping a center-to-center ray
  against the box boundary, producing acute off-normal slivers ($\approx 58^\circ$ off normal)
  between vertically or diagonally offset peers.
- `route/curve.rs` sizes cubic control handles from $0.44\,|\Delta x|$ alone, ignoring $|\Delta y|$,
  so steep or diagonal transitions kink near endpoints; meanwhile sibling fan-outs mix cubics and
  acute diagonals without visual grammar coherence.

**Outside.** Box/container proportion harmonization and L1 spine alignment
(`2026-12-29-proportion-harmonization-and-l1-alignment.md`), and first-class `[zone.*]` layout
reservation (`2026-12-29-first-class-zones-and-oklab-paratext-docking.md`).

## Proof obligations

### 1. Lean 4 (`tympan-kernel`, `proofs/Proofs/`, `proofs/Calibrate.lean`)

All kernel arithmetic stays exact `i32`/`i64` inside Charon/Aeneas with zero floats, zero `as`
casts, and zero axioms beyond `[propext, Classical.choice, Quot.sound]`:

1. **`scene_curve_box_sound`**: When `tympan_kernel::check` reports no `G006` for a `Curve` in
   `Scene.curves` and a solid `Box` in `Scene.boxes` (excluding the curve's own attached endpoint
   clearance windows), every rational point $C(t)$ ($t \in \mathbb{Q} \cap [0, 1]$) inflated by
   the curve half-stroke keeps at least `INK_GAP` clearance from the box's `ShapeEnvelope`.
2. **`scene_curve_label_sound`**: When `tympan_kernel::check` reports no `G007` for a `Curve` and
   any `Label` in `Scene.labels`, every rational point $C(t)$ inflated by half-stroke keeps at
   least `INK_GAP` clearance from the label rectangle.
3. **`scene_curve_curve_sound`**: When `tympan_kernel::check` reports no `G008` for two non-shared
   curves $C_1, C_2$ in `Scene.curves`, their strokes either keep at least `INK_GAP` separation or
   intersect strictly inside the proved $\ge 30^\circ$ transverse crossing cone (of the chords only until
   `#523`; of the curves all along since).
4. **`direct_incidence_cone_sound`**: For a direct segment with boundary tangent/normal components
   $(d_{\tan}, d_{\text{norm}})$ (`d_norm > 0`), the exact integer gate
   $$100 \cdot d_{\tan}^2 \le 39 \cdot d_{\text{norm}}^2$$
   implies $|\theta_n| = \arctan(|d_{\tan}| / d_{\text{norm}}) \le 31.98^\circ < 32^\circ$ with no
   overflow over admitted coordinates.

**Negative-control mutants (`proofs/Calibrate.lean`):**
- `skip_scene_curves`: omits `Scene.curves` in `check` -> kills `scene_curve_box_sound` and
  `scene_curve_label_sound`.
- `curve_label_zero_gap`: drops `INK_GAP` inflation on curve-label checks -> kills
  `scene_curve_label_sound`.
- `direct_cone_relaxed`: loosens `39` to `100` ($45^\circ$) -> kills `direct_incidence_cone_sound`.

### 2. Alloy 6 (`spec/ConnectorGrammar.als`)

Models port groups, sibling fan-out sets, and connector-family selection across `tympan-layout` and
`tympan-engine`:
- **`FanOutCoherence`**: All non-overridden sibling edges sharing a source or target port group
  select one consistent connector family (`Ortho`, `Cubic`, or `Direct`).
- **`DirectConeAdmitted`**: Every emitted `Direct` connector without an explicit author override
  attaches to a centroid-clipped boundary point and satisfies the $\le 32^\circ$ incidence cone.
- Calibrated in `bounded.toml` with 1 positive check, 1 satisfiability probe, and 2 negative-control
  mutants (`mixed_fanout_allowed`, `acute_direct_allowed`).

## Design

### Part A — Kernel-checked curves and de Casteljau labels (`#430`)

1. **`Scene.curves`:** Extend `tympan_kernel::Scene` with `curves: Vec<Curve>`, where each `Curve`
   carries its `edge` index, `start_box`, `end_box`, `half_stroke`, and piecewise `CurvePiece`
   sequence (`Line | Quad | Cubic`). `tympan_kernel::check` verifies:
   - Canvas containment and `pieces_meet` continuity;
   - `G006` against every non-endpoint `BoxKind::Solid` (and `SoftBackdrop` when `pass_edges = false`);
   - `G007` against every `Label` (both owned and foreign);
   - `G008` against every orthogonal `Segment` and non-shared `Curve`.
   Remove the partial `pipeline::check_curves` workaround so there is a single proved source of
   truth.
2. **Exact de Casteljau curve-label placement (`route/paint.rs`):**
   - Sample exact curve points $P(t)$ and tangents $T(t)$ via de Casteljau subdivision at
     $t \in \{0.50, 0.42, 0.58, 0.34, 0.66, 0.25, 0.75\}$.
   - Compute both unit-normal offsets $\pm n(t)$ at clearance $\text{half\_stroke} + \text{INK\_GAP}
     + \text{label\_pad}$ plus a small tangent slide when needed.
   - Validate every candidate directly through the kernel's curve-label and box-label checks.
   - Never fall back silently to a colliding position: if all candidates collide, emit an honest
     `G007` diagnostic and let the fix loop try widening the track, flipping side, or nudging the
     handle.

### Part B — Unified connector grammar (`#431`)

1. **Aspect-aware Hobby/Hermite cubics (`route/curve.rs`):**
   - Compute base handle length from both parallel and perpendicular spans between endpoint tangents:
     $$h = \operatorname{clamp}\!\left(\frac{44\,|d_\parallel| + 22\,|d_\perp|}{100},\; \max(14\,\text{u},\; 3\,L_{\text{head}}),\; \frac{62\,|d_\parallel|}{100}\right)$$
     using exact integer arithmetic.
   - When the default cubic trips a kernel `G006`/`G007`/`G008` obstacle check, search a bounded,
     deterministic $12 \times 12$ handle-scale lattice `(s_start, s_end)` pruned immediately by
     `tympan-kernel`, choosing the lowest-curvature clear candidate.
2. **Centroid-clipped `route = "direct"` rays:**
   - Intersect the ray from source center to target center with each endpoint's `ShapeEnvelope`
     boundary (with deterministic offset spacing for parallel multi-edges) instead of snapping to
     orthogonal corner ports.
   - Gate the resulting boundary incidence with `100 * d_tan^2 <= 39 * d_norm^2` ($|\theta_n| \le
     32^\circ$). Automatic routing upgrades steeper transitions to an aspect-aware cubic; an
     explicit `route = "direct"` that exceeds the cone reports a diagnostic with a tried fix
     offering `route = "curve"` or `route = "ortho"`.
3. **Fan-out grammar coherence:**
   - Group sibling edges leaving or entering the same port cluster and enforce a single connector
     grammar across the group (respecting per-edge explicit `route` overrides), eliminating mixed
     cubic + acute-diagonal fan-outs.

## Verification and rollout

- **Proofs:** `scripts/proofs` refreshes `proofs/claims.json` with all 4 new Lean theorems and 3
  killed mutants; `scripts/bounded` verifies `spec/ConnectorGrammar.als` and updates `bounded.json`.
- **Fixtures & pixel audit:** Add regression fixtures covering (a) a curved edge passing near a box
  and label (`G006`/`G007`), (b) a curved label resolved cleanly by de Casteljau normal placement,
  (c) a steep diagonal peer transition upgraded/clipped cleanly without acute corner slivers, and
  (d) a coherent multi-branch fan-out. Every fixture passes 4x pixel audit and `scripts/gate`.
- **Order:** `#430` lands immediately after `#429` (`priority/first`); `#431` follows `#430` so its
  handle lattice uses the kernel curve checker directly.

## Decision log

- **2026-12-29:** Accepted under the owner's standing delegation and explicit approval following the
  post-`0.9.0` alignment & geometry critique (tracking issues `#430` and `#431`, Milestone `0.10.0`).
