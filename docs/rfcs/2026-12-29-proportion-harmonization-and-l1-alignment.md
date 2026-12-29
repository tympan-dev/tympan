---
rfc: "2026-12-29-proportion-harmonization-and-l1-alignment"
title: "Proportion harmonization, fit containers, and bounded L1 spine alignment"
status: accepted
implementation: not-started
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-29
issue: https://github.com/tympan-dev/tympan/issues/432
milestone: "0.10.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Proportion harmonization, fit containers, and bounded L1 spine alignment

## Summary and motivation

**Decision.** Raise Tympan's typographic proportions, container framing, and multi-edge spine
alignment to publication grade across three issues in Milestone `0.10.0` (`#432`, `#433`, `#434`):

1. **Aspect-aware wrapping, `slots` tier snapping, and peer harmonization (`#432`):** Use
   aspect-aware Knuth–Plass DP line breaking ($W/H \in [1.6, 2.3]$), snap `slots` cards onto the
   kit's modular width tiers with a $W/H \ge 0.72$ aspect floor, and harmonize peer-group widths
   and heights within a $1.4\times$ ratio band (Müller-Brockmann modular grid discipline).
2. **Shrink-wrapped (`fit`) container defaults and $2:3$ optical vertical margins (`#433`):** Stop
   unconditionally stretching containers to the tallest track peer, stretching only paired sibling
   containers within $1.4\times$, and distribute spare container height $2/5$ top / $3/5$ bottom.
3. **Multi-slot QP springs and bounded branch-and-bound L1 spine straightening (`#434`):** Fix the
   `global.rs` spring-bucketing bug that drops multi-slot edges, and add a bounded ($\le 128$ VPSC
   solves) Brandes–Köpf-seeded L1 spine-straightening search verified by `spec/AlignmentSearch.tla`.

**Problem.** Today (`v0.9.0`):
- `kit.toml` `[box.plain]` fits `112u` text inside a `144u` tier while `wrap_width = 136u`,
  creating a `(112u, 136u]` dead-zone where single-line boxes become wide `4.3:1` planks while
  adjacent stacked siblings jump awkwardly between modular tiers (`112u` vs `144u`).
- `slots` boxes bypass `kit.plain.widths` entirely, producing skinny high-aspect cards next to
  modular peers.
- Containers unconditionally stretch to the tallest item in their track (`place.rs`) and pin
  children to the top (`W_INNER_TOP = 4`), leaving empty bottom dead air.
- `global.rs` buckets straight-edge springs by `(owner, side_key)` without `slot_row`, silently
  dropping multi-slot edge springs and introducing avoidable `32u` Z-jogs on clean pipelines (such
  as multi-slot dispatch cards in `gallery/showcase/foundry.toml`).

**Outside.** Kernel curve checking and connector grammar
(`2026-12-29-certified-curves-and-connector-grammar.md`), and first-class `[zone.*]` layout
reservation (`2026-12-29-first-class-zones-and-oklab-paratext-docking.md`).

## Proof obligations

### 1. Alloy 6 (`spec/ProportionHarmonization.als`)

Models box natural minimums, modular kit width tiers, peer-group harmonization, and container fit
policies:
- **`MonotoneMinimums`**: Harmonization never reduces any box's width or height below its measured
  text/slot minimum (`G001`/`G005` safety).
- **`HarmonizeIdempotent`**: Applying peer-group harmonization twice produces the exact same sizes
  as applying it once.
- **`BoundedRatioBand`**: Harmonization never merges peers whose natural sizes differ by more than
  the $1.4\times$ ratio band (preventing a compact badge from inflating to match a banner).
- **`FitContainerSafe`**: Every `fit` container strictly encloses all its children plus padding and
  header; sibling stretch applies only when natural heights are within $1.4\times$.
- Calibrated in `bounded.toml` with 1 positive check, 1 satisfiability probe, and 2 negative-control
  mutants (`shrink_below_min`, `unbounded_peer_stretch`).

### 2. TLA+ / TLC (`spec/AlignmentSearch.tla`)

Models the bounded branch-and-bound L1 spine-straightening solver over VPSC solves:
- **`BudgetBounded`**: `solves <= 128` at every reachable state.
- **`FeasibilityPreserved`**: Every accepted incumbent satisfies all hard track/box separation
  constraints (`G002`/`G003`/`G004`).
- **`IncumbentMonotone`**: Each incumbent update strictly improves the lexicographic triple
  `(bent_spines, l1_displacement, qp_energy)`.
- **`DeterministicTieBreak`**: Equal-cost candidates break ties strictly by canonical node/edge ID
  order.
- **`Termination`** (liveness): `<> (phase = "Done")` under weak fairness.
- Calibrated in `bounded.toml` with 1 positive run, 1 reachability probe, and 2 negative-control
  mutants (`budget_unbounded`, `accept_worse_incumbent`).

## Design

### Part A — Aspect-aware wrapping, `slots` tiers, and peer harmonization (`#432`)

1. **Aspect-aware Knuth–Plass DP (`tympan-text`):**
   - Evaluate candidate wraps across the kit's modular width tiers rather than a single rigid
     `wrap_width`.
   - Minimize a deterministic integer cost combining Knuth–Plass raggedness badness with an aspect
     penalty outside $W/H \in [1.6, 2.3]$ (eliminating the `(112u, 136u]` plank dead-zone).
2. **`slots` modular tier snapping (`tympan-layout`):**
   - Snap `slots` boxes onto the kit's `widths` tiers (or next modular step above natural minimum),
     enforcing an aspect floor $W/H \ge 0.72$ so multi-row record cards stay visually balanced
     against plain peers.
3. **Müller-Brockmann peer-group harmonization (`tympan-layout`):**
   - Group siblings in the same column stack (for width) or parallel row peers (for height),
     excluding boxes with explicit `size = [w, h]`.
   - Within each peer group, harmonize boxes whose natural widths (or heights) lie within $1.4\times$
     to the maximum modular tier in that band; boxes outside $1.4\times$ remain in their own size
     class.

### Part B — Fit containers and $2:3$ optical vertical rhythm (`#433`)

1. **Default `fit` container sizing (`place.rs`):**
   - Containers default to shrink-wrapped height matching their children, header, and kit padding.
   - Paired sibling containers occupying the same row band stretch to a shared height only when
     their natural heights are within $1.4\times$ (or when explicitly requested).
2. **Optical $2:3$ vertical margin distribution:**
   - When a container has spare vertical space $\Delta h > 0$ (from sibling pairing or an explicit
     height), distribute $\lfloor 2 \Delta h / 5 \rfloor$ above and $\Delta h - \lfloor 2 \Delta h /
     5 \rfloor$ below, rounding outward to whole units so text baselines remain integer-aligned.

### Part C — Multi-slot QP springs and bounded L1 spine alignment (`#434`)

1. **Multi-slot spring key fix (`global.rs`):**
   - Include `slot_row` in the straight-edge spring bucket key `(owner, side_key, slot_row)` so
     edges leaving distinct rows of a `slots` box retain independent alignment springs instead of
     colliding on `(owner, side_key)` and being dropped.
2. **Bounded branch-and-bound L1 spine straightening (`global.rs`):**
   - Generate deterministic initial alignment seeds from Brandes–Köpf extremal biases (top-left,
     top-right, bottom-left, bottom-right) plus the primary flow spine.
   - Run bounded branch-and-bound over at most `128` VPSC solves, adding hard equality/alignment
     constraints on candidate spine edges and pruning whenever the lower bound on `(bent_spines,
     l1_displacement)` cannot beat the current incumbent.
   - Verify every incumbent preserves all hard kernel clearances before committing coordinates.

## Verification and rollout

- **Bounded specs:** `scripts/bounded` verifies `spec/ProportionHarmonization.als` and
  `spec/AlignmentSearch.tla` (both positive and negative mutants) and updates `bounded.json`.
- **Fixtures & showcase check:** Add regression fixtures for (a) `(112u, 136u]` plank elimination,
  (b) `slots` tier snapping and peer harmonization, (c) `fit` container framing with $2:3$ optical
  vertical margins, and (d) elimination of the `32u` multi-slot Z-jog in `foundry.toml`. Before/after
  renders at 1x and 2x verified via 4x pixel audit and `scripts/gate`.
- **Order:** `#432`, `#433`, and `#434` can proceed in parallel after `#429` (`#432` and `#433`
  settle box/container sizes before final tuning of `#434`).

## Decision log

- **2026-12-29:** Accepted under the owner's standing delegation and explicit approval following the
  post-`0.9.0` alignment & geometry critique (tracking issues `#432`, `#433`, `#434`, Milestone
  `0.10.0`).
