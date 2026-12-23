# The kernel: statement of record

This file says what is proved, what is tested and what is trusted about `tympan-kernel`. It
changes only when the facts change.

## Today

| Item | Standing |
|---|---|
| Constants `SUBUNITS_PER_UNIT`, `CANVAS_LIMIT_UNITS`, `COORD_LIMIT`, `SCALE_LIMIT` and the overflow bounds between them | Checked by the compiler (constant assertions in `src/lib.rs`) |
| `geom`: `Rect` and its predicates | **Proved** (below). Also tested: unit tests, and every predicate against its point-wise definition for all pairs of rectangles on a small grid |
| `scene`: the types and `admit` | Tested: one case per refusal |
| `check`: the box and label rules (G001 to G005) and exceptions (A001) | Tested: unit tests per rule, and agreement with an independently written oracle on 20,000 generated scenes on a small grid |
| `route`: the route rules (G006 to G009) and `crossings` | Tested: unit tests per rule, and agreement with an independently written oracle on 6,000 generated scenes on a small grid, at stroke width 2. T3 is not proved |
| `tracks`: `size_tracks` | Tested: unit tests, and its statement for every layout of up to three tracks over a few sizes. T4 is not proved |
| `snap`: `ratio`, `snap`, `snap_width`, `snap_rect`, `snap_span` | Tested: named ratios with negative coordinates and ties, and its statement (order, half a pixel, width at least one, span width) for every coordinate near zero and near the limit at eleven ratios. T5 is not proved |
| Everything else | Not written yet |

## Proved

Each claim is recorded in [`proofs/claims.json`](../../proofs/claims.json) with outcome
`proved`: Lean theorems (`proofs/Proofs/Geom.lean`, namespace `Tympan.Kernel`) over the
Charon/Aeneas translation of the shipped function, only Lean's three standard axioms, and two
mutants of the Rust source that each break a theorem. Every `_spec`-shaped theorem holds for
every input: the function returns, and the result is what is stated. A rectangle's points are
those of the half-open `[x0, x1) x [y0, y1)`.

| Function | Theorems | What they say |
|---|---|---|
| `intersects` | `intersects_iff`, `intersects_symm`, `not_intersects_of_touching` | `true` exactly when some integer point is in both; symmetric; `false` for rectangles that only share a border |
| `intersection` | `intersection_spec` | `None` exactly when no point is in both; otherwise the points of the result are those in both |
| `contains` | `contains_spec`, `contains_eq_true`, `contains_trans`, `contains_mem` | `true` exactly when all four sides are within; transitive; then every point of the inner is in the outer |
| `gap_x`, `gap_y` | `gap_x_spec`, `gap_x_exact` and the `y` pair | the larger of the two side distances, each clamped to `i32`; unclamped for coordinates within the limit |
| `width`, `height` | `width_spec`, `width_exact` and the `height` pair | the side difference, clamped to `i32`; unclamped for coordinates within the limit |
| `in_range` | `in_range_spec` | `true` exactly when all four coordinates have magnitude at most `2^27` |
| `ordered` | `ordered_spec` | `true` exactly when `x0 <= x1` and `y0 <= y1` |
| `Rect::new` | `new_spec` | `Some` of the given coordinates exactly when they are in range and ordered |

Nothing else is proved: not `admit`, `check`, `check_routes`, `crossings`, `size_tracks` or `snap`.
The whole crate does translate, without axioms, so those can be claimed as their theorems are
written (#23, #32, #33). Derived `Debug`, and `PartialEq`/`Eq` of the types holding an
`Option`, are left out of the translation (`Cargo.toml`) and are not proved.

## Planned

The theorems, their statements and their schedule are in the
[kernel RFC](../rfcs/2026-12-23-kernel-and-checker.md). The trust statement for the whole
pipeline (what the theorems are conditional on) is in the
[architecture RFC](../rfcs/2026-12-23-architecture.md).

A claim moves from "planned" to "proved" in this file only when `cargo tauten proofs` has
recorded it in `proofs/claims.json`: the Lean theorem builds over the Charon/Aeneas translation
of the shipped function, the axiom audit passes, and every mutant named for the claim breaks it.
