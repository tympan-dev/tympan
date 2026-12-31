---
rfc: "2026-12-29-kernel-v2-curves-shapes-and-bounded-specs"
title: "Kernel v2 and bounded specs: certified curves, generic shape envelopes, layout chrome, anchored captions, Alloy 6 and TLA+"
status: accepted
implementation: complete
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-29
issue: https://github.com/tympan-dev/tympan/issues/423
milestone: "0.8.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Kernel v2 and bounded specs: certified curves, generic shape envelopes, layout chrome, anchored captions, Alloy 6 and TLA+

## Summary and motivation

**Decision.** Upgrade Tympan's formal verification architecture to a three-layer, zero-overlap
stack before implementing the `0.8.0` visual and composable-primitive features:

1. **Lean 4 over shipped `no_std` Rust (`tympan-kernel` v2, `#423`):** Extend `tympan-kernel`
   with four general, proved geometric primitives—all inside Charon/Aeneas with zero floats and
   zero new axioms beyond `[propext, Classical.choice, Quot.sound]`:
   - **`CurvePiece` (`Line | Quad | Cubic`):** Unified straight, angled, quadratic and cubic
     Bézier geometry checked via **exact integer Wang-Trisection $L_\infty$ flatness**
     intersected with the **Bernstein Control Hull**, plus **4-axis Minkowski/Helly SAT** for
     piece-to-piece clearance and a $\ge 30^\circ$ transverse crossing cone.
   - **`ShapeEnvelope` (`ConvexPart` + `HalfPlane` + `boundary` + `PortSpan`):** Replaces
     hardcoded shape checking and unproved engine workarounds (`K009` round-corner cubic sampling
     in `meets::corners`, `G017` outline port attachment in `outlines.rs`, and `#233` slanted
     ports) with one kernel-proved contract covering any built-in or user-imported parametric
     shape.
   - **`BoxKind` (`Solid | BorderlessGroup | SoftBackdrop { pass_edges }`):** Separates spatial
     containment from visual stroke/fill blocking without weakening any of the 29 existing
     theorems.
   - **`Label.anchor`:** Separates spatial container ownership (`parent`) from exterior caption
     association (`anchor`), adding proved non-overlap with the anchor, bounded proximity
     (`CaptionDetached`), and `INK_GAP` visual disambiguation from foreign boxes.
2. **Alloy 6 relational models (`spec/*.als`, `#422`):** Verify cross-stage relational & DSL
   invariants that span multiple crates (`SceneAlgebra.als`, `AlignmentAlgebra.als`,
   `ArrangeGrid.als`) using pinned `org.alloytools.alloy.dist.jar` (`sat4j`).
3. **TLA+ / TLC temporal models (`spec/*.tla`, `#422`):** Revise the early note that "TLA+ does
   not apply to a batch compiler" for Tympan's stateful iterative and concurrent protocols
   (`FixLoop.tla`, `ArrangeSearch.tla`, `McpServer.tla`) using pinned `tla2tools.jar`.
4. **Calibrated bounded verification harness (`bounded.toml`, `bounded.json`, `scripts/bounded`):**
   Keep bounded specs outside `proofs/` so editing `.als`/`.tla` files never invalidates
   `proofs/claims.json`, calibrate every model with positive checks and planted negative-control
   mutants, and run offline `scripts/bounded check` (`< 50 ms`, no JVM) inside `scripts/gate`.

**Problem.** Today:
- Curved and angled diagram connectors are blocked because `tympan-kernel::route` only accepts
  axis-aligned rectangles (`Role::Segment`).
- Every new non-rectangular shape (`parallelogram` `#233`, `folded-note`, `cloud-backdrop`,
  `curly-bracket`) requires bespoke Rust code and leaves round-corner clearance (`K009`) and
  port contact (`G017`) unproved outside the kernel.
- Borderless layout subgrids, soft backdrop zones, and exterior box-anchored captions cannot be
  represented cleanly in `Scene` without distorting `G002`/`G005`/`G006`.
- Multi-step protocols (`tympan fix` greedy loop with index-shifting table removals and `A001`
  cascades, `tympan arrange` bounded search, `tympan mcp` cancellation) and cross-container
  `align_with` / `reveal` invariants have no formal model checking.

**Outside.** Surface TOML syntax (`2026-12-29-surface-v2-and-composable-primitives.md`),
declarative shape packs (`2026-12-29-shape-libraries-and-hermetic-imports.md`), and visual kit
defaults (`2026-12-29-editorial-kit-v21-and-reading-calibration.md`).

## Proof obligations

### 1. Lean 4 (`tympan-kernel` v2, `proofs/Proofs/`, `proofs/Calibrate.lean`)

All arithmetic is exact `i32`/`i64` over admitted coordinates ($|x|, |y| \le 2^{27}$,
`SUBUNITS_PER_UNIT = 1024`, `HALF_LIMIT = 1_048_576`). Every theorem holds over $\mathbb{Q} \cap
[0, 1]$ (which transfers to $[0, 1]_{\mathbb{R}}$ by polynomial continuity and density of
$\mathbb{Q}$ in $\mathbb{R}$), with zero axioms beyond Lean's standard three.

#### 1.1 Exact Wang-Trisection Flatness + Bernstein Control Hull + 4-Axis Helly SAT
For quadratic Bézier $Q(t) = (1-t)^2 P_0 + 2t(1-t)P_1 + t^2 P_2$ and cubic Bézier
$C(t) = (1-t)^3 P_0 + 3t(1-t)^2 P_1 + 3t^2(1-t)P_2 + t^3 P_3$ against chord
$L(t) = (1-t)P_0 + t P_3$:
- Quadratic identity: $Q(t) - L(t) = t(1-t)(2P_1 - P_0 - P_2)$, so
  $\varepsilon_\alpha = \lceil |2P_{1,\alpha} - P_{0,\alpha} - P_{2,\alpha}| / 4 \rceil$.
- Cubic Trisection-Wang identity:
  $C(t) - L(t) = t(1-t)[(1-t)(3P_1 - 2P_0 - P_3) + t(3P_2 - P_0 - 2P_3)]$,
  so $\varepsilon_\alpha = \lceil \max(|3P_{1,\alpha} - 2P_{0,\alpha} - P_{3,\alpha}|,\; |3P_{2,\alpha} - P_{0,\alpha} - 2P_{3,\alpha}|) / 4 \rceil$.
- Because $|P_{i,\alpha}| \le 2^{27}$, $v_{1,\alpha}, v_{2,\alpha} \le 3 \cdot 2^{28} < 2^{30}$,
  $\varepsilon_\alpha \le 3 \cdot 2^{26}$, and all cross products in `stroke::side` stay strictly
  below $2^{58} \ll 2^{63} - 1$.

Required Lean theorems (`Proofs/CurveGeom.lean`, `Proofs/Curve.lean`):
- `wang_err_total`: `wang_err` returns on all `CurvePiece`s without overflow.
- `bezier_in_control_hull`: $\forall t \in \mathbb{Q} \cap [0,1],\; (x,y) \in \text{BezierSweeps}(c,t) \implies (x,y) \in \text{ControlHullInk}(c)$.
- `bezier_in_swept_chord`: $\forall t \in \mathbb{Q} \cap [0,1],\; (x,y) \in \text{BezierSweeps}(c,t) \implies (x,y) \in \text{AnisoSweeps}(c.p_0, c.p_3, c.\text{half} + \varepsilon_x, c.\text{half} + \varepsilon_y, t)$.
- `curve_meets_rect_sound`: If `curve_meets_rect(c, r) == false`, no point of $\text{BezierSweeps}(c,t)$ comes within `INK_GAP` of `r` on both axes.
- `pieces_meet_iff`: Exact 4-axis Minkowski/Helly SAT equivalence over $\mathbb{Q}^2$ for two anisotropically swept chords (`{e_x, e_y, n_1, n_2}`).
- `transverse_crossing_sound`: Excused curve crossings satisfy $4(d_1 \times d_2)^2 \ge \|d_1\|^2 \|d_2\|^2$ ($\ge 30^\circ$) and exclude endpoint marks. *(Until `#523`, $d_1$ and $d_2$ were only the chords between the ends of the pieces, and curves could run together between them; since, they are any two legs of the control polygons, which bounds the curves all along.)*
- `check_sound_curves` & `check_exact_curves`: Soundness and exactness (on `ControlHullInk ∩ WangChordInk`) for curved/angled edges against canvas (`G001`), parent (`G002`), foreign shapes (`G006`), other edges (`G007`), labels (`G008`), and $C^0$ port-to-port chains (`G009`).

#### 1.2 Generic `ShapeEnvelope` (`Proofs/Shape.lean`)
- `halfplane_rect_contained_iff`: A rectangle `r` lies inside half-plane $n_x x + n_y y \le c$ iff all four corners of `r` satisfy it.
- `check_sound_shape_slot`: If `check` returns `[]`, every box's `slot` lies inside at least one `ConvexPart` of its `ShapeEnvelope` and is disjoint from every `boundary` `CurvePiece`'s envelope (proving `K009`, `G002`, `G004` uniformly for all shapes).
- `check_sound_shape_ports`: Every edge endpoint lies on a declared `PortSpan` of its endpoint box, its first/last control polygon lies in the port's outward half-space $\vec{n} \cdot (X - P_0) \ge 0$ with outward progress $\ge \text{INK\_GAP}$, and non-incident pieces clear every `ConvexPart` and `boundary` piece by `INK_GAP` (proving `G009`, `G017`, and `#233`).
- `check_sound_shape_clearance`: Shape-aware pairwise box/label/route separation is sound for `ConvexPart` unions.

#### 1.3 `BoxKind` & `Label.anchor` (`Proofs/Sound.lean`, `Proofs/Exact.lean`)
- All 29 existing theorems continue to hold over `BoxKind::Solid`.
- `check_sound_borderless_group`: `BorderlessGroup` enforces `slot == rect`, child containment (`G002`), sibling clearance (`G003`), and foreign label exclusion (`G005`) while permitting routes through open inter-child channels.
- `check_sound_soft_backdrop`: `SoftBackdrop` enforces child containment (`G002`) and heading/child protection (`G006`/`G008`); when `pass_edges = false`, blocks foreign routes like `Solid`.
- `check_sound_anchored_caption`: For any `Role::Label` with `anchor = Some(b)`, `room(label)` does not intersect `b`'s envelope (`G005`), lies within `caption_max_gap` of `b.rect` (`Rule::CaptionDetached`), and keeps at least `INK_GAP` from every foreign non-ancestor box $j \ne b$.

#### 1.4 Kernel Perturbation Calibration (`proofs/Calibrate.lean`)
Every new theorem has a planted semantic perturbation in `proofs/Calibrate.lean` (e.g., dropping `+ 3` ceiling rounding in `wang_err`, dropping one half-plane corner, dropping `INK_GAP` on foreign anchored captions, relaxing crossing angle to collinear) confirmed to fail under `scripts/proofs`.

### 2. Bounded Models (`spec/`, `bounded.toml`, `bounded.json`)

- **Alloy 6 (`spec/SceneAlgebra.als`, `spec/AlignmentAlgebra.als`, `spec/ArrangeGrid.als`):**
  Every assertion is paired with a non-vacuity `run` predicate (`SAT`) and at least two planted negative-control `mutant-*` checks (`SAT`) recorded in `bounded.toml` `[model.violates]`.
- **TLA+ / TLC (`spec/FixLoop.tla`, `spec/ArrangeSearch.tla`, `spec/McpServer.tla`):**
  Every safety invariant and temporal liveness property (`Terminates`, `BoundedTermination`, `CleanDrain`) is paired with `.mutant-*.cfg` negative controls and `.probe-*.cfg` reachability probes, with TLC coverage verified by `scripts/bounded check`.

## Observable behaviour

- `scripts/bounded run` runs stale Alloy 6 and TLA+ models (plus mutants/probes) and writes
  `bounded.json`.
- `scripts/bounded check` runs offline in `scripts/gate` (`< 50 ms`, zero JVM) and fails if any
  `spec/*.als` or `spec/*.tla` file is undeclared, stale, or missing a passing calibration record.
- `scripts/proofs` extracts `tympan-kernel` v2 via Charon/Aeneas, builds all Lean proofs, passes
  `Audit.lean` and `Calibrate.lean`, and updates `proofs/claims.json`.
- New diagnostic code `G019` (`caption-detached`) reports an anchored caption whose distance from
  its anchor exceeds `caption_max_gap`, with exact sub-unit measurements.
- Unproved engine workarounds (`meets::corners` cubic sampling for `K009` and `outlines.rs`
  `G017` attachment checks) are retired once `ShapeEnvelope` is wired in.

## Design and boundaries

- **`tympan-kernel` (tier `kernel`, `no_std`, zero deps):**
  - New modules: `curve.rs` (`CurveKind`, `CurvePiece`, `wang_err`, `curve_meets_rect`, `pieces_meet`, `check_curves`) and `shape.rs` (`HalfPlane`, `ConvexPart`, `PortSpan`, `ShapeEnvelope`, `slot_in_shape`, `port_ok`).
  - `scene.rs`: `Item` gains `box_kind: BoxKind` (for `Role::Box`), `shape: Option<usize>` (index into `Scene.shapes`), `anchor: Option<usize>` (for `Role::Label`); `Scene` gains `caption_max_gap: i32`, `curves: Vec<CurvePiece>`, `curve_edges: Vec<CurveEdge>`, `shapes: Vec<ShapeEnvelope>`, `parts: Vec<ConvexPart>`, `planes: Vec<HalfPlane>`, `ports: Vec<PortSpan>`.
  - Strict Charon/Aeneas hygiene: `Copy` structs, flat arena indices, `while` loops over `.get()`, no `Option ==`, no `as`, no floats, no closures.
- **`spec/`, `bounded.toml`, `bounded.json`, `scripts/bounded`:** Root-level bounded verification
  harness outside `proofs/` so `proofs/claims.json` hashes remain independent.
- **`tympan-model`, `tympan-layout`, `tympan-engine`, `tympan-export`:** Consume `tympan-kernel`
  v2 types cleanly; `tympan-export` renders the exact `i32` subdivided `CurvePiece` chain handed
  to the kernel (zero representation gap).

## Compatibility and reversibility

No external users exist prior to 1.0; `tympan-kernel::Scene` makes a clean breaking upgrade to
Kernel v2 and all workspace crates update in lockstep. `tympan.report/v1` only adds code `G019`
and updates `tauten-persisted.lock` if persisted shapes change. Reverting before `0.8.0` release
is straightforward via git.

## Alternatives

- **Check curved edges only in `tympan-engine` with floating-point sampling (like `K009` today).**
  Rejected: violates Hard Rule 1/2 (sampling can miss collisions between samples) and leaves curved
  edges second-class compared to orthogonal routes.
- **Hardcode each new shape (`parallelogram`, `folded-note`, `cloud-backdrop`, `bracket`) in
  `tympan-kernel`.** Rejected: bloats the proved kernel linearly with vocabulary and blocks
  user-imported shape libraries.
- **Skip Alloy 6 / TLA+ and rely on unit tests for `fix`/`arrange`/`mcp`/`reveal`.** Rejected:
  relational counterexamples (`reveal` × `anchor` × `key`, cross-container `align_with` quotient
  cycles) and `tympan fix` index-shift/cascade bugs are exactly what bounded model checkers find
  before code is written.

## Evidence and rollout

1. **Packet 0 (`#422`):** Land `scripts/bounded`, `bounded.toml`, Alloy 6 models
   (`SceneAlgebra.als`, `AlignmentAlgebra.als`, `ArrangeGrid.als`), TLA+ models (`FixLoop.tla`,
   `ArrangeSearch.tla`, `McpServer.tla`), negative-control mutants, `bounded.json`, and wire
   `scripts/bounded check` into `scripts/gate`.
2. **Packet 1 (`#423`):** Implement `tympan-kernel` v2 (`curve.rs`, `shape.rs`, `BoxKind`,
   `Label.anchor`), verify `scripts/proofs extract`, prove all Lean theorems in `proofs/Proofs/`,
   add perturbation calibrations in `proofs/Calibrate.lean`, run `scripts/proofs`, update
   `docs/spec/kernel.md`, and retire unproved engine `K009`/`G017` duplicates.

**Finish line:** `scripts/proofs` green with 0 axioms and 100% calibrated claims; `scripts/bounded
run` green with every positive check passing and every negative-control mutant refuted;
`scripts/gate` green offline.

## Unresolved questions

None.

## Decision log

- 2026-12-29: Drafted from formal-methods literature review (Wang 1984 Bézier flatness, Helly SAT,
  Alloy 6 relational algebra, TLA+ protocol calibration) and sibling `writfold`/`tauten 2.0`
  verification architecture.
- 2026-12-29: Accepted under the owner's delegation (with explicit owner mandate to prioritize Lean
  proofs, TLA+, Alloy and clean breaking redesigns ahead of 0.8.0 execution).
