# Tympan: a guide for agents

`ok` is not the same as good: **open the PNG** before you publish. The checker passed the finished geometry,
apart from stated exceptions; a line may still take the long way round. Read the `W` warnings too.
You write a small TOML file saying how boxes sit on a grid and what joins them. Tympan sizes the boxes, routes
edges, places labels and checks the result. You rarely give coordinates: `offset` and `via` are a last resort.
Who calls whom, in order, is a **sequence diagram**, written another way: `tympan guide sequence`.
No `tympan` here? On Linux x86_64, `curl -fsSL https://tympan-dev.github.io/install.sh | sh` installs the newest release, when there is one, without root.

## A figure

```toml figure.toml
[figure]
title = "Orders through a print shop"
alt = "Orders come in, are proofed, printed and sent out. A bad proof goes back."
areas = """
intake  proof  press  dispatch
.       .      paper  .
"""
[box.intake]
label = "Orders"
note = "by mail or in person"
color = "blue"
[box.proof]
[box.paper]
symbol = "store"
color = "jade"
[box.press]
color = "iris"
[box.dispatch]
[[edge]]
from = "intake"
to = "proof"
label = "files"
[[edge]]
from = "proof"
to = "press"
label = "signed off"
[[edge]]
from = "paper"
to = "press"
[[edge]]
from = "press"
to = "dispatch"
[[edge]]
from = "proof"
to = "intake"
label = "needs changes"
lane = "below"
```

- `areas` is a picture of the grid: one line per row, one word per cell, `.` for empty. A name
  repeated over a rectangle spans it. Every `[box.<id>]` is named in exactly one `areas`. Ids
  match `[a-z][a-z0-9_-]*`. A **container** is a box with its own `areas`.
- Without `label`, a box or container says its id in words: `_` and `-` become spaces and the
  first letter a capital. `[box.rain_gauge]` alone says “Rain gauge”. Write `label = ""` for no words.
- Colours: `blue`, `iris`, `jade`, `orange`, `red`, `green`, `pink`, `cyan`, `slate`. Edges are neutral (`slate`) unless `[[edge]]` states `color` or `[figure]` sets `edge_color = "target"` or `"source"`. Own colours: `[colors]` with `brand = "#B4530F"`, then `color = "brand"`; a value is never written at `color`. A line that would not be seen is drawn lighter or darker. A look of your own: `tympan guide kit`. Symbols: `store`, `queue`, `service`, `document`, `screen`. Long labels wrap automatically (`wrap = false` turns it off; `\n` forces a break). Inline `` `code` ``, `**bold**` and `*italic*` work in labels (`\`` and `\*` escape). Type `'`, `"` and `...`: they are set as ’ “ ” and …, but for `5' 10"` after a digit; hyphens stay. Every key:

| Table | Keys |
|---|---|
| `[figure]` | `title`, `alt`, `areas`, `theme`, `kit`, `edge_color` (`"neutral"`, `"target"`, `"source"`), `math` (math between `$`: `tympan guide math`), `wrap` (`true` or `false`), `columns`, `rows`, `gap` (one size for all), `column_gap`, `row_gap`, `padding` (room inside the edge), `target` (`width_px`: the page's pixels, W014 if type is small there; with `min_px`, or on paper `width_mm` and `min_pt`: G011) |
| `[box.<id>]` | `label`, `note` (a quieter line), `color`, `role` (`"primary"` for focus, `"quiet"` for background), `symbol`, `width`, `height`, `min_width`, `min_height`, `align`, `align_with` (`{ x = "id", y = "id" }`: pin centres equal symmetrically across containers), `offset`, `reveal` (the first step it is seen in, for slides), `wrap`, `shape` (`cylinder`, `document`, `hexagon`, `queue`, `diamond`, `pill`, `oval`, `circle`, `person`, `cloud`, or `text`: only the words, as a footnote or a remark, flush with the side `align` says), `border` (`"dashed"`: planned; `"dotted"`: a loose group; `"thick"`: the box that matters), `style`, `text`, `table` (a table of data: a string with a row to a line, `id: integer PK`, `code: text unique`, `... 3 more columns`; `member_id: integer -> member.id` draws the line to that row, with crow's feet; its head is the `label` or the id; no `note`, `symbol`, `shape`, `style`, `text` or `areas` beside it) |
| a container, also | `areas`, `heading` (`"nw"`, `"n"`, `"ne"`, `"sw"`, `"s"`, `"se"`), `columns`, `rows`, `gap`, `column_gap`, `row_gap`, `padding` |
| `[[edge]]` | `from`, `to` (equal: a loop; `loan.due`: a row of a table; either may be a list of box ids), `id`, `label`, `from_label`, `to_label` (small text next to an end, such as `1` or `0..*`), `color`, `lane`, `from_port`, `to_port`, `from_head`, `to_head`, `trunk`, `via`, `label_at`, `label_offset`, `style`, `text`, `reveal`, `wrap` |
| `[[key]]` | `label` and at least one of `color`, `style` (`"solid"`, `"dashed"`, `"dotted"`, `"thick"`), `border`, `shape` (not `"text"`); unused entries fail with A002 |

Edge `style`: `"dashed"`, `"dotted"`, `"thick"`. `to_head` (default `"triangle"`), `from_head` (`"none"`):
`none`, `triangle`, `open`, `hollow-triangle`, `diamond`, `hollow-diamond`, `circle`, `hollow-circle`, `cross`,
`cf-one` (zero or one), `cf-many` (zero or many), `cf-one-required` (one), `cf-many-required` (one or many). Else `style`, `text` name kit roles; no `id` is `from>to`.

## The loop: write, check, fix, look, refine

```console
$ tympan check figure.toml --format text
figure.toml: ok, not clean, 0 error(s), 7 warning(s), canvas 550 x 260
contrast, light: text on a fill Lc 92.4 at the least ('intake.note'; needs Lc 80), text on the paper Lc 100.1 ('intake>proof.label'; needs Lc 75), lines Lc 47.3 ('paper'; needs Lc 30)
contrast, dark: text on a fill Lc 84.3 at the least ('intake.note'; needs Lc 80), text on the paper Lc 89.6 ('intake>proof.label'; needs Lc 75), lines Lc 34.1 ('press'; needs Lc 30)
reading:
  row 1, left to right: Orders, Proof, Press, Dispatch
  row 2: Paper, under Press
  Orders -> Proof "files", straight
  Proof -> Press "signed off", straight
  Paper -> Press, straight up
  Press -> Dispatch, straight
  Proof -> Orders "needs changes", round below
  3 of 5 lines run right or down; 0 cross

warning W038 empty-quarter at figure.toml:1:1
  The bottom-left quarter of the diagram holds no boxes (1 empty quarter, limit 0). No cure was found.

warning W041 against-flow at figure.toml:1:1
  2 edges run against the dominant right flow (3 with flow, limit 0 against). No cure was found.

warning W037 full-gap at figure.toml:4:9
  Gap 'column_gap[0]' is 86% filled by labels or routes (limit 85%). No cure was found.

warning W037 full-gap at figure.toml:4:9
  Gap 'column_gap[1]' is 86% filled by labels or routes (limit 85%). No cure was found.

warning W034 hollow-box at figure.toml:13:1
  Box 'paper' (120 by 44 units) is 81% empty (19% filled, limit 80% empty). No cure was found.

warning W032 parted-pair at figure.toml:19:1
  Reciprocal edges 'intake>proof' (e/w) and 'proof>intake' (s/s) meet their boxes on different sides (2 parted ends, limit 0). No cure was found.

warning W029 long-way-round at figure.toml:33:1
  'proof>intake' runs 251 units for 147 direct (104 units extra, over 1.5x and limit 100). No cure was found.
$ tympan render figure.toml -o figure.png --width 830
```

`check` snaps to `target = { width_px = 830 }` (830 by default). Give `check` and `render` the same `--width PX` and `--scale N` (default 1) to test the PNG's pixels; `render` alone defaults to canvas width.
A wider page does not enlarge a figure. Add `--upscale` to both commands to fill it (`upscale=true` in a Markdown PNG marker). `--scale 2` doubles the pixels, not the size on the page.
The default JSON report lists `reading`, `contrast` and the pixel grids tried (`judged`) for every kit theme, even with `--theme` (that theme first). An unsnapped SVG omits `judged`.
Exit 0: passed. 1: findings (X002: try the width named). 2: unusable input. A failed run writes no file.
`--theme dark` draws dark (PNG text can be a third heavier than SVG in a browser); `--themes light,dark` draws `figure.light.svg` and `figure.dark.svg` from `-o figure.svg`.
`--transparent` leaves the paper out, for a slide: use the theme nearest its ground (contrast is judged on the theme's paper), and PNG for a chart. `--selectable-text` writes SVG `<text>` with embedded subsetted WOFF2 fonts (for search and copy-paste). `reveal` steps, `--frames`: `tympan guide frames`.
**Warnings** never block until promoted (W022 blocks): crossings (W001), faint text (W002), uneven gaps (W003), chart parts too alike (W007 to W011), words set as math (W012), math without
its key (W013), small type including headings and table keys (W014), a bar value left out (W015), Unix times (W016), a line off a
box's middle (W017), crowded words (W018), a doubled total (W019), an unnamed range (W020), a timeline arrow with too many turns (W021), faint lines (W026), replaceable `offset` (W027), and reading rules (W022–W025, W028–W041; `[[allow]]` requires `max`; W004/W006 retired into W029/W028).

## Choosing an arrangement

Put joined boxes in neighbouring cells:

| What you have | Arrange it as |
|---|---|
| A pipeline | One row, in order |
| A side branch or a store | A second row, under the box it belongs to |
| Several sources, one sink | A column of sources; the sink beside them, spanning their rows |
| One source, several sinks, or a hub | Mirrored or centred, spanning rows; or a container of the sinks |
| A hub that several lines should enter level | On the spanning box, try `align = ["center", "stretch"]` |
| A way back (retry, feedback) | An edge with `lane = "below"` or `"above"`: it takes the nearest free gap on that side |
| Parts of one thing | A container, with one edge to the whole rather than one per part |
| A lane for each actor (swimlanes) | A container for each lane: `tympan guide recipes` |
| A tree or a decision | Children in one row or column on one side, a bare edge each: the lines share a stem |

**Aiming for a width.** Box text is 14 units, edge labels 12, and figures target 830 px by default. Keep
the canvas under 830 to draw at 1:1 without downscaling: fewer columns (stack a container's children, bend a pipeline into a second row); long labels wrap automatically. Then `render --width 830` and look.

## Refining without disturbing the rest

Keep the version you are changing, edit, and ask what the edit did:

```console
$ cp figure.toml before.toml
```
```toml into figure.toml
[[edge]]
from = "proof"
to = "press"
label = "signed off by the client"
```

```console
$ tympan check figure.toml --before before.toml --format text
figure.toml: ok, not clean, 0 error(s), 7 warning(s), canvas 546 x 260
contrast, light: text on a fill Lc 92.4 at the least ('intake.note'; needs Lc 80), text on the paper Lc 100.1 ('intake>proof.label'; needs Lc 75), lines Lc 47.3 ('paper'; needs Lc 30)
contrast, dark: text on a fill Lc 84.3 at the least ('intake.note'; needs Lc 80), text on the paper Lc 89.6 ('intake>proof.label'; needs Lc 75), lines Lc 34.1 ('press'; needs Lc 30)
reading:
  row 1, left to right: Orders, Proof, Press, Dispatch
  row 2: Paper, under Press
  Orders -> Proof "files", straight
  Proof -> Press "signed off by the client", straight
  Paper -> Press, straight up
  Press -> Dispatch, straight
  Proof -> Orders "needs changes", round below
  3 of 5 lines run right or down; 0 cross

warning W038 empty-quarter at figure.toml:1:1
  The bottom-left quarter of the diagram holds no boxes (1 empty quarter, limit 0). No cure was found.

warning W041 against-flow at figure.toml:1:1
  2 edges run against the dominant right flow (3 with flow, limit 0 against). No cure was found.

warning W037 full-gap at figure.toml:7:9
  Gap 'column_gap[0]' is 86% filled by labels or routes (limit 85%). No cure was found.

warning W034 hollow-box at figure.toml:20:1
  Box 'paper' (120 by 44 units) is 81% empty (19% filled, limit 80% empty). No cure was found.

warning W032 parted-pair at figure.toml:30:1
  Reciprocal edges 'intake>proof' (e/w) and 'proof>intake' (s/s) meet their boxes on different sides (2 parted ends, limit 0). No cure was found.

warning W036 label-sides at figure.toml:30:1
  Level lines in one row place labels on different sides ('intake>proof' above, 'proof>press' below; 1 flipped, limit 0). No cure was found.

warning W029 long-way-round at figure.toml:48:1
  'proof>intake' runs 251 units for 147 direct (104 units extra, over 1.5x and limit 100). No cure was found.

changes against before.toml:
  source: edge[1].label "signed off" -> "signed off by the client"
  canvas: 550 x 260 -> 546 x 260
  what the edit names:
    resized proof>press.label: 58.14 x 12.18 -> 54.13 x 41.67, its corner 0.25 left, 25.06 down
    same path, new lengths: proof>press
  what followed:
    moved 4 left: paper>press, press>dispatch, press, dispatch, paper
  unmoved: 7 other(s)
```

Read it as: did only what I meant happen? In JSON this is `changes`; an unusable old version is the error S023.
`--before -` reads standard input: `git show HEAD:figure.toml | tympan check figure.toml --before -`.

**Look hard at `rerouted`.** Edges are routed afresh on every run. Pin an edge with `lane`, `from_port` or `to_port`.

What moves what: a longer text wraps within its default measure before widening its column or gap. A
leaf box keeps its own width (on the kit's short scale) and height, centring in its cell (`align =
"stretch"` fills the column), while sibling containers in one row share top and bottom. In a taller
row (beside a container, say) a box stands level with what it is joined to. `label_offset` moves
its label alone. `offset` moves its box, what it holds and the lines that end on it, and nothing
else: every gap stays.

### Which override for which wish

Take the first row that can say it.

| The wish | Write |
|---|---|
| "These belong together / in one line" | Change `areas` |
| "A bit more room between these columns" | `column_gap = ["fit", 96, "fit"]`, one per gap (rows: `row_gap`); gaps are 28 and 30 unless labels need more |
| "That column should be wider / all alike" | `columns = ["fit", 240, "fit"]` (rows: `rows`) |
| "This box bigger" | `min_width`, `min_height` (or `width`, `height`, which can be too small) |
| "Top of the cell / fill the cell" | `align = "start"`, `"end"`, `"center"`, `"stretch"`, or `["start", "center"]` for x and y |
| "Line up two boxes across containers" | `align_with = { x = "other" }` or `{ y = "other" }` (symmetric; survives label edits) |
| "Go round the other way" | `lane = "above"`, `"below"`, `"left"`, `"right"`, `"row:1"` (the gap after row 1), `"column:2"` |
| "Leave from that side" | `from_port = "s"`, `to_port = "w:1/3"` or `"n:+12"` |
| "Not on the shared stem" | a `from_port` on that edge |
| "Two edges as one line" | the same `trunk = "name"` on both, which share a `from` or a `to`; they are one line until they part, and if their colours differ, the shared stretch is grey |
| "Label on the other stretch / a bit lower" | `label_at = 2` (leg, from 1), `label_offset = [0, -4]` |
| "Just nudge it" | `offset = [dx, dy]` on a box |
| "Route exactly here" | `via = [[x, y], ...]`, last resort: it does not follow later edits |

## Reading a failing report

```toml broken.toml
[figure]
wrap = false
areas = "desk loan"
[box.desk]
label = "Front desk of the library"
width = 120
[box.loan]
label = "Loan"
[[edge]]
from = "desk"
to = "loan"
```

```console
$ tympan check broken.toml --format text
broken.toml: failed, 2 error(s), 0 warning(s), canvas 256 x 100
reading:
  row 1, left to right: Front desk of the library, Loan
  Front desk of the library -> Loan, round above
  1 of 1 lines run right or down; 0 cross

error G004 label-overflow at broken.toml:6:9
  The label "Front desk of the library" of box 'desk' is 66.62 units wider than the room reserved for it (160.62 x 13.95 against 94 x 18) and sticks out by 32.93 units on the left and 33.7 units on the right (set here: width = 120 on 'desk').
  fix: Set box.desk.width from 120 to 188 (line 6): tried, ok
  fix: Set box.desk.label to "Front desk\nof the library" (line 5): tried, ok

error G002 outside-parent at broken.toml:6:9
  The label "Front desk of the library" of box 'desk' reaches onto or past the border of its enclosing box 'desk' by 20.93 units on the left and 21.7 units on the right (set here: width = 120 on 'desk').
  follows from the G004 at line 6: fix that one
```

```json broken.toml
{ "ok": false, "diagnostics": [ { "code": "G004", "severity": "error", "cause": null,
  "fixes": [ { "title": "Set box.desk.width from 120 to 188", "tried": true,
    "edits": [ { "path": "box.desk.width", "op": "set", "line": 6, "text": "188" } ] } ] } ] }
```

```console
$ tympan fix broken.toml
```
**`tympan fix` applies tried fixes**, checking after each and keeping only improvements (`--dry-run` previews, `--code CODE --fix N` chooses another, `-o OUT` writes elsewhere; never writes an `[[allow]]`). A diagnostic with `cause` follows from another: fix that one; see `tympan explain CODE`, `COMMAND --help`.
Otherwise: `S` codes, fix the line named; G001–G003, smaller `offset` or wider gap; G004–G005, wider box or gap, `\n`, `label_at`; G006–G008, G012, `lane`, port, `trunk` or neighbouring cells; G010, larger size or `"fit"`.

If a finding is intended, declare an `[[allow]]` with `code` (G001–G009 or a warning), `items` (the ids of its `subjects`) and `reason`; an unused one is A001, so never add one ahead of time.

## Sequences, charts and other topics

A figure may be a chart instead of boxes: **line, bar, area and scatter charts**, from data in the source or in a `.csv` or `.json` file, with series, lines, bands and marks. Read the topic first.
| Topic | Read it with |
|---|---|
| Sequence diagrams | `tympan guide sequence` |
| Charts | `tympan guide charts` |
| Timelines: a plan with dates, in lanes | `tympan guide timelines` |
| Math | `tympan guide math` |
| Drawing it in another app (`check --plan`) | `tympan guide plan` |
| Trees and decisions | `tympan guide trees` |
| Swimlanes, a box that stands out, heading case, GIF | `tympan guide recipes` |

## In Markdown

Name a figure's source in a comment on its own line. `md render` draws it light and dark with its `alt`; `md check` exits 1 when an image is stale. 
```markdown page.md
<!-- tympan: figure.toml -->
```

```console
$ tympan md render page.md
$ tympan md check page.md
```
