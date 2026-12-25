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
| [Export: SVG, PNG and pixel snapping](2026-12-23-export-and-snapping.md) | 2026-12-23 | accepted | in-progress | [#5](https://github.com/tympan-dev/tympan/issues/5) |
| [Vocabulary: box shapes, line styles, arrowheads and hues](2026-12-23-vocabulary.md) | 2026-12-23 | accepted | complete | [#86](https://github.com/tympan-dev/tympan/issues/86) |
| [Charts from data](2026-12-23-charts.md) | 2026-12-23 | accepted | partial | [#91](https://github.com/tympan-dev/tympan/issues/91) |
| [Math in labels](2026-12-23-math.md) | 2026-12-23 | accepted | complete | [#95](https://github.com/tympan-dev/tympan/issues/95) |
| [Type on the grid: whole baselines, capital centring, fitted heights and light text](2026-12-23-type-on-the-grid.md) | 2026-12-23 | accepted | complete | [#186](https://github.com/tympan-dev/tympan/issues/186) |
| [Sequence diagrams](2026-12-23-sequence.md) | 2026-12-23 | accepted | in-progress | [#40](https://github.com/tympan-dev/tympan/issues/40) |
| [Tables and classes: rows in a box, and lines that end at a row](2026-12-24-tables-and-classes.md) | 2026-12-24 | accepted | in-progress | [#88](https://github.com/tympan-dev/tympan/issues/88) |
| [The drawing plan: how to draw a checked figure in another app](2026-12-24-drawing-plan.md) | 2026-12-24 | accepted | partial | [#280](https://github.com/tympan-dev/tympan/issues/280) |
| [Accepting a warning, and a report that says what was excused](2026-12-25-accepted-warnings.md) | 2026-12-25 | accepted | not-started | [#319](https://github.com/tympan-dev/tympan/issues/319) |
| [An edge is named by its ends](2026-12-25-edge-ids.md) | 2026-12-25 | accepted | not-started | [#318](https://github.com/tympan-dev/tympan/issues/318) |
| [Box borders, and words without a box](2026-12-25-borders-and-words.md) | 2026-12-25 | accepted | not-started | [#321](https://github.com/tympan-dev/tympan/issues/321) |
| [Timelines: spans and milestones in lanes on a time axis](2026-12-25-timelines.md) | 2026-12-25 | accepted | not-started | [#326](https://github.com/tympan-dev/tympan/issues/326) |
| [Frames: a figure revealed in steps](2026-12-25-frames.md) | 2026-12-25 | accepted | not-started | [#89](https://github.com/tympan-dev/tympan/issues/89) |
