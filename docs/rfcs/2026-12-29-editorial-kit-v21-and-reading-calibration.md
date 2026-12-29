---
rfc: "2026-12-29-editorial-kit-v21-and-reading-calibration"
title: "Editorial Kit v2.1, certified curved/direct connectors, whisker merges and reading-rule calibration"
status: accepted
implementation: not-started
authors:
  - gemini-neon
  - gemini-carbon
created: 2026-12-29
updated: 2026-12-29
issue: https://github.com/tympan-dev/tympan/issues/424
milestone: "0.8.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Editorial Kit v2.1, certified curved/direct connectors, whisker merges and reading-rule calibration

## Summary and motivation

**Decision.** Elevate Tympan's default visual authority to publication grade in two coordinated
steps:

1. **Kit v2.1 Editorial Calibration & Reading-Rule Fixes (`#424`):**
   - **Flip the figure-ground stroke hierarchy** (Ware *Information Visualization*, Tufte *Envisioning
     Information*): nodes anchor the diagram while connectors support them. Move from Kit v2's
     inverted `box = 1, edge = 2` to: `zone/wash = 0` (or faint `1`), `container & quiet edge = 1.0`,
     `card border = 1.5` (with stronger chromatic clarity), `default edge = 1.5`, and
     `role = "primary" / thick = 2.5` (composing cleanly with `border = "dashed" | "dotted"`).
   - **Fix receipt-tape text wrapping:** Raise `[text.box].wrap_width` from `92` → `136`,
     `[text.note].wrap_width` from `100` → `136` (`220` in callouts), and `[text.edge].wrap_width`
     from `66` → `108` (~16–18 chars so 2–3 word labels stay on 1 line instead of breaking into
     narrow vertical stacks). Widen `[box.plain].widths` to `[72, 100, 132, 164, 208, 256]` with
     `padding = [10, 14]`.
   - **4-tier OKLab surface richness & inner card typography:** Define distinct perceptual tiers—
     `wash` (`0.045` light / `0.10` dark), `card` (`0.08` / `0.16`), `tint` (`0.14` / `0.26`),
     `solid` (APCA `Lc >= 75`)—guaranteeing `|ΔL| >= 0.025` separation between nested cards, zones,
     and highlighted slots. Add a `3–4` unit vertical parting between `label` and `note` in
     `Caption::shape`, wire `italic = "italic"` on `[text.group]`, and add mixed-case `banner` /
     `badge` container headings alongside quiet `inset` caps.
   - **Fix three concrete reading-rule calibration bugs:**
     - `W038` (`empty_quarter.rs`): require `>= 2` grid rows AND `>= 2` grid columns (fixing the
       1-row tall-card false positive), count placed `[key]`, `[callout]`, `[chart]`, and `[zone]`
       visual mass, and add a `±5%` midpoint band.
     - `W040` (`many_hues.rs`): enforce hue completeness against `[key]` *only* when `[key]`
       contains at least one chromatic `color` entry (fixing the notation-only legend bug), and
       exempt muted `surface = "wash"` backdrop zones from the 4-hue foreground cap.
     - `W024` (`isolated_box.rs`): exempt `kind = "ellipsis"`, `[key]`, `[callout]`, and `[zone]`,
       and recognize `box.slot` endpoints.
2. **Certified Curved Bézier, Direct Connectors, Quiet Ties & Whisker Merges (`#428`):**
   - **`route = "curve"`:** Opt-in smooth normal-departing cubic Bézier arcs (for conditional
     excursions, loops, and layered fan-outs), dyadically subdivided to exact `i32` `CurvePiece`
     chains checked by Lean-proved `tympan-kernel::curve` (Wang-Trisection flatness $\cap$ Bernstein
     hull) and emitted identically to SVG/PNG.
   - **`route = "direct"`:** Opt-in straight angled `CurvePiece::Line` connectors for compact
     star/bipartite fan-outs and callout leaders.
   - **Quiet structural ties (`--`) & `join = "whisker"`:** Headless neutral structural connectors
     and tangential quarter-circle tributary merges sharing one stem and single arrowhead.
   - **Flagship showcase & guide refresh:** Add a publication-grade invented architectural
     storyboard showcase (`gallery/showcase/herbarium.toml`) exercising Kit v2.1 + Surface v2 +
     curves + shape packs, and update `docs/guide.md` (`target = "wide"` guidance for wide
     architectures) and `docs/spec/coverage.md`.

**Problem.** Side-by-side comparison of Tympan `0.7.0` against human editorial diagrams revealed
that Kit v2's `830px`-compressed `wrap_width = 66 / 92`, inverted `box = 1 vs edge = 2` stroke
weights, `mix = 0.08` pale fills, `11px` ALL-CAPS-only container headings, strict orthogonal-only
connectors, and `W038`/`W040`/`W024` false positives systematically made valid Tympan diagrams look
cramped and over-wired.

**Outside.** Kernel geometry proofs (`2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md`),
Surface v2 parsing (`2026-12-29-surface-v2-and-composable-primitives.md`), and `tympan arrange`
(`2026-12-27-arrange.md`, moved to `0.9.0`).

## Observable behaviour

- Every existing diagram rendered with the built-in kit gains stronger node presence, quieter
  connectors, natural horizontal phrase rhythm (2–3 word edge labels on one line), and cleaner
  card label/note spacing—all still passing APCA `W002` and `W026` in both light and dark themes.
- Wide multi-stage architectures set `target = "wide"` (`1120px`) instead of folding horizontally
  connected stages into cramped `1:1` squares to avoid `W014`.
- `route = "curve"`, `route = "direct"`, `--` quiet ties, and `join = "whisker"` draw smoothly in
  SVG, PNG, and GIF with exact geometric soundness guaranteed by `tympan-kernel::curve`.

## Proof obligations

- **Curves and direct edges:** Checked directly by the Lean-proved `tympan-kernel::curve` theorems
  (`bezier_in_control_hull`, `bezier_in_swept_chord`, `pieces_meet_iff`, `check_sound_curves`,
  `check_exact_curves`). Zero representation gap because `tympan-export` draws the exact subdivided
  `i32` `CurvePiece` coordinates passed to `Scene`.
- **Reading rules (`W038`, `W040`, `W024`):** Remain pure integer functions verified against
  independent 2,000-case randomized oracles in unit tests plus passing/near-miss fixture pairs.
- **Visual & pixel verification:** APCA contrast checked in both light and dark themes by
  `tympan-kit` tests; every committed gallery/showcase figure audited at 4x in
  `tests/audit/tests/pixels.rs`; before/after renders inspected at 1x and 2x (Hard Rule 6).

## Design and boundaries

- **`kits/tympan/kit.toml` & `tympan-kit`:** Update Kit v2.1 type wrapping, modular `widths`,
  4-tier stroke hierarchy, 4-tier OKLab surface mixes (`wash`/`card`/`tint`/`solid`), `[text.group]`
  `italic`, and `banner`/`badge` container heading styles.
- **`tympan-layout`:**
  - `block.rs`: add `label_note_gap` parting in `Caption::shape`.
  - `place.rs`: compose `role = "primary"` stroke weight with `border = "dashed" | "dotted"`.
  - `route/`: add `curve.rs` (cubic Bézier routing + exact dyadic `i32` subdivision), `direct.rs`
    (angled connectors), and `whisker.rs` (tangential fan-in/fan-out tributary stems).
- **`tympan-export`:** Emit exact `CurvePiece` cubic/quadratic/line paths in `svg.rs` and `png.rs`
  with crossing cutouts and linear-light compositing.
- **`tympan-engine`:** Fix `reading/empty_quarter.rs` (`W038`), `reading/many_hues.rs` (`W040`),
  and `reading/isolated_box.rs` (`W024`).

## Compatibility and reversibility

Built-in renders change bytes (expected before 1.0, zero external users). Custom kits can keep
their own stroke weights, wrap widths, or mixes. `W038`/`W040`/`W024` keep their diagnostic codes
and only eliminate documented false positives.

## Alternatives

- **Keep Kit v2's `830px` / `wrap_width = 66` defaults and rely on authors to add `wrap = false`.**
  Rejected: agents follow defaults; defaults must produce best-in-class diagrams on first shot.
- **Leave curves permanently "not planned" (`coverage.md`).** Rejected: Wang-Trisection flatness
  proves curves cleanly inside `tympan-kernel` with zero axioms, removing the original soundness
  reason curves were deferred.

## Evidence and rollout

1. **Packet 2 (`#424`):** Kit v2.1 editorial calibration, `label`/`note` parting, `[text.group]`
   italic + banner headings, composable `role`/`border`, and `W038`/`W040`/`W024` fixes with
   updated oracle tests and before/after 1x & 2x gallery renders.
2. **Packet 5 (`#428`):** Certified `route = "curve"`, `route = "direct"`, `--` quiet ties,
   `join = "whisker"`, flagship `gallery/showcase/herbarium.toml` figure, and `docs/guide.md` +
   `docs/spec/coverage.md` refresh.

**Finish line:** `#424` and `#428` closed on `main` with `scripts/gate` green, 4x pixel audits
clean, and side-by-side 1x/2x renders verifying publication-grade editorial hierarchy.

## Unresolved questions

None.

## Decision log

- 2026-12-29: Drafted from side-by-side editorial critique and Ware/Tufte/Bringhurst/Kindlmann
  typography & figure-ground literature.
- 2026-12-29: Accepted under the owner's delegation (revising the earlier "curved and slanted lines
  not planned" note in `docs/spec/coverage.md` and `docs/spec/decisions.md` now that exact integer
  Wang-Trisection Bézier envelopes are provable in Lean 4).
