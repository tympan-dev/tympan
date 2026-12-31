---
rfc: "2026-12-23-source-and-kit"
title: "The source format and the kit format"
status: accepted
implementation: complete
authors:
  - claude
created: 2026-12-23
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/3
milestone: "0.2.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: The source format and the kit format

## Summary and motivation

A figure is one TOML file that says what exists and how it is arranged. A kit is a directory
that says how things look. The two are separate so that a figure can change without touching
its appearance and a kit can be refined once for every figure.

The format is designed for an author who cannot see: an agent writes it, reads a JSON report,
and edits again. So the arrangement is written as a picture of the grid (CSS `grid-template-areas`),
every key is checked, every value has a source location, and there is exactly one way to place
a thing.

Not in this RFC: sequence diagrams (their own RFC, second priority by D6), automatic layout,
text wrapping, non-Latin fallback fonts.

## Observable behaviour

### A figure

```toml
[figure]
title = "Readings from station to forecast"
alt = "Stations send readings to ingest. Valid readings are archived and feed four forecast views. Rejected readings wait in quarantine and can be replayed."
areas = """
stations  ingest  validate    archive  forecasts
.         .       quarantine  .        forecasts
"""

[box.stations]
label = "Stations"
note = "every 10 min"
color = "blue"

[box.ingest]
label = "Ingest"

[box.validate]
label = "Validate"

[box.archive]
label = "Archive"
symbol = "store"
color = "jade"

[box.quarantine]
label = "Quarantine"
color = "orange"

[box.forecasts]
label = "Forecasts"
areas = """
hourly  daily
alerts  map
"""

[box.hourly]
label = "Hourly"

[box.daily]
label = "Daily"

[box.alerts]
label = "Alerts"

[box.map]
label = "Map"

[[edge]]
from = "stations"
to = "ingest"
label = "readings"

[[edge]]
from = "ingest"
to = "validate"

[[edge]]
from = "validate"
to = "archive"
label = "valid"

[[edge]]
from = "validate"
to = "quarantine"
label = "rejected"

[[edge]]
from = "quarantine"
to = "ingest"
label = "replay"
lane = "below"

[[edge]]
from = "archive"
to = "forecasts"
```

### Rules of the format

- **Unknown keys are errors.** So are duplicate ids, a name in `areas` with no `[box.<id>]`, a
  box that is placed twice or never, and an area that is not a rectangle.
- **A box** has a `label`, an optional `note` (a second, quieter line), an optional `symbol`,
  and kit roles (`color`, `style`). A label may contain `\n`. Left out, it is the id in words
  (also for a container): `_` and `-` become spaces and the first letter a capital. A table's
  head defaults to its id as written. An edge's `style` is solid by default;
  the built-in kit also has `dashed`, `dotted` and `thick`.
- **What a figure writes is content; how it is set is typesetting.** An author types what a
  keyboard has, and a line is set with the marks a compositor would choose: `'` and `"` become
  an apostrophe or quotation marks (’ ‘ “ ”) and three full stops an ellipsis (…). After a
  digit `'` and `"` stay as typed (feet and inches), hyphens are never changed, and nothing
  between the dollars of a formula is. An author who wants another mark writes that character.
- **Ids** match `[a-z][a-z0-9_-]*`. They are table keys, so they are stable and diffable.
- **Areas** (D2). Each line is a grid row; names separated by spaces are cells; `.` is an empty
  cell; a name repeated over a rectangle spans it. Rows must have equal cell counts.
- **Nesting stays flat** (D2). A box becomes a container by having its own `areas`. Its children
  are ordinary `[box.<id>]` tables. Every box is named in exactly one `areas`, the figure's or
  one container's. There are no nested tables to indent and no paths to get wrong.
- **Edges are an ordered array** (D2). Order is meaningful: it decides which edge gets the first
  track in a shared channel, and it never changes behind the author's back. An edge may carry an
  `id`; otherwise it is addressed as `edge[n]` in diagnostics, counted from 0 in source order.
- **Tracks fit their content by default** (D3). Column widths and row heights are the largest
  content in the track. Gaps start at the kit's gap and grow to hold the routes and labels that
  pass through them.
- **Boxes in one row are equally tall.** A box that is not a container takes the height of the
  tallest such box in its row of its grid. A container neither takes nor gives that height, a box
  over several rows keeps its own, and an explicit `height` wins. A box over an odd number of rows
  is centred on the middle one, as far as its cell allows.

### Which way a line takes

A line should look as a person would draw it: it flows, with as few bends as serve, room to
breathe, and its label on the longest quiet stretch.

- A way back goes round the nearest way. `lane = "below"` means below the two ends and what the
  line passes between them: through the nearest inner gap no box reaches across, and outside the
  grid only when there is none. `"above"`, `"left"` and `"right"` likewise; `"row:n"` and
  `"column:n"` name a certain gap.
- With no lane, two boxes in one row with something between them are joined under it, or else
  over it; in one column, to the right of it, or else to the left.
- Round what is in its way, fewer bends beat a shorter path, and a crossing is worse than a bend.
- These are preferences, not promises: where they would leave a figure the checker refuses and
  going without them does not, the figure is drawn without them.
- A loop with no lane that cannot be drawn on its preferred corner takes another.
- A line leaves and enters the middle of a side where it can, and a straight line keeps further
  from a corner than the corner's own size; it turns rather than leave from the corner.
- Straight lines that run on through a box (the only line on each of two opposite sides) stand
  at one height, or at one x in a column, where the sides of all their boxes allow it: at the
  middle of the row, which is the middle most of their ends share. A tall box beside the row
  does not pull them off it.
- Two or more edges that leave one box are a fork, drawn as one stem that parts, where every
  target stands on one side of the box and all of them start in one row (or column) of its grid,
  none inside another container; none of the edges states a port, lane, waypoints or a trunk;
  and all have one style and the same heads. An edge that states one is left out and the others
  may still fork. Each branch enters the side facing the stem, and its label stands on its
  drop. Branches of one colour give the stem that colour, otherwise it is grey. The stem says
  that one thing goes to several places or that one of several ways is taken, so edges with
  labels and in different colours are not a fork, except from a diamond. Where
  the checker refuses the figure with a fork, that whole fork is given up, never one branch.
  A box that stands beside all its targets and reaches each by a straight line keeps those.
  `--geometry` gives each route that shares a line the `stem` it shares.
- A box with room in its row, placed by neither `offset` nor `align`, stands level with what it
  is joined to. A box that could not move is followed first, and a fork or a hub stays evenly
  between its partners. A line between two boxes then no longer level turns once. All of this
  only where it costs no crossing and no leg.

The author hones a figure through many small edits, and an edit must not make unrelated lines
jump. So the way a line takes follows from the arrangement (the grid, the declared ends, ports
and lanes) before it follows from measured sizes, and from the edge's own neighbourhood before
that of others:

- The shapes an edge may take are tried in an order the arrangement gives. Sizes only decide
  whether a shape can be drawn.
- A route that is searched for, in a lane or round what is in its way, is measured by the grid:
  every column of the figure counts the same, and every row and gap. A longer label does not
  change which of two ways is shorter.
- No line runs through or above the title, so a figure with a title and one without route alike.
- A lane's line is not steered by the crossings of other edges: it does not change sides because
  another edge moved.

This does not pin a route. One that can no longer be drawn, or that now collides, takes the next
way.

### Overrides

Every override is still checked. An override that causes a misfit is an error with the exact
shortfall, never a silent clip. An override changes only what it names: gaps and box sizes are
settled before any `offset`, and so is the way each edge takes, so a nudge moves its box, what
that box holds and the lines that end on it (an edge that no longer fits takes another way or is
reported), and `label_offset` moves its label alone.

| Where | Key | Meaning |
|---|---|---|
| `[figure]` or a container | `columns`, `rows` | One entry per track: `"fit"` or a size in scene units. `columns = ["fit", 240, "fit"]` |
| `[figure]` or a container | `gap`, `column_gap`, `row_gap` | A size, or one entry per gap. A gap smaller than what its routes and labels need is an error |
| `[figure]` or a container | `padding` | Room between a container's border and its grid |
| `[box.<id>]` | `width`, `height`, `min_width`, `min_height` | Fixed or minimum size |
| `[box.<id>]` | `align` | Where a box sits in its cell, per axis: `center`, `start` or `end` put it there at its own size, `stretch` fills the cell. Without `align` a box fills its column and is centred in its row at the row's height |
| `[box.<id>]` | `offset = [dx, dy]` | Exact displacement from the aligned position, in scene units |
| `[[edge]]` | `from_port`, `to_port` | A side and optionally a position: `"e"`, `"s"`, `"e:1/3"`, `"n:+12"` |
| `[box.<id>]` | `shape` | The box style of that outline: `"cylinder"`, `"document"`, `"hexagon"`, `"queue"`; see the [vocabulary RFC](2026-12-23-vocabulary.md#shapes) |
| `[[edge]]` | `from_head`, `to_head` | The arrowhead at either end, by name, or `"none"`; see the [vocabulary RFC](2026-12-23-vocabulary.md#arrowheads) |
| `[[edge]]` | `lane` | Route around instead of through: `"above"`, `"below"`, `"left"`, `"right"` of the two ends and what lies between them, by the nearest free gap of the grid that holds both (see "Which way a line takes"); or through an inner gap: `"row:2"` is the gap after row 2, `"column:3"` the gap after column 3, counted from 1 in that grid. For a self-loop, the side the loop is on; the default is the first corner, from the top right, whose sides no straight edge uses, or else the top right with the loop beside the straight edge |
| `[[edge]]` | `trunk` | A name. Edges with the same `trunk` that share a `from` or a `to` leave (or arrive) as one line and may run along each other. Lines that leave never share a port with lines that arrive; lines that share none are judged like any two, and lines that would part and meet again are drawn apart |
| `[[edge]]` | `via = [[x, y], ...]` | Explicit waypoints in scene units from the canvas's top left corner; the route must still be orthogonal. The first waypoint is level with, above or below the box the edge leaves, and the last likewise for the box it enters; with `from_port` or `to_port` it is level with that port. The canvas keeps its margin to the right of and below the line; a waypoint outside the canvas is an error. Not with `lane` |
| `[[edge]]` | `label_at`, `label_offset = [dx, dy]` | Which segment of the route carries the label, counted from 1 at `from`, and an exact nudge |
| anywhere a style applies | `color`, `style`, `text` | A kit role by name; never a raw font or hex in the figure |
| a container | `heading` | Corner or edge that carries its label: `"nw"` (default), `"n"`, `"ne"`, `"sw"`, `"s"`, `"se"`. Routes keep clear of it |
| `[figure]` | `kit`, `theme` | Which kit and which of its themes (`light`, `dark`) |
| `[figure.target]` | `width_mm`, `min_pt` | The size the figure will be placed at on paper and the smallest type allowed there |
| `[figure.target]` | `width_px`, `min_px` | The pixels a screen page gives the figure (a figure narrower than it is shown at its own size) and the smallest type allowed there. `min_px` may be left out: the kit's `min_px` (8) then gives a warning, W014, and no error. Either pair, or both |

Sizes are decimal scene units with at most three decimal places in the source; they convert to
sub-units exactly or the value is refused.

### Declared exceptions

```toml
[[allow]]
code = "G003"
items = ["badge", "archive"]
reason = "The badge is meant to sit on the corner of the archive."
```

An exception names a geometry code, the items it covers and a reason (D4). An exception that
matches nothing is an error, so stale ones cannot hide new problems.

The code is one of G001 to G009 and `items` names one or two things: a box (`badge`), its label
or note (`badge.label`, `badge.note`), an edge by id or number (`replay`, `edge[3]`), its label
or arrowhead (`edge[3].label`, `edge[3].mark`), `figure.title` or `figure.subtitle`.

### A kit

```text
kits/tympan/
  kit.toml
  fonts/        DMSans-Variable.ttf, SpaceGrotesk-Variable.ttf, OFL.txt for each
  symbols/      store.svg, queue.svg, ...
```

```toml
kit = 1
name = "tympan"

[font.sans]
file = "fonts/DMSans-Variable.ttf"
sha256 = "..."

[text.box]             # a text role
font = "sans"
size = 16
weight = 650
tracking = 0
features = ["kern", "liga"]
line_height = 22

[theme.light]
paper = "oklch(99% 0.003 95)"
ink = "oklch(24% 0.04 270)"

[theme.light.color.jade]   # a colour role: one hue, derived tints
base = "oklch(66% 0.15 170)"
# fill, stroke and label tints are derived by the kit's rules unless given
# `solid`, for bars that hold text, is derived from the line unless given: the paper reads on it
# at 4.5 to 1

[box.plain]
radius = 8
stroke = 1.5
padding = [14, 18]

[edge.default]
stroke = 1.5
corner = 8
head = "arrow"         # geometry scales with stroke
label_gap = 6          # label sits above its line; the line is never interrupted

[symbol.store]
file = "symbols/store.svg"
bounds = [-32, -32, 64, 64]
ports = { n = [0, -32], e = [32, 0], s = [0, 32], w = [-32, 0] }
```

- A kit is versioned (`kit = 1`), self-contained and offline: font files are named with their
  SHA-256, symbols are a safe SVG subset (paths, basic shapes, groups, transforms, linear
  gradients; no scripts, text, images or external references).
- Colours are authored in OKLCH or hex and compiled to sRGB when the kit is resolved. That
  conversion uses floating point in `tympan-kit`, outside the kernel.
- A symbol declares its bounds and ports. Bounds are tested by rasterising the symbol.
- One built-in kit, `tympan`, ships inside the binary: a light and a dark theme, a plain box and
  a container that are designed as carefully as the symbols, a small set of symbols, two
  typefaces under the SIL Open Font License.
- A figure names roles, never raw values. Fine control of typography (family, size, weight,
  tracking, features, line height) and colour lives in the kit, where it is set once. A figure
  that needs something the kit lacks points at a local kit that extends the built-in one
  (`extends = "tympan"`).

## Proof obligations

None directly: parsing and kit resolution are tested, not proved. The format is shaped so the
proved parts apply: sizes convert to sub-units exactly, text measurement is rounded outward,
and track sizing is a kernel function (T4 in the [kernel RFC](2026-12-23-kernel-and-checker.md)).

## Design and boundaries

- `tympan-source` owns the figure format; `tympan-kit` owns kits. Both produce types defined in
  `tympan-model` and neither depends on the other.
- Every parsed value keeps its byte span and TOML path (`box.archive.width`, `edge[4].lane`), so
  a diagnostic can point at it and a fix can name the edit.
- The parser accepts TOML 1.1. It never panics on hostile input and bounds its work: at most
  4,096 items and 1 MiB of source.
- A JSON Schema for the figure format is generated from the same definitions and committed, for
  tools that want to validate before running Tympan.

## Compatibility and reversibility

Until 1.0 the format is not frozen, but it does not break in silence: a figure or kit that is
`ok` in one release is read in the next with the same meaning, or gets a named diagnostic that
gives the rewrite as a tried fix, and the release notes list it. Drawings may improve between
releases. At 1.0 the syntax freezes, and changes after that need an RFC amendment (decision P18). Before 1.0 a figure file carries no format version;
whether to require one at 1.0 is an open question below.

## Alternatives

- **A custom text language** like D2's. Friendlier to type, but agents write TOML correctly
  today, unknown-key rejection is free, and spans come with the parser.
- **Nested tables for nested boxes** (`[box.forecasts.box.hourly]`). Rejected by D2: paths grow
  with depth and moving a box between containers rewrites its key.
- **Explicit row and column numbers** instead of areas. Harder to read and to diff; the areas
  block shows the figure's shape at a glance.
- **Raw fonts and colours in the figure.** Rejected: it makes every figure its own kit.

## Evidence and rollout

Parser fixtures for every rule above, a mutation fuzz run that must not panic, and the ten
gallery figures written in the format. If fewer than eight of the ten can be expressed without
`via` waypoints or `offset`, the format is not finished.

## Unresolved questions

- Whether a figure should carry a format version from 1.0.
- Multi-line labels: explicit `\n` is supported from the start; automatic wrapping to a width
  waits for evidence that it is needed.
- Named ports on symbols beyond the four sides.

## Decision log

- 2026-12-23: Typewriter quotation marks and three full stops are set as the marks a compositor
  would choose; no key turns it off in a figure (#190). Accepted under the owner's delegation.

- 2026-12-23: TOML with CSS-like grid areas; nested boxes stay flat, each box its own table with
  its own areas; edges are an ordered array of tables. Accepted by the owner (D2).
- 2026-12-23: Tracks fit their content by default and are fixed on request. Accepted by the
  owner (D3).
- 2026-12-23: Exceptions are declared in the source with a reason. Accepted by the owner (D4).
- 2026-12-23: The key names, the override table, ports and lanes syntax, the role-only rule for
  figures, the kit layout and the built-in kit's contents were accepted under the owner's
  delegation, 2026-12-23. Open to the owner's revision; the syntax freezes at 1.0, and until then
  decision P18 of 2026-12-24 says what may change.
- 2026-12-23: Added inner-gap lanes, self-loops (`from` equal to `to`), `trunk` and `heading`,
  because the gallery briefs (#15) could not be written without them or without absolute `via`
  points. Accepted under the owner's delegation.
- 2026-12-23: With the model (#7): `edge[n]` counts from 0 and `label_at` from 1; `[[allow]]`
  can name labels, notes, arrowheads and the title as well as boxes and edges, without which
  G004, G005 and G008 could not be excused. Accepted under the owner's delegation.
- 2026-12-23: Boxes in one row are equally tall, a box over an odd number of rows is centred on
  the middle one, a self-loop spares straight edges, and a route keeps the kit's clearance from a
  heading it passes. Accepted under the owner's delegation.
- 2026-12-23: With layout (#26): what `align` and `via` mean in detail, and that an override
  changes only what it names. Accepted under the owner's delegation.
- 2026-12-23: The kit format is defined in [`docs/spec/kit.md`](../spec/kit.md), with `[colors]`
  in figures and kits, `kit = "path"` in a figure (`..` allowed within the repository) and no new
  built-in colour role within `kit = 1`. A figure may now state a colour value, in `[colors]` only,
  which amends "a figure names roles, never raw values". Accepted under the owner's delegation
  (#175, #39, #178).
- 2026-12-23: Forks: bare edges from one box to a row of boxes share a stem, as under a `trunk`
  nobody wrote. Accepted under the owner's delegation (#174).
- 2026-12-24: Implementation complete: `[figure.target]` (#35) and a figure's own kit (#39) were
  the last parts. What the format gains from here is decided in the RFCs of the kinds that add to
  it (charts, sequences, tables).
- 2026-12-27: A box or container needs no `label` (#404). No previously valid figure changes:
  tables and sequence participants keep their defaults. Accepted under the owner's delegation.
