# Tympan: a guide for agents

You write a small TOML file that says what the boxes are, how they sit on a grid and what joins
them. Tympan sizes everything, routes the edges, places the labels, checks the result and draws
it. You never give coordinates and nothing places boxes for you: the arrangement is yours.
(No sequence diagrams, charts or text wrapping yet.) A report says `ok` only when the checker passed the finished
geometry: nothing overlaps, nothing leaves the canvas, every label is inside its room. It does
not judge taste, so **look at the picture** before you call a figure done.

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
label = "Proof"
[box.paper]
label = "Paper"
symbol = "store"
color = "jade"
[box.press]
label = "Press"
color = "iris"
[box.dispatch]
label = "Dispatch"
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

The format:

- `areas` is a picture of the grid: one line per row, one word per cell, `.` for empty. A name
  repeated over a rectangle spans it. Every `[box.<id>]` is named
  in exactly one `areas`. Ids match `[a-z][a-z0-9_-]*`.
- A box: `label`, and optionally `note` (a quieter second line), `color` (`blue`, `iris`,
  `jade`, `orange`, `slate`), `symbol` (`store`, `queue`, `service`, `document`, `screen`).
  `\n` in a label breaks the line; nothing wraps by itself.
- A **container** is a box with its own `areas`; its children are ordinary `[box.<id>]` tables.
- An `[[edge]]`: `from`, `to`, and optionally `label`, `id`, `color`. `from = to` is a loop.
  Give an edge an `id` if you will talk about it: without one it is `edge[n]`, counted from 0.
- Unknown keys are errors, so a typo never passes silently.

## The loop: write, check, fix, look, refine

```console
$ tympan check figure.toml --format text
figure.toml: ok, 0 error(s), 0 warning(s), canvas 770 x 289
$ tympan render figure.toml -o figure.png
```

Leave `--format text` out to get JSON. Then **open the PNG and look**. Exit status 0: passed. 1:
findings. 2: the input could not be used (bad TOML, unknown key, bad arguments). A run that
fails writes no file.

## Choosing an arrangement

Put boxes that are joined in neighbouring cells; edges then are straight or turn once.

| What you have | Arrange it as |
|---|---|
| A pipeline | One row, in order |
| A side branch or a store | A second row, under the box it belongs to |
| Several sources, one sink | A column of sources; the sink beside them, spanning their rows |
| One source, several sinks | The mirror of that, or a container of the sinks and one edge to it |
| A way back (retry, feedback) | An edge with `lane = "below"` or `"above"`, so it goes round |
| A hub | The hub in the middle, spanning rows; its neighbours left and right |
| Parts of one thing | A container, with one edge to the whole rather than one per part |

A wide figure shrinks its type on a page. Above about 15 boxes, group or split.

## Refining without disturbing the rest

Keep the version you are changing, edit, and ask what the edit did:

```console
$ cp figure.toml before.toml
```

```toml into figure.toml
[[edge]]
from = "proof"
to = "press"
label = "signed off by the customer"
```

```console
$ tympan check figure.toml --before before.toml --format text
figure.toml: ok, 0 error(s), 0 warning(s), canvas 884 x 289

changes against before.toml:
  source: edge[1].label "signed off" -> "signed off by the customer"
  canvas: 770 x 289 -> 884 x 289
  what the edit names:
    resized edge[1].label: 66.04 x 13.48 -> 180.94 x 13.48, its corner 0.39 left
    same path, new lengths: edge[1]
  what followed:
    moved 114 right: edge[2], edge[3], press, dispatch, paper
  unmoved: 7 other(s)
```

Read it as: did only what I meant happen? Here what is right of the label moved 114 to make room,
and nothing else. In JSON this is `changes`; `"same": true` means nothing differs.
`--before -` reads the old version from standard input, so one that only git has needs no file:
`git show HEAD:figure.toml | tympan check figure.toml --before -`.

**Look hard at `rerouted`.** Edges without `lane` or ports are routed afresh on every run, so an
edit elsewhere (even a longer title) can send one another way. If that is not wanted, pin it
with `lane`, `from_port` or `to_port`, and check again.

What moves what: a longer text widens its column or gap, and what is to the right or below
moves. Boxes in one row are equally tall, so a `note` on one heightens all. `offset` and
`label_offset` move only what they name (and the lines that end on a moved box).

### Which override for which wish

Take the first row that can say it. Every override is checked like the rest.

| The wish | Write |
|---|---|
| "These belong together / in one line" | Change `areas` |
| "A bit more room between these columns" | `column_gap = ["fit", 96, "fit"]` in `[figure]` (rows: `row_gap`) |
| "That column should be wider / all alike" | `columns = ["fit", 240, "fit"]` (rows: `rows`) |
| "This box bigger" | `min_width`, `min_height` (or `width`, `height`, which can be too small) |
| "Top of the cell / fill the cell" | `align = "start"`, `"end"`, `"center"`, `"stretch"`, or `["start", "center"]` for x and y |
| "Go round the other way" | `lane = "above"`, `"below"`, `"left"`, `"right"`, `"row:1"` (the gap after row 1), `"column:2"` |
| "Leave from that side" | `from_port = "s"`, `to_port = "w:1/3"` or `"n:+12"` |
| "Two edges as one line" | the same `trunk = "name"` on both, which share a `from` or a `to` |
| "Label on the other stretch / a bit lower" | `label_at = 2` (leg, from 1), `label_offset = [0, -4]` |
| "Just nudge it" | `offset = [dx, dy]` on a box |
| "Route exactly here" | `via = [[x, y], ...]`, last resort: it does not follow later edits |

`column_gap` lists one entry per gap (columns minus one); write `"fit"` for those to leave
alone. A gap is never silently clipped: too small is an error. The kit's gaps are 48 between
columns and 36 between rows, grown to hold labels. To know a gap now, run `tympan check
figure.toml --geometry` and subtract: the next box's `x` minus this box's `x + width`.

## Reading a failing report

```toml broken.toml
[figure]
areas = "desk loan"
[box.desk]
label = "Front desk of the library"
width = 180
[box.loan]
label = "Loan"
[[edge]]
from = "desk"
to = "loan"
```

```console
$ tympan check broken.toml --format text
broken.toml: failed, 2 error(s), 0 warning(s), canvas 366 x 106

error G004 label-overflow at broken.toml:5:9
  The label "Front desk of the library" of box 'desk' is 57.08 units wider than the room reserved for it (195.08 x 16.07 against 138 x 24) and sticks out by 28.11 units on the left and 28.98 units on the right (set here: width = 180 on 'desk').
  fix: Set box.desk.width from 180 to 238 (line 5): tried, ok
  fix: Remove box.desk.width = 180 (line 5): tried, ok

error G002 outside-parent at broken.toml:5:9
  The label "Front desk of the library" of box 'desk' reaches outside its enclosing box 'desk' by 7.11 units on the left and 7.98 units on the right (set here: width = 180 on 'desk').
  follows from the G004 at line 5: fix that one
```

```json broken.toml
{ "ok": false,
  "diagnostics": [ { "code": "G004", "severity": "error", "cause": null,
    "fixes": [ { "title": "Set box.desk.width from 180 to 238", "tried": true,
      "edits": [ { "path": "box.desk.width", "op": "set", "line": 5, "text": "238" } ] } ] } ] }
```

- **Apply the first fix** unless you have a reason not to: it was run and it removed the error.
  `edits` give `span` (bytes of the source) and `text` to put there. No command applies them.
- `tried, ok` means the checker passes, not that it looks well. Look, especially after a fix
  that changes a `lane`.
- A diagnostic with `cause` follows from another: fix that one. `tympan explain G004` says
  what a code means.

| Code | It means | Usual repair |
|---|---|---|
| S002, S003 | Bad TOML, unknown key | Fix the line it names |
| S007 to S012 | `areas` rows, shapes, names, endpoints | Make `areas`, boxes and edges agree |
| G001, G002 | Outside the canvas or its container | Smaller `offset` or `label_offset` |
| G003 | Boxes too close | Remove an `offset`, widen the gap |
| G004, G005 | A label does not fit or collides | Widen the box or gap, `\n`, `label_at` |
| G006, G012 | An edge through a box, or no way | Neighbouring cells, or a `lane` |
| G007, G008 | Edges along each other, or through a label | Another `lane` or port, `trunk`, `label_at` |
| G010 | A fixed size too small | Raise it or write `"fit"` |
| S020 | `--before` file cannot be used | Give the old source as it was |

If a finding is intended, say so in the source with a reason: an `[[allow]]` table with `code`
(G001 to G009), `items` (one or two ids, such as `["badge", "shelf"]`) and `reason`. One that
matches nothing is an error (A001), so never add one ahead of time.

## Look at it

```console
$ tympan render figure.toml -o figure.png --width 900
```

Open the image. The checker does not report crossings yet, nor detours, needless bends, a
line that hugs a title, or a figure that reads in the wrong order. Those are yours to see.
`--theme dark` draws the dark theme; `--themes light,dark` draws `figure.light.svg` and `figure.dark.svg` from `-o figure.svg`.

## In Markdown

Name the figure's source in a comment on a line of its own:

```markdown page.md
<!-- tympan: figure.toml -->
```

```console
$ tympan md render page.md
$ tympan md check page.md
```

`md render` draws it light and dark, with your `alt` (write one), after the comment; `md check`
exits 1 when an image is older than its source. Commit source and images together.
