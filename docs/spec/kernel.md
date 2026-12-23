# The kernel: statement of record

This file says what is proved, what is tested and what is trusted about `tympan-kernel`. It
changes only when the facts change.

## Today

| Item | Standing |
|---|---|
| Constants `SUBUNITS_PER_UNIT`, `CANVAS_LIMIT_UNITS`, `COORD_LIMIT`, `SCALE_LIMIT` and the overflow bounds between them | Checked by the compiler (constant assertions in `src/lib.rs`) |
| `geom`: `Rect` and its predicates | Tested: unit tests, and every predicate against its point-wise definition for all pairs of rectangles on a small grid |
| `scene`: the types and `admit` | Tested: one case per refusal |
| `check`: the box and label rules (G001 to G005) and exceptions (A001) | Tested: unit tests per rule, and agreement with an independently written oracle on 20,000 generated scenes on a small grid |
| `route`: the route rules (G006 to G009) and `crossings` | Tested: unit tests per rule, and agreement with an independently written oracle on 6,000 generated scenes on a small grid, at stroke width 2. T3 is not proved |
| `tracks`: `size_tracks` | Tested: unit tests, and its statement for every layout of up to three tracks over a few sizes. T4 is not proved |
| `snap`: `ratio`, `snap`, `snap_width`, `snap_rect`, `snap_span` | Tested: named ratios with negative coordinates and ties, and its statement (order, half a pixel, width at least one, span width) for every coordinate near zero and near the limit at eleven ratios. T5 is not proved |
| Everything else | Not written yet |

**No theorem is proved.** There is no `proofs/` directory yet; issue
[#22](https://github.com/tympan-dev/tympan/issues/22) sets it up.

## Planned

The theorems, their statements and their schedule are in the
[kernel RFC](../rfcs/2026-12-23-kernel-and-checker.md). The trust statement for the whole
pipeline (what the theorems are conditional on) is in the
[architecture RFC](../rfcs/2026-12-23-architecture.md).

A claim moves from "planned" to "proved" in this file only when `cargo tauten proofs` has
recorded it in `proofs/claims.json`: the Lean theorem builds over the Charon/Aeneas translation
of the shipped function, the axiom audit passes, and every mutant named for the claim breaks it.
