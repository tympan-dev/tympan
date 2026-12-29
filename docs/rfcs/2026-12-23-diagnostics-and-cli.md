---
rfc: "2026-12-23-diagnostics-and-cli"
title: "Diagnostics, the JSON report and the command line"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-23
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/4
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Diagnostics, the JSON report and the command line

## Summary and motivation

The author of a Tympan figure is usually an agent that cannot look at the result. The report is
how it sees. So the report is JSON first, every problem has a stable code, the exact measurement,
the place in the source that caused it, and where possible a fix that Tympan has already tried
and found to work.

## Observable behaviour

### Commands

```console
$ tympan check FIGURE [--kit DIR] [--theme NAME] [--width PX]...   # report only
$ tympan check FIGURE --before OLD                                 # and what changed since OLD
$ tympan render FIGURE -o OUT.svg|OUT.png [--width PX] [--scale N] [--theme NAME] [--selectable-text]
$ tympan explain CODE                                             # the catalogue entry for a code
$ tympan guide [TOPIC]                                             # docs/guide.md, how to write a figure, or docs/guide/TOPIC.md
$ tympan md check|render FILE.md... [--format json|text]          # Markdown embedding (0.2.0)
```

- The report is written to stdout as one JSON object. `--format text` prints a human rendering
  of the same data. Nothing else is written to stdout. `md` prints `tympan.md-report/v1`, which
  holds a `tympan.report/v1` for each figure ([export RFC, "Markdown"](2026-12-23-export-and-snapping.md#markdown-020)).
- `tympan COMMAND --help`, or `-h`, prints that command's options and their defaults, one
  example and the exit statuses, as plain text, and exits `0`.
- **Exit status**: `0` the figure passed (warnings allowed unless `--deny-warnings`); `1` a scene
  was computed and has findings; `2` the input could not be used (unreadable file, invalid TOML,
  unknown key, missing glyph, bad arguments).
- **A failed run writes nothing.** Artifacts are written to a temporary file and renamed only
  after the report is `ok`. An existing output is left untouched on failure.
- No network, no system fonts, no environment-dependent behaviour.

### The report, `tympan.report/v1`

```json
{
  "schema": "tympan.report/v1",
  "tympan": "0.1.0",
  "ok": false,
  "figure": "readings.toml",
  "kit": { "name": "tympan", "theme": "light", "digest": "sha256:..." },
  "canvas": { "width": 1184, "height": 412 },
  "counts": { "error": 1, "warning": 0 },
  "diagnostics": [
    {
      "code": "G004",
      "slug": "label-overflow",
      "severity": "error",
      "message": "The label of edge[3] is 41.5 units wider than the gap it sits in.",
      "subjects": [
        { "id": "edge[3]", "path": "edge[3].label", "file": "readings.toml",
          "line": 58, "column": 9, "span": [1204, 1214] }
      ],
      "measurements": { "ink_width": 131.5, "slot_width": 90, "overflow_x": 41.5, "overflow_y": 0 },
      "cause": null,
      "fixes": [
        {
          "title": "Set figure.column_gap from 90 to 138",
          "edits": [
            { "path": "figure.column_gap", "op": "set", "old": "90", "value": "138",
              "line": 6, "span": [120, 122], "text": "138" }
          ],
          "tried": true,
          "result": { "ok": true, "errors": 0, "canvas": { "width": 1232, "height": 412 } }
        }
      ]
    }
  ],
  "artifacts": []
}
```

- **Codes are stable.** A code is one letter and three digits and never changes meaning. The
  slug is for reading. The catalogue (`diagnostics.toml`, printed by `tympan explain`) is the
  list of record. The next free number belongs to the pull request that lands first: check main
  again when rebasing, and renumber if it was taken.

  | Class | Meaning | Severity |
  |---|---|---|
  | `S` | Source: syntax, unknown key, bad id, areas not rectangular, value out of range | error, exit 2 |
  | `K` | Kit: missing file, digest mismatch, unknown role, unsafe symbol | error, exit 2 |
  | `T` | Text: missing glyph, unshapeable run | error, exit 2 |
  | `G` | Geometry: the checker's rules G001 to G009, track misfit G010, declared type size not met G011, no route without a lane G012 | error, exit 1 |
  | `A` | Exceptions: an `[[allow]]` that matches nothing (A001) | error, exit 1 |
  | `W` | Taste: crossings W001, low contrast W002, uneven gaps W003, long detours W004, type too small on a page W005, a bend that a move removes W006, a straight line off the middle of a box W017, a line crowding words not its own W018, a total stacked on its own parts W019, an unnamed range among nested ones W020 | warning |
  | `X` | Export: output too large, snapping made a finding at this size, an embedded image out of date (X003), a figure that has no drawing plan (X004) | error, exit 1 |
  | `M` | Markdown embedding: a marker, a path or a file that cannot be used (M001 to M003) | error, exit 2 |
  | `I` | Internal: Tympan could not finish. Never treat a missing report as clean | error, exit 2 |

Warnings are few and sure, and are given only for a figure with no error. W001 names each pair of
edges that cross. Its fix, when one is found, is a change that was tried, parts the two, leaves
fewer crossings and no more bends, no longer lines and no larger canvas: two boxes of one size in a
row or column of `areas` exchanged, a `lane` given or removed, or a side for an end. W005: shown 1000 pixels wide, the smallest label other than a heading is under
10 pixels high; a figure with `[figure.target]` states its own requirement instead (G011). W006: an
edge with two bends, alone on both of its box sides and not routed by hand, that aligning or nudging
one of its boxes draws straight with nothing else bent more, no larger canvas and no more crossings.
Its fix is the move that was tried. W002: a text's WCAG 2 contrast with the fill painted behind it (or the paper) is under 4.5 to 1,
or under 3 to 1 for text of 24 units and more, in the light or the dark theme whichever the run
asks for. W003: three boxes in a row or column, spaced by two gaps that differ by 6 units or more
but by at most a quarter, neither holding an edge label, in a grid that states no gap on that
axis, when pinning the gap was tried and makes them equal. W004: an edge over twice the distance between its ends that a tried
change (without its `lane` or `via`, or with a lane when it has neither) draws in two thirds of
the length with nothing else worse.
W014: shown at the width asked for, on the command line or as the figure's `width_px`, the
smallest type is under the kit's `min_px`; a fix, where one is offered, was tried.
G011 is `em * width_mm * 720 >= min_pt * canvas * 254`, or for a stated `min_px`
`em * min(width_px, canvas) >= min_px * canvas`, in exact integers; the first is decided by the
kernel (`print`, theorem T6), the second in the engine. For W005, W014 and G011 alike a line counts at the size
it is set in: the scripts and fraction parts of math are not counted.

- **Measurements are exact.** Numbers are scene units. Sub-units are 1/1024, so every value is an
  exact binary fraction and prints without rounding. **Messages are for reading**: a computed
  number there has at most two decimals, rounded up for what is painted, needed or to be moved and
  down for the room there is. What is quoted from the source is as written.
- **What an amount says to do depends on the code.** An agent repairs from these, so
  `tympan explain CODE` says for each which measurement is a move and which only a size. Where
  those words and the statement of what a finding claims (`proofs/Proofs/Exact.lean`) disagree,
  the statement wins.

  | Code | Measurements | What they are |
  |---|---|---|
  | G001, G002, G004 | `overflow_x`, `overflow_y`; `overflow_left` and the other sides | How far it sticks out, the worse side of each axis and not their sum. Sticking out on both sides of an axis, it is not cured by a move of that size |
  | G003 | `missing_x`, `missing_y` | The clearance less the gap: a move of one of the two, on either axis alone |
  | G005 | `overlap_x`, `overlap_y` | The size of the shared area, not a move |
  | G006, G008 | `past_left` and the other ways | A move of the line, bend or arrowhead that way alone |
  | G006 along a border | `clear_x` or `clear_y` | A move away from one side only, the first it runs along of top, bottom, left, right |
  | G007 | `clear_x`, `clear_y` | A move of one of the two, on either axis alone |
  | G009 | `overlap_x`, `overlap_y`, or `gap_x`, `gap_y` | A size where a route meets itself, and the space between what should meet; neither is a move |
  | G013, chart lines, A001 | none | |

- **Subjects point at the source**: the id, the TOML path, and the line, column and byte span of
  the value that produced the item.
- **Fixes are tried before they are offered**, and errors of one cause are grouped: see
  [Tried fixes](#tried-fixes).
- **Every key is always there.** A value that does not exist (a kit or canvas the run never got
  to, the id or line of a fault of a whole file) is `null`. `ok` is true only when there is no
  error and a scene was computed with a kit.
- An entry of `artifacts` is `{ "path", "format": "svg" | "png" | "gif", "width", "height" }`, in scene
  units for SVG and device pixels for PNG. A file drawn with `--transparent` adds `"paper": "none"`
  and `"theme_paper": "#rrggbb"`, the paper its colours are measured against.
- **Geometry on request.** `--geometry` adds every placed item's rectangle, route and label slot
  with its id, and every grid's column widths, row heights and gaps, so an agent can reason about
  positions without rendering. It is off by default to
  keep reports small, and is absent unless asked for:
  `"geometry": { "items": [ { "id", "role", "rect", "slot" } ], "routes": [ { "id", "points", "stem" } ], "grids": [ { "id", "columns", "column_gaps", "rows", "row_gaps" } ] }`,
  where a rectangle is `{ "x", "y", "width", "height" }`, a point `[x, y]`, `role` one of `box`,
  `label`, `segment`, `mark`, and `slot` is `null` for all but labels. A grid's `id` is its
  container's, or `null` for the figure's; its sizes are what the keys of the same kind fix.
  A route's `stem` is there only where it runs as one line with others (a `trunk` or a fork)
  and names the first of them.
- **A drawing plan on request.** `check --plan` adds `plan`, how to draw the figure in another app:
  absent unless asked for, `null` unless the report is `ok`, and otherwise an object with a
  `schema` of its own ([plan RFC](2026-12-24-drawing-plan.md)).
- Diagnostics are sorted by severity, then source position, then code, so reports diff cleanly.
  Those that follow from another come right after it.

### Tried fixes

Everything here is one operation: replace bytes of the source, run the whole pipeline on the new
text, compare the errors. An error is compared by its code and the ids it is about. What is
offered is the very bytes that were run.

- **`cause`.** For each override that bears on an error, the figure is run without it. The errors
  then gone, with no new one, follow from that override. The most basic of them (a misfit or a
  missing route before an overlap, an overlap before what it pushes into things) has `cause`
  `null` and carries the fixes; each other has `cause`, its index in `diagnostics`, and no fix.
  Nothing is hidden: `ok` and `counts` are those of every error. Where the message of the first
  does not name the override, a sentence and a subject are added, so that an edge's broken
  waypoint says which `offset` broke it. A misspelt key or id is the cause of what it breaks.
- **A fix** removes every error of its group and adds none, save as under **Not found**.
  `result` is what the figure then is:
  `ok`, the `errors` left, and the `canvas`, `null` if there is no scene. At most two are listed.
- **An edit** is `{ path, op, old, value, line, span, text }`. To apply it, replace the bytes
  `span` of the source with `text`; the spans of one fix do not overlap. `op` is `set`, `add`
  (an empty span; `line` is that of the new line) or `remove`, which takes the whole line, or
  leaves its comment. `old` and `value` are TOML, `null` where there is none.
- **Order of candidates**, smallest change first. A fixed size, gap or track: what a misfit says
  it needs, else the value nearest the old one that works, in whole units. An `offset` or
  `label_offset`: the largest part of it that works, along one axis or in proportion. A port or a
  lane: another side or lane. A waypoint: moved by the distance the message gives. Then removing
  the override. An edge that no override explains may be given a lane, or another leg for its
  label. A misspelt key, id, lane or port that does not parse: the one the message means.
- **Another word for a thing.** A word people write that is no name, listed by the kit under
  `[color_words]` for its colours, or by Tympan for its shapes (`database` for `cylinder`): the
  message says `; its purple is` and the name, and that name is the fix. It is a suggestion and
  never an alias, so a source has one way to say a thing. Where no name is an honest match, no
  word is listed.
- **A key from another diagram language.** S003 gives the [Tympan equivalent](../spec/figure.md#keys-from-other-diagram-languages)
  and the fix where there is one (#406). Each key has its own path: an edge with both `source`
  and `target` can have one corrected while the other still needs attention.
- **A misspelt name.** A colour, box or edge style, text role, symbol, theme or shape that does
  not exist, with exactly one close name (at most a third of the letters differ, a swap of
  neighbours counts once, case not at all): that name. With none or with several close, no fix:
  a guess between two is not offered. The message ends `; did you mean` with the name.
- **A trunk that cannot be had.** Where an edge of a `trunk` is part of a G005, G007, G008 or
  G012 and the figure without that trunk's keys has no error at all, taking them out is offered,
  as the second of the two that are listed, after the best fix that keeps the trunk, or alone where
  there is none. The layout never drops one by itself. (Accepted under the
  owner's delegation, 2026-12-25.)
- **Labels broken into lines.** For G004, and for type too small for where the figure is shown
  (W005, W014, G011), one fix may turn spaces of labels into breaks: the fewest of the widest
  labels and the fewest lines that cure the finding, each label's lines then as even as its
  measured widths allow. A break changes where words stand, not what they say: no word is cut or
  hyphenated, and a break that is there is kept. It takes the second of the two places a list
  holds, after a fix that keeps the author's lines; for a page finding it has a budget of runs of
  its own, the figure's.
  Only the labels too long, or the 16 widest, are broken, a label of more than 48 places to break
  or 400 bytes is not, and nothing is tried for a canvas more than four times too wide, so that
  the work is bounded whatever the figure holds. (Accepted under the owner's delegation, 2026-12-25.)
- **Never offered**: removing a box or an edge, changing the words a reader sees, an `[[allow]]`,
  or anything else for a warning.
- **The bound.** At most 64 candidate runs for one report, of which at most 12 look for causes
  and 24 go to one group. A large figure gets `4000 / (boxes + edges)`, never fewer than 10.
  Runs also stop once the routing work they took, the first run included, reaches the routing
  limit, so a figure that is slow to route is not run again and again.
  There is no clock: equal inputs give equal reports. Release builds, 2026-12-23: a failing check
  of the gallery and example figures with a seeded fault took at most 0.5 s.
- **The routing limit.** Finding the routes of one figure may take 8 million steps (a point of
  the lattice a route is searched on is one, and every edge on every pass is 64), about a second.
  A figure that needs more is S016, with the edges known by then to have no route.
- **Not found.** A parse error or a layout error (a misfit, no route) stops the run before the
  rest is looked at. When the run stopped like that, a fix may let it go further and meet a fault
  that was there already. Such a fix is offered, with `result.ok` false and the errors counted:
  for a suggested name (of a key, an id, a colour, a style, a shape or a theme), unless the edit
  itself caused a new error, one at the value it wrote or a fault of the source in the table it
  wrote to; and for an override when nothing else mends the group and no new error is about the
  items the group is about. Two overrides that must change together are not searched for.


The report also carries `colors`, left out when empty: each colour of `[colors]` whose line the
theme draws other than written, as `name`, `written`, `drawn` and `theme`. It is a statement, not
a finding; W011 is the finding, for a move far enough that the colour is no longer the same one.

The report of a figure without an error carries `contrast` (#330, #369, #393): for each theme
drawn, `theme` and, of each APCA `|L^c|` measure W002 and W026 decide, the text or line nearest
to being too faint as `ratio`, `needs` and `id`, under `text_on_fill`, `text_on_paper`,
`paper_on_solid` and `lines`; a measure without anything drawn is left out. "Nearest" is the
smallest contrast against what text of its size and weight, or a line (`Lc 30`), needs. One
function measures for W002/W026 and for this, so no contrast under its need stands without the
warning or its exception. It is left out where there are errors, since no warnings are given
there. In `--format text` it is one line to a theme after the first. (Accepted under the owner's
delegation, 2026-12-25; extended with APCA `|L^c|` and `lines` / W026, 2026-12-27.)

### What changed since an earlier version

`check FIGURE --before OLD` adds the key `changes` to the report: what differs between the
earlier version of the figure and this one, for an author who has just edited it and wants to
know whether the edit did what was meant, and nothing else.

- **OLD is an earlier source file**, `-` for standard input, so that a version that only git has
  needs no temporary file: `git show HEAD:figure.toml | tympan check figure.toml --before -`.
  Tympan never calls git. A saved report is not accepted (see [Alternatives](#alternatives)).
- **Both versions are laid out by this run**, with the same `--theme` and Tympan, and the same
  kit where `--kit` gives one. Each reads the data files and the kit it names relative to
  itself; standard input is in no folder, so it reads them relative to FIGURE. What a change of
  Tympan itself did to a figure is not shown.
- **The comparison says nothing about the figure.** It never changes `ok`, `counts`,
  `diagnostics` of the figure or the exit status. An earlier version with findings is compared
  as long as it could be laid out.
- **An OLD that cannot be used** (unreadable, empty, not a figure, or one that cannot be laid
  out) is the error S023, which names why; the report otherwise is that of FIGURE and the exit
  status is 2. When FIGURE itself cannot be laid out, `changes` is `null`.

```json
"changes": {
  "before": "old.toml",
  "same": false,
  "source": [ { "op": "set", "path": "edge[1].label", "old": "\"ticket\"", "new": "\"paper ticket\"" } ],
  "canvas": { "before": { "width": 1111, "height": 395 }, "after": { "width": 1231, "height": 395 } },
  "added": [], "removed": [],
  "moved": [ { "dx": 120, "dy": 0, "named": false, "ids": [ "queue", "test", "home" ] } ],
  "resized": [ { "id": "edge[1].label", "named": true, "before": { "x": 290, "y": 82, "width": 37, "height": 10 }, "after": { "x": 291, "y": 82, "width": 156, "height": 13 } } ],
  "routes": [ { "id": "edge[6]", "from": "test", "to": "queue", "named": false, "change": "rerouted",
                "notes": [ "enters queue from below (was above)" ],
                "before": [ [837, 95], [438, 79] ], "after": [ [837, 95], [438, 129] ] } ],
  "unmoved": 9
}
```

- **`source`** lists the values that differ, quoted as written. Layout of the TOML, comments and
  the alignment of `areas` are not differences. `op` is `set`, `add`, `remove` or `move` (an
  edge that changed its place among the edges). A path names things as FIGURE does; a removed
  table or edge as OLD does. `canvas` is `null` when its size did not change.
- **Things** are boxes and containers by id, the text of edges (`edge[2].label`), the title
  (`figure.title`) and routes (by the edge's id or number). A box's own label and note go with
  their box and are listed only when they move inside a box of unchanged size. Rectangles and
  points are in scene units, exact.
- **`moved`** holds the things of unchanged size and shape that moved, one entry for each
  displacement: a column that shifted by 12 is one entry. A label that moved exactly as its
  route did is not repeated. `resized` holds the things whose size changed.
- **`routes`** holds the routes that did not merely move. `rerouted`: the legs run in other
  directions, an end is on another side of its box, or a leg passes the other side of a box.
  `reshaped`: the same shape, longer, shorter or shifted in parts. `notes` says which, and
  which crossings are new or gone.
- **`named`** is true for what the source changes speak of: a box whose table or cells in
  `areas` changed, an edge whose table changed, anything added. All else followed from the
  edit. Tympan does not say which change caused which movement: it does not know that without
  running each change alone.
- **Matching.** Boxes by id. Edges by `id`; then, for the rest, by `from`, `to` and label; then
  by `from` and `to`; several that are alike, in their order. So a renamed box, or an edge
  given another end, is one removed and one added.
- **Charts** are compared with charts; a chart against a figure of boxes is S023. `chart` holds
  what differs in the data and the axes, and is `null` for a figure of boxes. Series are matched
  by `column` and rows by their x. For each series that differs it counts the values added,
  removed and changed, and gives the one that changed most with its x, so that the report stays
  short however many points moved. It names the series that stayed, the ends of an axis that
  differ, and each marked point that is now at another x or value. The settings of a chart,
  its lines, bands and marks are in `source`; the rows of a data table are not. Tick labels and
  the values written at bars are told by the axes and the data and are not listed as things that
  moved. Where both versions read one data file, `shared_files` names it, and the text form
  says so: what the file held before is not known.
- `same` is true when neither the source nor the drawing differs; all lists are then empty.
  `unmoved` counts the things that are exactly where and as they were.

## Proof obligations

None in this RFC. The `G` diagnostics are a rendering of kernel findings; the kernel's exactness
theorem (T1c) is what makes their measurements true. The mapping from finding to diagnostic is
tested with one fixture per code.

## Design and boundaries

- The types (`Diagnostic`, `Subject`, `Fix`, `Report`) are in `tympan-model`; building and
  encoding the report, and trying fixes, are in `tympan-engine`; the catalogue is
  `diagnostics.toml` at the repository root; the committed JSON Schema is
  `schema/report-v1.json`.
- The report is a persisted shape under tauten (`tympan.report/v1`), so changing it fails the
  gate until the change is recorded.
- A code is added with its catalogue entry, a fixture that triggers it and a line in the
  changelog, in one change.

## Compatibility and reversibility

The schema `tympan.report/v1` only gains keys, from 0.1.0 on: removing or changing one needs
`v2`. Codes are never reused. A release that no longer reads a figure or kit that was `ok` says so
with a diagnostic of its own that gives the rewrite as a tried fix (decision P18).

## Alternatives

- **Human text first, JSON as an option.** The reader that matters most is an agent; text is the
  option.
- **A saved report as OLD.** It would compare without laying OLD out again and would show what
  a new kit or Tympan did. But a report holds geometry only when asked for, holds no source, so
  neither `source` nor `named` could be had, and reading reports back would make their shape an
  input to keep accepting. The earlier source is what the author has, in git or beside the file.
- **Guessing the cause of each movement.** A wrong cause is worse than none.
- **Mnemonic-only codes** (`label-overflow`). Easy to read, but renames break consumers. Both are
  given: a fixed code and a readable slug.
- **Fix hints as prose.** The prototype's one prose hint was wrong for the case it fired on. A
  fix that has not been run is a guess, so untried fixes are not offered.

## Evidence and rollout

0.1.0: codes, measurements, subjects, exit statuses, atomic output, the schema and `explain`.
0.2.0: tried fixes, starting with label overflow, track misfit and edge-through-box.

Measured on 2026-12-23 (`crates/tympan-engine/tests/fixes.rs`, `measure_seeded_faults`: 14
gallery and example figures, seed 34, five faults of each kind to a figure). "Broke" counts
the faulted figures that failed.

| Fault | Broke | First fix gives `ok` | Fixes, repeated, give `ok` | Nothing offered |
|---|---|---|---|---|
| Longer box label, width written | 66 | 66 | 66 | 0 |
| Longer edge label, gap written | 19 | 19 | 19 | 0 |
| Narrower fixed size | 69 | 69 | 69 | 0 |
| Smaller gap | 48 | 48 | 48 | 0 |
| Bad offset | 62 | 62 | 62 | 0 |
| Wrong port | 16 | 16 | 16 | 0 |
| Wrong lane | 20 | 20 | 20 | 0 |
| Two of the above at once | 61 | 35 | 51 | 9 |
| Two boxes swapped in `areas` | 6 | 5 | 6 | 0 |

A single injected override can always be repaired by removing it, so the first seven rows say
that the search works, not that any figure can be repaired. No first fix there was a removal.
Letting a stopped run go further (#81), the same seed, before and after: of 60 two-fault
figures, first fix `ok` 37 and 37, repeated 49 and 51, nothing offered 10 and 8.

The gallery records how many edit turns an agent needs to reach `ok` on each figure.

## Unresolved questions

- Whether `--deny-warnings` should be the default in `md check`.

## Decision log

- 2026-12-23: Diagnosis must be easy for an agent (JSON), with stable codes, exact measurements,
  source locations and suggested fixes that have been tried before being offered. Wanted by the
  owner in discussion.
- 2026-12-23: Geometry problems are errors, taste issues are warnings. Accepted by the owner (D4).
- 2026-12-23: The command set, exit statuses, the report shape, the code classes and the
  ordering rule were accepted under the owner's delegation, 2026-12-23. Open to the owner's
  revision; from 0.1.0 the report only gains keys (decision P18, 2026-12-24).
- 2026-12-23: With the model (#7): absent values are `null`; `ok` needs a computed scene; the
  shapes of an `artifacts` entry and of `geometry` are fixed; a diagnostic's slug is filled in
  from the catalogue when the report is built. Accepted under the owner's delegation.
- 2026-12-23: With tried fixes (#34): `cause` on a diagnostic; an edit is bytes to replace, not a
  value to set in a model; `result` may be not `ok`, since a fix answers for its own group; the
  codes S018 (a file cannot be read or written) and S019 (bad usage) replace I001 for those; no
  command applies fixes yet. Accepted under the owner's delegation.
- 2026-12-23: With Markdown embedding (#37): the class `M`, the code X003 and the report
  `tympan.md-report/v1`. Accepted under the owner's delegation.
- 2026-12-23: the report gains `colors`, the stated colours drawn other than written (#175).
- 2026-12-23: `check --before` (#44): OLD is an earlier source, the report's `changes`, and the
  code S023. Accepted under the owner's delegation.
- 2026-12-23: The report section says which measurements are moves and which are sizes, code by
  code, and `tympan explain` says the same. G005 stays a size: changing it would break readers of
  the report. Accepted under the owner's delegation.
- 2026-12-24: `check --plan`, the report's `plan` and the code X004 (#280), by the
  [plan RFC](2026-12-24-drawing-plan.md).
- 2026-12-25: the report gains `contrast` (#330), by the text measures of W002. Accepted under the
  owner's delegation.
- 2026-12-25: a fix may break labels into lines (#329), for G004 and for W005, W014 and G011;
  "changing a text a reader sees" among the fixes never offered now reads "changing the words".
  Accepted under the owner's delegation.
- 2026-12-29: `tympan mcp` (#410): stateless JSON-RPC 2.0 MCP server over stdin/stdout (zero new
  dependencies) exposing `guide`, `check`, `render`, `fix`, and `arrange` purely in memory over
  `tympan-engine`, with optional in-memory `files` map for packs, kits, and data files. A failing
  figure returns its `tympan.report/v1` as a normal tool result; only malformed JSON-RPC calls are
  protocol errors. Accepted under the owner's delegation as a transport extension of this RFC.
