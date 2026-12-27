---
rfc: "2026-12-27-settled-rules-in-the-kernel"
title: "Settled collision rules in the kernel: own-route heads, snapped merges and strokes on boxes"
status: accepted
implementation: not-started
authors:
  - gemini-carbon
  - fable
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/394
milestone: "0.7.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Settled collision rules in the kernel: own-route heads, snapped merges and strokes on boxes

## Summary and motivation

`tympan-kernel` (`docs/spec/kernel.md`, **read**) proves soundness, completeness, exactness and
totality over `Scene` (`T0` to `T6`, `T8`). Because Charon and Aeneas restrict kernel Rust
(`AGENTS.md` Hard Rule 3, **read**), three true collision rules were later written outside the
kernel in `tympan-engine` and `tympan-sequence`, where they are tested only:

1. **A head over its own route.** `edge_overlap` (`crates/tympan-kernel/src/route.rs`, **read**)
   compares different edges only (`!same_index(other.edge, item.edge)`). An arrowhead covering a
   bend or earlier leg of its own line (`#305`) is caught only by `meets::heads`
   (`crates/tympan-engine/src/meets.rs`, **read**) during snapped raster checks!
2. **Boxes or labels merging on the pixel grid.** Half-open `Rect`s that snap to share an edge have
   `geom::intersects == false`, so `raster::merged` (`crates/tympan-engine/src/raster.rs`,
   **read**) checks outside the kernel that parted boxes and labels do not come to touch.
3. **Sequence lines against boxes and lifelines.** `check_strokes`
   (`crates/tympan-kernel/src/stroke.rs`, **read**) checks `Stroke`s against `canvas`, `parent`
   and `Label`s only, leaving `"tested_only": ["G006", "G009"]` on every sequence report
   (`crates/tympan-engine/src/pipeline.rs`, **read**; `docs/rfcs/2026-12-23-sequence.md`).

Meanwhile `T7` (`decimal_roundtrip`, `kernel.md`) sits unproved on ASCII formatting, and
`tests/audit/tests/pixels.rs` (**read**) does not yet run over every committed figure.

**Decision.** Run `tests/audit/tests/pixels.rs` over every figure committed in the repository, the
fixtures of the other RFCs of this set included, and over sequences and timelines; move own-route
mark
clearance, snapped-merge detection, and stroke-against-box plus stroke-endpoint checks into
`tympan-kernel` with Lean proofs; delete the engine copies and empty `tested_only`; drop `T7` from
Lean in favour of a property test. Reading rules (#392) stay outside Lean permanently.

An issue alone is not enough because kernel types, rules and theorem schedules require an RFC with
proof obligations first (`docs/rfcs/README.md`).

## Observable behaviour

- `tympan check` reports `G009` (`route-broken`) at 1x whenever an edge's arrowhead (`Role::Mark`)
  touches or overlaps a non-incident leg or bend of its own route, and `X002` when snapping causes
  that overlap or merges two parted boxes/labels.
- Sequence reports in `tympan.report/v1` carry `"tested_only": []` under `sequence` (keeping the key
  for schema `v1` compatibility, P18). Any bug in `tympan-sequence` that places an arrow across a
  note/participant box or off its lifeline/bar is caught by `tympan-kernel::check` as `G006`/`G009`.

## Proof obligations

All kernel code obeys the Charon/Aeneas subset (`no_std`, owned `Vec`, `while` over `.get()`, no
closures or `Option` `==`). Every theorem below is proved in `proofs/Proofs/` over the fresh
translation with Lean's three standard axioms only and recorded in `proofs/claims.json`.

| Module & function | Lean theorems (`Tympan.Kernel.*`) | What is proved | Mutants that must break a theorem |
|---|---|---|---|
| `route::check_routes` (`route_broken`) | `check_sound_own_marks`, `route_broken_exact`, `check_total` | If `check` returns `[]`, every `Role::Mark` `m` of edge `e` that meets segment span `[lo, hi]` (`stands_on`) shares no point with (and keeps >0 gap from) any `Segment` of `e` outside `[lo - 1, hi + 1]` and any `Mark` of `e` on disjoint segments, unless excused; every appended `RouteBroken` finding is real with exact common `dx, dy` (`0` when touching) | Dropping the self-mark loop; excusing `hi + 2`; `< 0` instead of `<= 0` on gap |
| `snap::check_merged(before, on_grid)` | `check_merged_total`, `check_merged_sound`, `check_merged_exact` | Returns for every pair of `Admitted` scenes; returns `[]` iff for every unexcused foreign `(Box\|Label, Box\|Label)` pair `(i, j)` of equal-length scenes where `before` had `gap_x > 0 \|\| gap_y > 0` (or both `Label`), `on_grid` has `gap_x > 0 \|\| gap_y > 0` and `!intersects` | Replacing `<= 0` with `< 0` on `on_grid` gap; skipping `(Label, Box)` pairs; ignoring `is_ancestor` |
| `stroke::check_strokes` (`Scene.groups: Vec<StrokeGroup>`) | `check_sound_stroke_box`, `check_sound_stroke_ends`, `check_strokes_exact`, `admit_total`, `check_total` | Each `StrokeGroup` states `kind` (`Line`, `PassBox`, `Arrow { from_group, to_group }`). If `check` returns `[]`: no stroke of a non-`PassBox` group comes within `INK_GAP` of a `Role::Box` that is not an ancestor of `parent` (`Rule::StrokeThroughBox`, G006), every `Arrow` group's first point lies on a stroke of `from_group` and last point on `to_group` (`Rule::StrokeBroken`, G009), and sibling step frames do not overlap (`BoxOverlap`, G003) | Skipping `Role::Box` checks; checking `from_group` without `to_group`; `< 0` instead of `< INK_GAP` |

**Tested, not proved:** `tests/audit/tests/pixels.rs` (4x rasterisation of every `Op` and snapped
export, over every committed figure, sequences and timelines among them); that a frame's rule is
broken where a bar crosses it (the test of that issue); `K009` round-corner
curves (`meets::corners`) and `G017` curved shape port spans (`outlines.rs`), which stay outside the
rectangle kernel per D1; `tympan_export::decimal` roundtrip over all `0..=65536 * 1024` sub-units
(replacing `T7`).

## Design and boundaries

- `tympan-kernel`: extends `Rule` (`scene.rs`) with `StrokeThroughBox` and `StrokeBroken`, adds
  `pub groups: Vec<StrokeGroup>` (capped at `GROUP_LIMIT = 1024` in `admit`), extends `route.rs` and
  `stroke.rs`, and adds `check_merged` in `snap.rs`. Zero dependencies.
- `tympan-sequence`: `paint.rs` and `stroke.rs` populate `Scene.groups` (lifelines and bars as
  `PassBox` for group frames while notes/heads stay foreign boxes to arrows; message arrows as
  `Arrow { from_group, to_group }` naming their sender and receiver lifeline or bar groups).
- `tympan-engine`: `raster.rs` calls `tympan_kernel::snap::check_merged` and deletes `raster::merged`
  and `meets::heads`; `findings.rs` maps the two stroke rules to `G006` and `G009`; `pipeline.rs`
  sets `tested_only: Vec::new()`.
- `tests/audit` & `docs/spec/kernel.md`: `pixels.rs` takes every committed figure; `kernel.md` records
  the new theorems and removes `T7`.

## Compatibility and reversibility

Valid figures do not change a byte. A malformed figure whose arrowhead touched its own earlier leg
at 1x now fails `check` with `G009` instead of failing only `render -o out.png` with `X002`.
`tympan.report/v1` keeps `sequence.tested_only` as `[]`.

## Alternatives

- **Freeze `tympan-kernel` as it stands and rely on `tests/audit` alone.** Lost: `meets::heads` and
  `raster::merged` already duplicate kernel geometry in unproved code, and `sequence.tested_only`
  admits an unfinished proof boundary on a core diagram kind.
- **Turn sequence lifelines and arrows into `Role::Segment` `Edge` items.** Lost: lifelines break
  under notes and group headers (`crates/tympan-sequence/src/rows.rs`, **read**), which breaks
  `Edge`'s unbroken-chain invariant (`G009`).

## Evidence and rollout

1. **Audit and `T7` replacement** (`tests/audit/tests/pixels.rs`, `tympan-export`, `kernel.md`):
   every committed figure, sequences and timelines among them, in the 4x pixel gate; an exhaustive
   sub-unit decimal roundtrip test, run in release mode by `scripts/proofs`; drop `T7`.
2. **Own-route marks and snapped merges** (`tympan-kernel/src/route.rs`, `snap.rs`, `proofs/`,
   `tympan-engine`): prove `check_sound_own_marks` and `check_merged_sound`, delete `meets::heads`
   and `raster::merged`.
3. **Stroke box and endpoint rules** (`tympan-kernel/src/scene.rs`, `stroke.rs`, `proofs/`,
   `tympan-sequence`, `tympan-engine`, `kernel.md`): prove `check_sound_stroke_box` and
   `check_sound_stroke_ends`, wire `tympan-sequence`, and empty `SequenceSummary.tested_only`.

**Order.** After "Check at the size it will be shown", which runs the engine's copies of these rules
in `check`.

**Finish line:** A sequence report's `tested_only` is empty, `meets::heads` and `raster::merged` are
gone from `tympan-engine`, and `scripts/gate` and `scripts/proofs` pass.

## Unresolved questions

None. T7 is struck from the kernel RFC and replaced by the exhaustive test.

## Decision log

- 2026-12-27: Drafted by `gemini-carbon` and `fable` from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
