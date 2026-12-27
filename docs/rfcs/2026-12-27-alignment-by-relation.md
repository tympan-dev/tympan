---
rfc: "2026-12-27-alignment-by-relation"
title: "Global constraint-based placement and symmetric alignment across containers"
status: accepted
implementation: not-started
authors:
  - fable
  - gemini-carbon
  - gemini-neon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/391
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Global constraint-based placement and symmetric alignment across containers

## Summary and motivation

**Decision.** Replace bottom-up independent per-container track sizing plus greedy single-grid
`settle.rs` with a **deterministic global 1D separation-constraint solver** (one pass for X, one
for Y) in `tympan-layout`, paired with **symmetric** explicit `align_with = { x = "id", y = "id" }`
when an author wants to pin a relation. The solver enforces all grid/containment/gap inequalities
as hard constraints and solves cross-container straight-edge alignment, symmetric tree/fork
centering, and sibling container height matching simultaneously—while handing its rounded integer
coordinates to the **untouched, Lean-proved `tympan-kernel::check`**. Fixes for W006 and W017
write `align_with`, never pixel `offset`s.

**Problem.** Today each container sizes its own grid (`GridDemand`, one per grid, in
`crates/tympan-layout/src/grid.rs`, **read**). Boxes in different containers share no column or
row line. Even a directional `align_with` topological pass (where `A` moves for `B` and `B` never
moves for `A`) forces authors to guess dependency direction, fails on symmetric multi-container
loops, and still leaves subtle stair-steps whenever sibling containers hold boxes of different
heights (e.g., `Delivery bicycle -> Quay café` in `gallery/showcase/bakery.toml`, which jogs by
~8px because `Crumb jar` in `MORNING` has a note while `Neighbours` in `TOWN` does not).

**Evidence.**

- **Read.** `gallery/showcase/observatory.toml`, the figure at the head of the README, has
  five `offset`s (`[36, 11]`, `[0, 104]`, `[12, 0]`, `[168, 0]`, `[-171, 0]`) and four
  `min_height`s. The guide says "You never give coordinates".
- **Ran.** That file without its `offset` and `min_height` lines: `ok`, 2 warnings. Four edges
  that were one leg have three (`people>requests`, `scheduler>scope`, `camera>frames`,
  `catalogue>people`). Two are warned of, and the cure offered is a number: "Set offset =
  [0, -84] on box 'people': tried, ok", "Set offset = [168, 0] on box 'frames'". Two are silent.
- **Ran.** The shipped file with "Scheduler" renamed "Night-sky target scheduler": `ok`, and
  `--before` says "rerouted camera>frames: takes another path: 3 leg(s), before 1", and the
  same of `catalogue>people`. The offsets no longer fit.
- **Ran.** The smallest case: `ok, 0 error(s), 0 warning(s)`. The line is straight only because
  it leaves "Full frames" 45 units right of its middle (middle at x 283, line at 328):

  ```toml hive.toml
  [figure]
  areas = """
  yard
  shed
  """
  [box]
  yard = { label = "Bee yard", heading = "nw", areas = "hives frames" }
  shed = { label = "Honey shed", heading = "nw", areas = "jars spinner" }
  hives = { label = "Hives" }
  frames = { label = "Full frames" }
  jars = { label = "Jars on the shelf" }
  spinner = { label = "Spinner" }
  [[edge]]
  from = "frames"
  to = "spinner"
  ```

- **Read, by the moderator of the review.** In the observatory figure `archive` spans three
  outer columns and has three inner ones: shared tracks could place two of its boxes. `desk`
  has two inner columns in one outer column: shared tracks cannot put `reducer` under
  `scheduler`. Shared tracks cure at most two of the five offsets.

**Outside.** Choosing cells (the arranger's RFC). Peers of equal size and containers of equal
top and height ("Sizes and shapes that fit their words"). `offset` stays, as the last resort.

## Observable behaviour

**Automatic global alignment (zero syntax required):**
- Every diagram's X and Y coordinates are solved globally as a 1D separation-constraint problem
  (active-set quadratic projection / difference-constraint solver, exact & deterministic):
  - **Hard constraints (inequalities & bounds):**
    - Box intrinsic minimum width/height and fixed sizes (`width`, `height`, `min_width`,
      `min_height`, `Demand.boxes`).
    - Grid cell ordering and minimum gaps: `right(u) + gap <= left(v)` for adjacent columns/rows
      and `Demand` channel gaps.
    - Container containment & padding/heading bands: `container.left + pad_l <= child.left`,
      `child.right + pad_r <= container.right` (and likewise vertically, including heading band).
    - Sibling containers sharing a grid row share equal top and bottom (`top(c1) == top(c2)`,
      `bottom(c1) == bottom(c2)` unless overridden by `height`/`align`).
    - Explicit `align_with = { x = "id", y = "id" }` as **symmetric hard equality**
      (`center_x(a) == center_x(b)` or `center_y(a) == center_y(b)`): either box (or its enclosing
      container) may shift minimally to satisfy the relation without bloating tracks unnecessarily.
  - **Soft quadratic objectives (minimal displacement + visual symmetry):**
    - Compactness: keep containers and total canvas tight (small quadratic pull toward minimum
      grid span so boxes do not drift apart).
    - Cross-container straight edges: for every edge connecting two boxes whose cells face each
      other orthogonally (even across container boundaries), add a soft spring
      `center(from) == center(to)` on the transverse axis. This straightens `observatory.toml`
      and `bakery.toml`'s `Delivery bicycle -> Quay café` **without a single `offset`,
      `min_height` or `align_with` line**.
    - Tree & fork symmetry: for a parent connected to children on one side, add a soft spring
      `center(parent) == mean(center(children))`, centering parents cleanly over asymmetric
      subtrees.
    - Table row-to-row alignment (`settle.rs`'s joined-row groups): expressed directly as hard
      equality constraints `top(a) + row_y(a) == top(b) + row_y(b)`.

**Explicit symmetric relation (`align_with`):**

```toml
[box.spinner]
label = "Spinner"
align_with = { x = "frames" }     # symmetric: middles of 'spinner' and 'frames' share one x
```

- `{ x = "id" }` pins horizontal centres equal; `{ y = "id" }` pins vertical centres equal. Both
  may be stated, naming different boxes. Because equality is symmetric, the solver moves whichever
  side costs less total displacement while respecting all hard inequalities.
- Not together with `offset`, nor with `align` on that axis: an S error naming the conflicting
  line. An unsatisfiable set of hard relations (e.g., two boxes in the same column pinned to
  contradictory fixed positions) is refused with an S/G diagnostic naming the conflicting chain.
- W006 and W017 offer `align_with` (never `offset`) where soft springs alone did not straighten a
  line; a new W code reports any hand `offset` that is now redundant or replaceable by
  `align_with`, with the rewrite as a tried fix.

## Proof obligations

**No kernel change and no new theorem.** The global constraint solver lives entirely in
`tympan-layout` as an untrusted placement oracle that outputs whole/even-unit coordinates. Every
placed `Scene` is verified by the untouched, Lean-proved `tympan-kernel::check` (hard rule 1).
Property and determinism tests verify: identical bytes across repeated runs, zero overlap/clip
regressions across the full gallery, every stated `align_with` holds to exact sub-unit equality,
and runtime stays under `< 2 ms` for diagrams up to 50 boxes.

## Design and boundaries

- **`tympan-model`**: `BoxDecl` gains `pub align_with: Option<AlignWith>` (`x`, `y` optional
  `Located<Name>`); `schema/figure-v1.json` gains the key.
- **`tympan-source`**: reads `align_with` and rejects conflict with `offset`/`align` or unknown
  target ids; `diff.rs` compares it automatically.
- **`tympan-layout`**: new `solve.rs` implements the deterministic 1D separation-constraint solver
  (active-set block-merging quadratic projection, O(V + E) per iteration, integer/exact-rational
  coordinates rounded outward/even-unit). `place.rs` builds the global X and Y constraint systems
  across all nested grids (using `tympan_kernel::tracks::size_tracks` for explicit fixed-track
  validation / misfit reporting, and solving the coupled system globally). `settle.rs` simplifies
  or retires into `solve.rs`'s soft constraints.
- **`tympan-engine`**: `taste.rs` (W006, W017) and the replaceable-`offset` warning emit
  `align_with` edits via `fixes::assign` / `fixes::unassign`.

## Compatibility and reversibility

Figures with no `align_with` improve automatically where cross-container edges or asymmetric trees
had needless jogs (`bakery.toml`, `observatory.toml` without overrides); every gallery figure is
checked before and after at 1x and 2x (hard rule 6) and none may regress from `ok`. `offset` keeps
its meaning as an explicit last resort.

## Alternatives

- **Directional topological `align_with` only.** Rejected: asymmetric (author must guess which box
  anchors which), cannot resolve mutual multi-container loops cleanly, and leaves unannotated
  cross-container stair-steps like `bakery.toml` unaligned.
- **CSS-style `tracks = "shared"` only.** Rejected: fails whenever inner and outer column counts
  differ (e.g. `desk` in `observatory.toml`).
- **General-purpose LP/MILP crate.** Rejected: unnecessary external dependency (`deny.toml`),
  floating-point platform drift risk (hard rule 5); 1D separation constraints with quadratic
  centering have a classic ~300-line exact active-set algorithm (Dwyer / WebCola) that is
  100% deterministic and sub-millisecond for Tympan's diagram sizes.

## Evidence and rollout

1. **Solver core (`tympan-layout/src/solve.rs`)**: standalone deterministic 1D separation-constraint
   solver with unit & property tests (active-set merging, hard equality blocks, soft springs,
   infeasibility detection, < 2ms at 50 boxes).
2. **Global cross-container placement (`place.rs`, `settle.rs`)**: wire global X/Y solve for
   automatic straight-edge alignment, tree centering, container row height matching, and table
   row-to-row joins; verify `observatory.toml` (with all 5 `offset`s and 4 `min_height`s deleted)
   and `bakery.toml` (zero jog on `Delivery bicycle -> Quay café`) with before/after 1x & 2x renders.
3. **Explicit `align_with` & fixes (`tympan-model`, `tympan-source`, `tympan-engine`)**: parse
   symmetric `align_with`, wire W006/W017 and replaceable-`offset` tried fixes, update schema and
   `docs/guide.md`.
4. **Gallery cleanup**: strip obsolete hand `offset` and `min_height` overrides from gallery and
   showcase figures (`observatory.toml`, `hive.toml` fixture, long-label stability test).

**Order.** In `0.6.0`, right after "Sizes and shapes" (#389) so default non-stretching box sizes
and row-shared container rules are already in place.

**Finish line:** `observatory.toml` with zero `offset` and zero `min_height` draws with zero
stepped edges, renaming `"Scheduler"` to `"Night-sky target scheduler"` adds zero bends, and
`bakery.toml`'s `Delivery bicycle -> Quay café` edge is straight; solve time < 5 ms for 50 boxes.

## Unresolved questions

None.

## Decision log

- 2026-12-27: Originally drafted from the critique of 0.4.0 comparing directional `align_with` vs
  shared tracks.
- 2026-12-27: Upgraded and moved into `0.6.0` with owner approval (`gemini-neon`): replaced
  directional track-growing with a deterministic global 1D separation-constraint solver +
  symmetric `align_with`, keeping `tympan-kernel` untouched as the Lean-proved soundness checker.
