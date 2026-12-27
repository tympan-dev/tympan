---
rfc: "2026-12-27-cells-in-a-grid"
title: "Cells in a grid: heat maps, calendars and waffle charts"
status: accepted
implementation: not-started
authors:
  - gemini-neon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/331
milestone: "0.5.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Cells in a grid: heat maps, calendars and waffle charts

## Summary and motivation

**Decision.** Add two cell-grid chart kinds in `tympan-chart`: `kind = "heatmap"` (a 2D matrix of
categories, or a date calendar when `x` is a daily date column and `y` is omitted) and
`kind = "waffle"` (a grid of equal unit squares filled by named parts or a single share). Tympan
derives a perceptually separated colour ramp from one kit colour role (or a diverging pair when
`mid` is stated), draws a checked stepped key, writes cell values only where they fit cleanly, and
submits every cell and label to the existing Lean-proved kernel checker (`G001`–`G005`).

**Problem.** Users drawing heat maps (metric over two categories or weekday × hour), annual
activity calendars, and 100-square waffle charts had no Tympan chart kind and fell back to other
tools. Building multi-step colour ramps by hand as separate kit roles failed contrast and
perceptual separation checks by step 5.

**Outside.** Ridgeline plots (declined in #331: `panels = true` shows shared-scale series without
hiding data). Interactive tooltips. Continuous smooth gradient heat maps (discrete perceptually
separated steps are readable without guessing values).

## Observable behaviour

### 1. Categorical heat map (`kind = "heatmap"`)

```toml
[figure]
title = "Bakehouse oven load"

[chart.load]
kind = "heatmap"
x = "hour"
y = "day"
value = "loaves"
color = "orange"
steps = 5
values = true
unit = "loaves"
data = [
  { day = "Mon", hour = "06:00", loaves = 18 },
  { day = "Mon", hour = "08:00", loaves = 42 },
  { day = "Tue", hour = "06:00", loaves = 24 },
  { day = "Tue", hour = "08:00", loaves = 51 },
]
```

- `x` and `y` name categorical columns (preserves first-seen order unless `x_order`/`y_order` is
  stated); `value` names the numeric column. External `data = "file.csv"` works identically.
- `color` names one kit role (default `"blue"`). `steps` (default `5`, allowed `2..=6`) selects
  the number of discrete ramp buckets. Optional `range = [min, max]` pins scale ends; optional
  `mid = <number>` with `low_color` and `high_color` produces a symmetric diverging scale through
  the neutral step.
- `values = true` prints each cell's formatted value centred in the cell, automatically picking
  `ink` or `paper` by contrast (`tympan_model::contrast::ratio`) so every cell label passes
  `W002`. Any cell too small for its formatted value omits the text and raises `W015` (same rule
  as bar charts), never overflowing or clipping.
- Missing `(x, y)` pairs render as empty outline-only cells on `paper` (distinct from zero).
- A compact horizontal stepped key sits below the grid, showing each bucket swatch and its numeric
  range.

### 2. Calendar heat map (`kind = "heatmap"`, date `x`, no `y`)

```toml
[figure]
title = "Daily telescope hours"

[chart.sky]
kind = "heatmap"
x = "date"
value = "hours"
color = "jade"
steps = 4
data = "sky-hours.csv"
```

- When `x` is a daily date column (`YYYY-MM-DD`) and `y` is omitted, Tympan lays out an ISO-week
  calendar grid: 7 rows (`Mon`..`Sun`, labelled `Mon`, `Wed`, `Fri` on the left) and week columns
  left to right, with month labels above the first full week of each month. Up to 53 weeks
  (`371` days) fit within the cell cap (`MAX_CELLS = 400`).

### 3. Waffle chart (`kind = "waffle"`)

```toml
[figure]
title = "How the library budget is spent"

[chart.budget]
kind = "waffle"
rows = 10
columns = 10
parts = [
  { label = "New books", count = 52, color = "blue" },
  { label = "Building", count = 28, color = "jade" },
  { label = "Events", count = 14, color = "orange" },
  { label = "Reserve", count = 6, color = "slate" },
]
```

- Default grid is `10 x 10` (`100` squares, customizable up to `MAX_CELLS = 400`).
- `parts` fills cells deterministically (column-major bottom-to-top, or row-major left-to-right;
  consistent and documented) in the order stated. If `sum(count) > rows * columns`, refused with
  `S012`; if `sum(count) < rows * columns`, remaining cells render as empty neutral cells.
- A checked legend row below the grid lists each part's colour swatch, label and count/share.

### Refusals and checks

- Duplicate `(x, y)` entry (or duplicate calendar `date`): refused with `S012` naming both rows.
- A numeric `value` outside a stated `range = [min, max]`: refused with `S012` naming the value
  and stated range.
- Grid exceeding `MAX_CELLS = 400` (e.g. > 400 cells, or > 53 calendar weeks): refused with `S016`.
- Ramp steps whose neighbouring colours fall below `W008`'s OKLab perceptual separation threshold
  (`apart::tenths < 80`) in the active theme: refused with `S012` naming the maximum separable
  step count for that kit role.
- `report.charts` records `"kind": "heatmap"` or `"waffle"`, cell counts, value domain, and step
  thresholds.

## Proof obligations

**No kernel change and no new theorem.** Every cell is emitted as a `Role::Box` `Rect` (or grid
container + cell boxes) and every axis label, cell value, and key label as a `Role::Label` inside
its checked `slot`. The existing Lean-proved `tympan-kernel::check` verifies `G001`–`G005`
(no overlaps, nothing outside canvas, no label overflowing its room) on both 1x and pixel-snapped
scenes. Tested in `tympan-chart` and `tests/audit`: neighbouring ramp steps clear `W008`'s OKLab
distance in both light and dark themes, every cell value clears `W002` contrast, determinism holds,
and 4x pixel audit passes.

## Design and boundaries

- **`tympan-model`**: `Kind` (`chart.rs`) gains `Heatmap` and `Waffle`; `Chart` gains optional
  `heatmap: Option<HeatmapSpec>` and `waffle: Option<WaffleSpec>` with `MAX_CELLS = 400`.
- **`tympan-source`**: `chart.rs` parses `kind = "heatmap"` (matrix & calendar) and `kind = "waffle"`,
  enforcing duplicate-cell, range, and cell-cap refusals. Updates `schema/figure-v1.json` and
  `docs/spec/figure.md`.
- **`tympan-chart`**: new `place/cells.rs` (matrix heat map, ISO-week calendar, waffle grid, and
  perceptual ramp generator verified against `apart::tenths`) and `ChartSummary` reporting.
- **`tympan-engine`**: passes `Heatmap`/`Waffle` cleanly through pipeline, contrast (`W002`), and
  report summary. No stage crate depends on another (hard rule 4).

## Compatibility and reversibility

Purely additive: existing line, bar, area, scatter and timeline figures change zero bytes. New
`Kind` variants and optional schema fields follow P18.

## Alternatives

- **Fold waffle into `kind = "heatmap"` via synthetic 10×10 x/y columns.** Rejected: forces authors
  to generate 100 coordinate rows just to show 4 budget shares.
- **Let authors define 5 separate kit colour roles by hand.** Rejected: real use showed manual
  ramps break contrast and perceptual distance between steps; deriving and verifying the ramp in
  `tympan-chart` guarantees readability in both light and dark themes.

## Evidence and rollout

1. **Model, source & ramp math** (`tympan-model`, `tympan-source`, `tympan-chart`): `Heatmap` and
   `Waffle` specs, parsing, refusals (duplicate cell, out-of-range, > 400 cells), and perceptual
   ramp generator tested in light and dark themes against `apart::tenths`.
2. **Layout, drawing, audit & showcase** (`tympan-chart`, `tympan-engine`, `gallery/showcase/`,
   `docs/guide/charts.md`, `docs/spec/coverage.md`): render matrix heat map, ISO-week calendar,
   and waffle chart; commit three invented showcase figures (light + dark, 1x + 2x), refusal
   fixtures, and pixel audit coverage.

**Finish line:** Three invented showcase figures (categorical heat map, calendar, waffle) check
`ok` in light and dark, pass `tests/audit` and `scripts/gate`, and all refusal fixtures fail with
the named codes.

## Unresolved questions

None.

## Decision log

- 2026-12-27: Drafted and accepted with owner approval (`gemini-neon`) for #331 in `0.5.0`.
