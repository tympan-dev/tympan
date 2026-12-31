# Tympan RFCs

Start with a [GitHub issue](https://github.com/tympan-dev/tympan/issues). Issues track the
problem, the work and its closure; [milestones](https://github.com/tympan-dev/tympan/milestones)
group accepted work by release, or `Later`. An RFC records a design and why it was chosen.

## When to write an RFC

The source format; the kit format; the JSON report, codes and exit statuses; CLI commands and
flags; a new kernel rule or a change to a theorem; output bytes (SVG structure, snapping rules);
a new third-party dependency or platform; any exception to `AGENTS.md`. **Not** for bug fixes,
kit refinements, new fixtures or upkeep. See [Contributing](../../CONTRIBUTING.md) and
[Governance](../../GOVERNANCE.md).

## Propose and decide

1. Find or open the issue. `needs-rfc` means the design must be settled before implementation.
2. Copy [0000-template.md](0000-template.md) to `YYYY-MM-DD-kebab-title.md`. Use the drafting
   date, not a serial number; keep the filename on retitle. Heading `# RFC: Title`. Link the
   issue both ways, apply `rfc`, add an index row below.
3. Put **proof obligations before the design** for kernel changes: the theorems by name and
   statement, the mutants, and what stays tested or trusted.
4. **Acceptance.** The owner accepts or rejects. Under the owner's standing delegation
   ([Governance](../../GOVERNANCE.md)), an agent working on Tympan may also accept an RFC it is
   satisfied with, recording "accepted under the owner's delegation" with the date in the
   decision log. The owner can overrule either way at any time. An RFC whose decision is costly
   to reverse and uncertain stays a draft, with the open question stated for the owner.
5. Implementation PRs use `Refs #N`, or `Closes #N` for the final delivered scope, and update the
   RFC's `implementation` field and index row in the same change.

## Front matter

| Field | Meaning |
|---|---|
| `rfc`, `title` | Filename stem and heading text. |
| `status` | `draft`, `accepted`, `rejected` or `superseded`. |
| `implementation` | `not-started`, `in-progress`, `partial`, `complete`, `removed` or `n/a`. Describes the agreed scope, not whether the document was merged. |
| `authors`, `created`, `updated` | Authors, drafting date, last material revision (`YYYY-MM-DD`). |
| `issue`, `milestone` | Tracking issue URL and milestone title; `null` when none. |
| `supersedes`, `superseded_by`, `blocked_on` | Lists of RFC ids, or for blockers, issue URLs or owner questions. |

Front matter is authoritative for RFC status and implementation; GitHub is authoritative for
issue state and scheduling. `scripts/rfc_frontmatter.py` (part of `scripts/gate`) checks the
values and that each index row agrees with its file.

## Index

| RFC | Created | Decision | Implementation | Tracking issue |
|---|---|---|---|---|
| [Architecture: crates, tiers, the pipeline and what is trusted](2026-12-23-architecture.md) | 2026-12-23 | accepted | in-progress | [#1](https://github.com/tympan-dev/tympan/issues/1) |
| [The kernel: integer geometry, the checker and its theorems](2026-12-23-kernel-and-checker.md) | 2026-12-23 | accepted | in-progress | [#2](https://github.com/tympan-dev/tympan/issues/2) |
| [The source format and the kit format](2026-12-23-source-and-kit.md) | 2026-12-23 | accepted | complete | [#3](https://github.com/tympan-dev/tympan/issues/3) |
| [Diagnostics, the JSON report and the command line](2026-12-23-diagnostics-and-cli.md) | 2026-12-23 | accepted | in-progress | [#4](https://github.com/tympan-dev/tympan/issues/4) |
| [Export: SVG, PNG and pixel snapping](2026-12-23-export-and-snapping.md) | 2026-12-23 | accepted | complete | [#5](https://github.com/tympan-dev/tympan/issues/5) |
| [Vocabulary: box shapes, line styles, arrowheads and hues](2026-12-23-vocabulary.md) | 2026-12-23 | accepted | complete | [#86](https://github.com/tympan-dev/tympan/issues/86) |
| [Charts from data](2026-12-23-charts.md) | 2026-12-23 | accepted | complete | [#91](https://github.com/tympan-dev/tympan/issues/91) |
| [Math in labels](2026-12-23-math.md) | 2026-12-23 | accepted | complete | [#95](https://github.com/tympan-dev/tympan/issues/95) |
| [Type on the grid: whole baselines, capital centring, fitted heights and light text](2026-12-23-type-on-the-grid.md) | 2026-12-23 | accepted | complete | [#186](https://github.com/tympan-dev/tympan/issues/186) |
| [Sequence diagrams](2026-12-23-sequence.md) | 2026-12-23 | accepted | complete | [#40](https://github.com/tympan-dev/tympan/issues/40) |
| [Tables and classes: rows in a box, and lines that end at a row](2026-12-24-tables-and-classes.md) | 2026-12-24 | accepted | complete | [#88](https://github.com/tympan-dev/tympan/issues/88) |
| [The drawing plan: how to draw a checked figure in another app](2026-12-24-drawing-plan.md) | 2026-12-24 | accepted | partial | [#280](https://github.com/tympan-dev/tympan/issues/280) |
| [Accepting a warning, and a report that says what was excused](2026-12-25-accepted-warnings.md) | 2026-12-25 | accepted | complete | [#319](https://github.com/tympan-dev/tympan/issues/319) |
| [An edge is named by its ends](2026-12-25-edge-ids.md) | 2026-12-25 | accepted | complete | [#318](https://github.com/tympan-dev/tympan/issues/318) |
| [Box borders, and words without a box](2026-12-25-borders-and-words.md) | 2026-12-25 | accepted | complete | [#321](https://github.com/tympan-dev/tympan/issues/321) |
| [Timelines: spans and milestones in lanes on a time axis](2026-12-25-timelines.md) | 2026-12-25 | accepted | complete | [#326](https://github.com/tympan-dev/tympan/issues/326) |
| [Frames: a figure revealed in steps](2026-12-25-frames.md) | 2026-12-25 | accepted | complete | [#89](https://github.com/tympan-dev/tympan/issues/89) |
| [Check at the size it will be shown, in every theme](2026-12-27-check-at-the-shown-size.md) | 2026-12-27 | accepted | complete | [#384](https://github.com/tympan-dev/tympan/issues/384) |
| [A command that applies the fixes](2026-12-27-fix-command.md) | 2026-12-27 | accepted | complete | [#385](https://github.com/tympan-dev/tympan/issues/385) |
| [The figure in words, in every report](2026-12-27-the-figure-in-words.md) | 2026-12-27 | accepted | complete | [#386](https://github.com/tympan-dev/tympan/issues/386) |
| [Neutral lines, stated edge colour, uniform forks and a figure key](2026-12-27-neutral-lines-and-a-key.md) | 2026-12-27 | accepted | complete | [#387](https://github.com/tympan-dev/tympan/issues/387) |
| [Code, bold and italic in labels](2026-12-27-code-and-bold.md) | 2026-12-27 | accepted | complete | [#87](https://github.com/tympan-dev/tympan/issues/87) |
| [Words wrap: balanced line breaking by default at a kit measure](2026-12-27-words-wrap.md) | 2026-12-27 | accepted | complete | [#388](https://github.com/tympan-dev/tympan/issues/388) |
| [Sizes and shapes that fit their words](2026-12-27-sizes-and-shapes.md) | 2026-12-27 | accepted | complete | [#389](https://github.com/tympan-dev/tympan/issues/389) |
| [Ports assigned per side: whole-side matching, separated directions and paired reciprocals](2026-12-27-ports-per-side.md) | 2026-12-27 | accepted | complete | [#390](https://github.com/tympan-dev/tympan/issues/390) |
| [Global constraint-based placement and symmetric alignment across containers](2026-12-27-alignment-by-relation.md) | 2026-12-27 | accepted | complete | [#391](https://github.com/tympan-dev/tympan/issues/391) |
| [Reading rules: measured first, blocking by promotion](2026-12-27-reading-rules.md) | 2026-12-27 | accepted | complete | [#392](https://github.com/tympan-dev/tympan/issues/392) |
| [Editorial look: 830px type scale, unified typeface, APCA colour, linear rendering and hierarchy](2026-12-27-the-look.md) | 2026-12-27 | accepted | complete | [#393](https://github.com/tympan-dev/tympan/issues/393) |
| [Settled collision rules in the kernel: own-route heads, snapped merges and strokes on boxes](2026-12-27-settled-rules-in-the-kernel.md) | 2026-12-27 | accepted | complete | [#394](https://github.com/tympan-dev/tympan/issues/394) |
| [tympan arrange: the grid is searched for, then written down](2026-12-27-arrange.md) | 2026-12-27 | accepted | complete | [#42](https://github.com/tympan-dev/tympan/issues/42) |
| [Cells in a grid: heat maps, calendars and waffle charts](2026-12-27-cells-in-a-grid.md) | 2026-12-27 | accepted | complete | [#331](https://github.com/tympan-dev/tympan/issues/331) |
| [Kernel v2 and bounded specs: certified curves, generic shape envelopes, layout chrome, anchored captions, Alloy 6 and TLA+](2026-12-29-kernel-v2-curves-shapes-and-bounded-specs.md) | 2026-12-29 | accepted | complete | [#423](https://github.com/tympan-dev/tympan/issues/423) |
| [Tympan Source v2: orthogonal surface/border/shape axes, span-tracked edges and composable building blocks](2026-12-29-surface-v2-and-composable-primitives.md) | 2026-12-29 | accepted | complete | [#425](https://github.com/tympan-dev/tympan/issues/425) |
| [Hermetic imports, presets/components and declarative parametric shape libraries](2026-12-29-shape-libraries-and-hermetic-imports.md) | 2026-12-29 | accepted | complete | [#427](https://github.com/tympan-dev/tympan/issues/427) |
| [Editorial Kit v2.1, certified curved/direct connectors, whisker merges and reading-rule calibration](2026-12-29-editorial-kit-v21-and-reading-calibration.md) | 2026-12-29 | accepted | complete | [#424](https://github.com/tympan-dev/tympan/issues/424) |
| [Certified curves in the kernel, de Casteljau labels, and unified connector grammar](2026-12-29-certified-curves-and-connector-grammar.md) | 2026-12-29 | accepted | complete | [#430](https://github.com/tympan-dev/tympan/issues/430) |
| [Proportion harmonization, fit containers, and bounded L1 spine alignment](2026-12-29-proportion-harmonization-and-l1-alignment.md) | 2026-12-29 | accepted | complete | [#432](https://github.com/tympan-dev/tympan/issues/432) |
| [First-class zone layout reservation, adaptive scallop envelopes, and OKLab paratext docking](2026-12-29-first-class-zones-and-oklab-paratext-docking.md) | 2026-12-29 | accepted | partial | [#435](https://github.com/tympan-dev/tympan/issues/435) |
| [The texts a figure draws, with source spans, in every parsed report](2026-12-30-texts-in-the-report.md) | 2026-12-30 | accepted | complete | [#439](https://github.com/tympan-dev/tympan/issues/439) |
| [The foundation: content, medium, reading, and what complete means](2026-12-31-forme-foundation.md) | 2026-12-31 | superseded | n/a | [#455](https://github.com/tympan-dev/tympan/issues/455) |
| [Fidelity: ok means the picture says what the source says](2026-12-31-fidelity.md) | 2026-12-31 | superseded | n/a | [#456](https://github.com/tympan-dev/tympan/issues/456) |
| [The gate: workplace tasks, their questions, and the experiments](2026-12-31-reachability-gate.md) | 2026-12-31 | superseded | n/a | [#457](https://github.com/tympan-dev/tympan/issues/457) |
| [The view algebra, closure, and a notation that must earn its place](2026-12-31-view-algebra.md) | 2026-12-31 | superseded | n/a | [#458](https://github.com/tympan-dev/tympan/issues/458) |
| [Layout is derived, pins are stated, and taste is a cost](2026-12-31-derived-layout.md) | 2026-12-31 | superseded | n/a | [#459](https://github.com/tympan-dev/tympan/issues/459) |
| [One engine for figures, pages and slides](2026-12-31-one-engine.md) | 2026-12-31 | superseded | n/a | [#460](https://github.com/tympan-dev/tympan/issues/460) |
| [The look, refined: whole strokes, a true grey, type set for its medium, one renderer](2026-12-31-register.md) | 2026-12-31 | accepted | not-started | [#484](https://github.com/tympan-dev/tympan/issues/484) |
| [The Tympan world model (M_tympan), completeness basis (B_tympan), modular Host Offer boundary, and decommissioning map](2026-12-31-tympan-model-and-completeness-basis.md) | 2026-12-31 | accepted | not-started | [#501](https://github.com/tympan-dev/tympan/issues/501) |
| [Unified CheckedScene, Euler zone closure, Voronoi label attribution, and Calibrate.lean live-caller gate](2026-12-31-unified-checked-scene-and-kernel-closure.md) | 2026-12-31 | accepted | not-started | [#502](https://github.com/tympan-dev/tympan/issues/502) |
| [AST-blind Perceptual Ink Reader (P_M) and the Tympan/Frisket Host Offer Re-Typesetting Protocol](2026-12-31-ast-blind-reader-and-host-offer.md) | 2026-12-31 | accepted | not-started | [#506](https://github.com/tympan-dev/tympan/issues/506) |
| [Bijective Loc provenance, Collet B2 pipe plane, query/--debug-svg, --kit-default, and MCP outputSchema](2026-12-31-collet-b2-pipe-plane-and-provenance.md) | 2026-12-31 | accepted | not-started | [#508](https://github.com/tympan-dev/tympan/issues/508) |
| [Order-invariant derived layout, bounded mental-map stability, unified Taste Cost, closed 4-tuple Ported View IR, and relational projections](2026-12-31-order-invariant-layout-and-ported-view-ir.md) | 2026-12-31 | accepted | not-started | [#512](https://github.com/tympan-dev/tympan/issues/512) |
