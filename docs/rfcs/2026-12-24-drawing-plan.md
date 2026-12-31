---
rfc: "2026-12-24-drawing-plan"
title: "The drawing plan: how to draw a checked figure in another app"
status: accepted
implementation: partial
authors:
  - claude
created: 2026-12-24
updated: 2026-12-25
issue: https://github.com/tympan-dev/tympan/issues/280
milestone: "0.3.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: The drawing plan: how to draw a checked figure in another app

## Summary and motivation

`tympan check FIGURE --plan` adds a **plan** to the report: one step for each thing to draw, in
drawing order, with its place, its text, its colours and the ends of its lines. An agent that
holds the tools of a drawing app translates the steps into that app's calls. Tympan is then the
agent's eye: a plan exists only for a figure the checker passed, so when the app shows something
else, the agent knows its picture was right and looks at the app, or at its own translation.

`--geometry` is not this. It is the checker's view, 52 rectangles for a figure of 9 boxes and 7
lines, and holds no text, colour, parent or line end.

**Evidence.** A throwaway script joined today's outputs into such a plan for three figures; two
more turned the plan alone into files for two drawing apps, whose own code painted them. Both
faithful translations matched Tympan's drawing at the first attempt with no collision. Four made
wrong on purpose were told apart by comparing the app's numbers with the plan: a wider font, lines
the app routed, labels the app placed, and corners written where middles belong. The same font in
another renderer set text 0 to 7% wider, median 2%.

Out of scope: files for other apps; one app's format as the plan; reading a plan back.

This RFC decides `--plan`. It outlines [the way back](#the-way-back), which gets its own.

## Observable behaviour

### The command

`--plan` is an option of `check`, of the JSON report only, and goes with `--theme`, `--kit`,
`--geometry` and `--before`. It adds one key, `plan`, which is absent unless asked for.

- **`plan` is `null` unless the report is `ok`.** There is no plan of a figure with an error.
- **What has no plan is refused by name**, never left out: the error X004 (exit status 1), whose
  message says what the figure holds that a plan cannot, and what to do instead. The report is
  then not `ok`, as when an export cannot be made (X001). Today that is a chart or a timeline: a chart in
  another app is a picture, so the message says to render one. A sequence is refused
  the same way until it has a kind of step.
  Its message begins by saying that the figure passed its checks, so that nobody looks for a fault
  in the figure.
- A plan is of one theme, that of the run.

### The format, `tympan.plan/v1-draft`

The plan of a small figure, two steps cut:

```json
{
  "schema": "tympan.plan/v1-draft",
  "tympan": "0.1.0",
  "figure": "returned.toml",
  "kit": { "name": "tympan", "theme": "light", "digest": "sha256:df16..." },
  "title": "A returned book",
  "alt": "A book scanned at the front desk goes to the shelves.",
  "canvas": { "width": 392, "height": 223, "paper": "#ffffff" },
  "must_know": { "draw": ["box", "container", "line", "text"], "shape": ["rectangle"], "head": ["triangle"] },
  "type": {
    "box": { "family": "DM Sans", "font_sha256": "8cd0...", "size": 17, "weight": 600, "optical_size": null,
             "line_height": 22, "tracking": 0, "uppercase": false, "features": {} }
  },
  "checked": { "clearance": 12, "line_gap": 1, "allowed": [], "crossings": [] },
  "steps": [
    { "draw": "box", "step": 4, "id": "scan", "parent": "desk", "shape": "rectangle",
      "rect": { "x": 49, "y": 124, "width": 84, "height": 50 }, "center": [91, 149],
      "in_parent": { "x": 21, "y": 45, "center": [63, 70] }, "radius": 8,
      "color": "iris", "fill": "#f1f0ff", "border": { "color": "#6d37df", "width": 1 },
      "heading": null, "svg": null,
      "text": [ { "id": "scan.label", "role": "label", "type": "box", "text": "Scan", "written": null,
        "color": "#452c88", "align": "center",
        "room": { "x": 70, "y": 137, "width": 42, "height": 24 },
        "ink": { "x": 71.5, "y": 142.375, "width": 38.75, "height": 12.875 },
        "lines": [ { "text": "Scan", "x": 70.5, "baseline": 155 } ], "svg": null, "on": null } ] },
    { "draw": "line", "step": 5, "id": "shelve", "positional": false,
      "from": { "id": "scan", "row": null, "side": "e", "at": 0.5, "fraction": [1, 2], "point": [133, 149], "head": null },
      "to": { "id": "shelves", "row": null, "side": "w", "at": 0.5, "fraction": [1, 2], "point": [250, 149],
              "head": { "kind": "triangle", "color": "#00a887",
                        "box": { "x": 238, "y": 144, "width": 12, "height": 10 },
                        "path": "M250 149L238 144L238 154Z", "line_to": [238, 149] } },
      "points": [[133, 149], [250, 149]], "legs": "e", "corner": 8,
      "color": "jade", "stroke": { "color": "#00a887", "width": 2, "dash": null }, "shared": [],
      "text": [ { "id": "shelve.label", "...": "as above, and",
        "on": { "leg": 1, "share": 0.504, "point": [192, 149], "offset": [0, -14.5] } } ] }
  ]
}
```

**Every key is always there**, `null` or empty where there is nothing, as in the report.

**Units and axes.** Scene units; the origin is the canvas's top left corner, y goes down. A `rect`
is a corner and a size on the canvas, `center` its middle, and `in_parent` both again from the
parent's corner. Apps differ in which of the four they want, and an agent that computes them forty
times gets one wrong.

**Steps** are in drawing order, back to front, which is also a sound order of calls: a parent
before its children, boxes before the lines that join them, a text with its box or line.

**Ids** are the figure's. A box's id stays between runs. An edge without an `id` is `edge[3]`, and
another edge before it changes that: its step says `"positional": true`, and an edge that will be
updated in an app should be given an `id`.

### What each kind of step holds

| `draw` | For | Holds |
|---|---|---|
| `text` | The title | `text` only |
| `container` | A box with a grid | As `box`, and `heading`: `nw`, `n`, `ne`, `sw`, `s`, `se` |
| `box` | Any other box, note included | `parent`, `shape`, `rect`, `center`, `in_parent`, `radius`, `color`, `fill`, `border`, `svg`, `text` |
| `table` | A box with a `table` | As `box`, without `shape`, `heading` and `svg`; and `head`, `rows` |
| `symbol` | A symbol on a box or heading | `id` (`paper.symbol`), `parent` its box, `name`, `rect`, `center`, `in_parent`, `svg` |
| `line` | An edge | `from`, `to`, `points`, `legs`, `corner`, `color`, `stroke`, `shared`, `text` |

- **Shapes.** `shape` is one of the eleven names of a box shape. For all but `rectangle`, `radius`
  is `null` and `svg` is the outline, for an app without that shape. The `border` is painted inside
  `rect`, not centred on it.
- **Tables.** A table is one step, a rounded rectangle in these layers: `fill`; the `head`, a strip
  across the top with its own `rect` and `fill`, its upper corners round by its `radius` and its
  lower ones square; the texts; and the `border`, which runs round the head too. Nothing is painted
  between rows. `text` is the head's words. Each of `rows` has its `id`; `row`, the name the author
  gave it; its `rect`, as wide as the table; `keys`, of `PK`, `FK` and `UQ` those it has; and in
  `text` its words, of the roles `name`, `type` and `keys`. A line that says what is left out is a
  row whose `row` is `null`, with one text of the role `rest`. A dashed border is solid down to
  `border.solid_to`, the foot of the head. The words are set as the entries `table.head`,
  `table.name`, `table.type` and `table.key` of `type`; a kit's own names have no dot.
- **Artwork.** An `svg` is a whole small SVG file, transparent, whose `viewBox` is its place on the
  canvas. It holds paths and gradients only, so it can be handed to an app as an image.
- **Colours** are the resolved `#rrggbb` of the run's theme. `color` on a step is the kit's name of
  that colour, for an app with names of its own, or `null`.
- **Text.** `text` is what is painted, with its lines broken and capitals and quotation marks set;
  `written` is the source where it differs. `type` names an entry of the table `type`. `room` is
  the space the checker kept clear of everything else, `ink` where Tympan's letters lie; so "wider
  than planned" and "past its room" are two things that can be measured. `align` says which way
  text of another width grows. Each entry of `lines` has the start of its baseline.
- **Mathematics.** The `text` of a label with a formula is its source, dollars included, and `svg`
  is the whole label drawn, at its place. Other texts have `svg` `null`.
- **Lines.** `points` run from border to border, bends as sharp corners; `corner` is the radius of a
  bend, at most half of either leg beside it, as far as the line is drawn. `legs` is one letter a
  leg, `wn` for left then up, so that an app's own route is recognised. Each end has its box, the
  side, and where on that side, from its left or top end: `point`, `fraction` (the simplest that is
  within 1/1024 unit of it) and `at`, the same with four decimals. A lane needs nothing of its own:
  it is in `points`.
- **Lines at a row.** An end that names a row has it as `row`, `null` for any other end. Its `side`,
  `at` and `fraction` are of the whole table, so that an app without rows can fix the line too;
  `point` is the middle of that side of the row. What a foreign key refers to is the other end of
  its line, and is not said again in the row.
- **Heads.** The twelve kinds by name, with the box the head lies in, its outline as path data on
  the canvas, and `line_to`, where the line stops so that it does not show through. `null` for none.
- **Dashes.** `dash` is `[on, off]`, or `null`. Tympan fits the gaps so that ends and bends are solid.
  The `border` of a dashed box has a `dash` too, and is solid without one (#321): fitted so that
  corners are solid, and closed where a line ends.
- **Trunks and shared stems.** `shared` has an entry for each `end` where the line may run as one
  with others (a trunk, or a stem that layout shares): `with`, their ids; and, where that stretch is
  painted in another colour, `until` and `color`. Each line still has all its points, so an app may
  draw them over each other.
- **End labels** are texts of the line with the `role` `from_label` or `to_label`.
- **Texts of the figure.** The title and the subtitle each have a step of their own, `figure.title`
  and `figure.subtitle`, with the `role` `title` and `subtitle` (#528).
- **On a line**, a text has `on`: the leg its room is nearest to, counted from 1; the point of that leg
  nearest the middle of the room; that point's share of the whole length; and the offset from it to
  the middle.
- **Exceptions.** `checked.allowed` lists each `[[allow]]`: `rule`, `ids`, `reason`. The promises
  below do not hold for that pair and that rule. `checked.crossings` lists the lines that cross
  and where, so that a crossing in the app is known to be planned.

### How long a plan is

Its reader is an agent, which pays for every byte. The report stays indented; **the plan in it is
printed without white space, one step to a line**. A reader who wants it indented has a JSON tool.
Bytes as printed, of figures in the gallery:

| Figure | Steps | Source | Report | Its `--geometry` | Its `--plan` | The plan, indented |
|---|---|---|---|---|---|---|
| `03-museum-ticket`, the smallest | 10 | 740 | 417 | 11,254 | 8,867 | 20,400 |
| `05-school-timetable`, a middle one | 17 | 1,185 | 421 | 15,358 | 13,814 | 32,616 |
| `11-kayak-out`, nine shapes | 18 | 1,385 | 413 | 12,836 | 18,041 | 36,297 |
| `10-ferry-terminal`, the largest | 37 | 2,409 | 2,794 | 41,307 | 30,763 | 74,075 |

A row of a table is three texts, so tables make a plan long: 31,501 bytes for the six tables, 20 rows
and 6 lines of the fixture `rows-library`.

- **`null` keys are 7 to 9%** of a gallery plan, which is what "every key is always there" costs. It stays:
  a reader never has to ask whether a key is missing or unknown.
- **Artwork is under a quarter**: 24% of `11-kayak-out`, 0 to 7% of the other gallery figures. It
  stays with its step. The figure of every built-in symbol, `examples/symbols.toml`, is the worst at
  46%. Artwork named once in a table would have to give up canvas coordinates; that is the change to
  make in the draft if real figures come to be mostly artwork.

### A reader that meets something unknown

**A reader that meets a `schema`, a `draw`, a `shape` or a `head` it does not know must stop, and
draw nothing.** So that it learns this before the first call and not at step thirty,
`must_know` lists every such word the plan uses. A key it does not know may be ignored: a key is
never added in a way that changes what the known ones mean. What cannot be ignored gets a new word.

### Rounding

- **Boxes, points, baselines and artwork are exact.** Sub-units are 1/1024 unit and print exactly.
- **Ink is rounded outward and room inward**, to 1/8 unit, so these numbers stay short. Where the
  two are so near that the rounded room would not hold the rounded ink, that side of both is
  exact. So ink ⊆ written ink ⊆ written room ⊆ room, always.
- `at` and `share` are for reading and rounded to the nearest; `fraction`, `point` and `offset` say it.

### What is claimed

These are the words of the specification, and `tympan guide plan` repeats them. They are not
strings in each plan.

> **`ok` is said of the figure as Tympan draws it, with the kit and fonts named. It is never said
> of a board, a file or a picture made from the plan.**
>
> The checker passed these places. **If** in a drawing every box and symbol keeps within its `rect`,
> every line within half its `width` of its `points` with its bends no wider than `corner` and its
> heads within their `box`, and every text within its `room`, **then**, but for the pairs in
> `checked.allowed`:
>
> 1. everything is on the canvas, and a box, and a text of a box, inside its parent's border;
> 2. two boxes are at least `clearance` apart on some axis, unless one holds the other;
> 3. no text meets another text, or a box it is not in;
> 4. no line comes within `line_gap` of a text, or of a box, but for the boxes it joins and those
>    that hold an end of it;
> 5. two lines come within `line_gap` of each other only where they cross or are `shared`;
> 6. a line meets the box it joins at `point`, on the side named.

Not claimed: that text fits its room in another font or renderer; that a symbol, or the outline of a
shape that is no rectangle, is clear of its own box's text (Tympan places them so, and tests it);
anything of a route or a place that an app chose. The plan has no key `ok`, so that no part of it
can be quoted as one.

### Scale

An app's sizes are seldom Tympan's. **Multiply every length by one factor, type sizes and line
widths among them, and add one offset to every place, and the claims hold, with `clearance` and
`line_gap` multiplied alike.** They do not hold with two factors, one across and one down, nor with
text left at its size while the boxes change.

Rounding to an app's whole units is the agent's own change, and the claims are not made for it. How
much there is to spare follows from the plan. Moving every side by up to `e` brings two things
nearer by up to `2e`: boxes keep apart while `2e` is under the scaled `clearance`, 12 units in the
built-in kit; a line keeps off a text while `2e` is under the scaled `line_gap`, 1 unit; two texts
may have less than that between them, and a text has what lies between its `ink` and its `room`.
So whole units at a factor of 1 are safe for boxes and just not for a line beside a text; at a
factor of 2 they are safe for both.

### In the app's own font

A plan is of the fonts of its kit, and an app sets text in its own. An author who has that font's
file can ask before drawing whether the text will fit: **a kit of one's own that names the file, and
`tympan check FIGURE --kit DIR --plan`**. It works today and needs nothing new: Tympan sets the
figure in that font, gives each box the width it needs, and says so if a fixed size is too small.
What is left between the app and the plan is the difference between two renderers of one font.
`tympan guide plan` has it as a recipe that is run by a test.

### A draft

The shape is `tympan.plan/v1-draft` until it has been tried on real apps, and **may change in any
release until then**: keys, words and the split into steps. The changelog names each change, and
`tympan` in the plan says which version wrote it. These do not change while it is a draft: the
option, `null` without `ok`, refusal by name, the direction of rounding and the rule to stop.

It freezes as `tympan.plan/v1`, by a later decision recorded here, once agents have drawn from it
through the tools of at least two apps, the owner has seen one drawn on a real board, the way back
has an accepted RFC (it reads by these ids), and sequences and tables have their steps or a decision
to stay refused. A reader of the draft must stop at `tympan.plan/v1`, which it does not know.

`tympan.report/v1` is frozen and only gains the key `plan`: `null`, or an object with a `schema`.
What is inside is the plan's own contract.

## Proof obligations

**No kernel change and no new theorem.**

| Claim | Standing |
|---|---|
| The six statements above, of the rectangles of the scene | **Proved**, as `kernel.md` states them: 1 `check_sound_canvas`, `_parent`; 2 `_boxes`; 3 `_labels`, `_label_box`; 4 `_over_label`, `_through_box`, `_along_border`; 5 `_edges`; 6 `_start`, `_end`. They speak of a label's room, so any ink inside it will do |
| A plan's numbers are those of that scene and of the file Tympan writes | Tested: a picture is built from the plan alone and compared, element by element, with Tympan's own SVG, over the corpus and generated figures, in both themes |
| Written ink holds the ink, written room is inside the room, and holds the written ink | Tested on every side near a multiple of 1/8, and over the corpus |
| Nothing drawn is left out | By construction, and tested: the builder refuses a plan while any entry of the drawing is not in a step |
| `null` unless `ok` | By construction: the report takes a plan only when it is `ok` |

The rebuilt picture is the strongest of these: a key missing from the plan is a picture that differs.

## Design and boundaries

- `tympan-model`: the types, in a file of their own, `plan.rs`; the report's key.
- `tympan-engine`: the builder, from `Placed`, the figure and the kit. It measures and decides
  nothing. A run asks for it as it asks for an SVG (`Want::Plan`).
- `tympan-export`: writes one entry of a drawing as a small SVG, with the writer of the large one.
- `tympan-text`: a font's family name. `tympan-kit`: a font's digest.
- `schema/plan-v1-draft.json`, printed by `tympan schema plan`, and committed plans of five gallery
  figures: a change of the draft shows in them. An entry of its own among tauten's persisted shapes
  comes with the freeze, since it changes the root manifest, which is part of the proof record.
- A new kind of figure or thing decides, in its own RFC, what its step is or that it is refused.

## The way back

The second step, with an RFC of its own. `tympan check FIGURE --drawn READINGS.json` takes what an
app says it drew, as `{ "id", "rect" }` or `{ "id", "points" }` by the plan's ids. Like `--before`,
it lays the figure out again and never reads a plan, and never touches the figure's own `ok`, counts
or exit status. The report gains `drawn`: **against the plan**, what is missing, moved, resized,
rerouted or past its room, grouped by cause; and **as read**, what the kernel finds in the scene the
readings make, with a list of what it could not judge. It speaks of readings, since an app's
numbers can be stale; it says `readings_ok`, never `ok`. Turning an app's data into readings stays
the agent's work.

## Compatibility and reversibility

No existing output changes a byte. A public shape is kept from then on, which is why it is a draft.
A plan holds figure text, as an SVG does.

## Alternatives

- **More keys in `--geometry`.** Its items are the checker's; an agent would have to join legs,
  bends, labels and boxes again, which is the state today.
- **A list of primitives** (rectangle, path, glyph run). Every app makes a box with its text, and a
  connector with its label, in one call; primitives would have to be put back together.
- **An app's own format, or files for apps.** The one that holds all of it writes style strings, which
  no agent checks a board against. A file for an app is a sound feature, and another one.
- **`render -o figure.plan.json`.** The reader is an agent on standard output, and the way back
  belongs beside it.
- **A warning for a chart.** `ok` with an empty plan would be read as a plan of nothing.

## Evidence and rollout

1. The types, the builder, the option, X004, the schema, `tympan guide plan`, goldens for five
   gallery figures, and the rebuilt picture. Every figure of the gallery, the showcase and the
   engine's fixtures gives a plan or is refused by name, and a test says so.
   Tables came later, with the same proof: the picture rebuilt from their plan is the picture (#327).
2. An agent draws from it in real apps. What that changes goes into the draft.
3. The RFC of `--drawn`.

## Unresolved questions

None. The four of the draft are answered in the decision log.

## Decision log

- 2026-12-24: Drafted from a study with an experiment whose verdict the coordinating agent accepted:
  a plan and not an export; one layer of objects with their geometry; `--plan` on `check`; the way
  back as the second step. Changed from the study's format as it asked: a symbol is a step with its
  artwork, a place on a side is a fraction too, positional ids are marked, and the promises are
  fixed words here.
- 2026-12-24: Accepted as a draft format, under the owner's delegation, with these answers. A chart's
  refusal is an error, X004, whose message begins with the figure having passed. Artwork is in the
  plan as whole SVG files, with no second option. What stands level with what is left out until
  `--drawn`: it follows from the rectangles. The conditions to freeze are as drafted, and the owner
  has seen a plan drawn on a real board. Added on request: scale, the length of a plan, and the
  app's own font.
- 2026-12-25: A table is a step of its own (#327), not a `box` with more keys: a reader that does not
  know tables would draw such a box without its rows, and `must_know.draw` now stops it. Not a step
  a row either: an app with a table shape makes one call, and one without draws the same step as
  rectangles and texts. An end at a row says so in `row` and keeps its place on the whole table.
  `border.solid_to` says what the picture does with a dashed border round a head.
