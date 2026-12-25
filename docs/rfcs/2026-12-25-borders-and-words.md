---
rfc: "2026-12-25-borders-and-words"
title: "Box borders, and words without a box"
status: accepted
implementation: complete
authors:
  - claude
created: 2026-12-25
updated: 2026-12-25
issue: https://github.com/tympan-dev/tympan/issues/321
milestone: "0.3.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Box borders, and words without a box

## Summary and motivation

Two additions to the vocabulary, both paint inside rectangles the checker already judges:

1. `border = "dashed"`, `"dotted"` or `"thick"` on a box: the three words an edge's `style`
   already has, for the outline of a box of any shape.
2. `shape = "text"`: a box that is only its words, with no outline and no fill, for a footnote,
   a caption, a source line or a remark beside a part of the figure.

The first report of real use of 0.2.0 asked for each:

- A figure marks parts that are planned but not built with a dashed outline. A box style has
  radius, stroke, padding and colour, and no dash, so the author wrote "(proposed)" into the
  label. The vocabulary RFC named dashed box borders as "worth having as a box style; not needed
  by this issue".
- A figure makes one box stand out. The report took Tympan to have colour only. A kit can
  already give a box style a heavier `stroke`, which a box takes with `style`; but `style` and
  `shape` exclude each other (S013), so a cylinder cannot stand out that way, and a figure with
  the built-in kit has no such style to name.
- Footnotes, captions and remarks had no home: every text belongs to the title, a box, an edge
  or a chart.

Outside this decision: a key that explains colours and line styles (its own issue), wrapping
(#45), emphasis inside a label (#87), and a glow, which is declined below.

An issue alone is not enough because both add to the source format and the kit format.

## Observable behaviour

```toml
[figure]
title = "Bread, today and next year"
alt = "Dough is shaped and baked in the stone oven. A second oven is planned. Loaves go to the shop."
areas = """
dough  oven    shop
.      second  .
note   note    note
"""

[box.dough]
label = "Dough"

[box.oven]
label = "Stone oven"
color = "orange"
border = "thick"

[box.second]
label = "Second oven"
shape = "cylinder"
color = "orange"
border = "dashed"

[box.shop]
label = "Shop"
color = "blue"

[box.note]
shape = "text"
label = "The second oven is planned for next spring.\nFigures are for one week in March."
text = "note"
align = "start"

[[edge]]
from = "dough"
to = "oven"
[[edge]]
from = "oven"
to = "shop"
[[edge]]
from = "second"
to = "shop"
style = "dashed"
```

### `border`

| `border` | Drawn | Means by habit |
|---|---|---|
| (absent) | The box style's own border | |
| `dashed` | Dashes of 6 with gaps of 4 | planned, optional, outside the system |
| `dotted` | Dashes of 2 with gaps of 3 | a looser grouping |
| `thick` | A border of 2.5 where the plain one is 1 | the one box that matters |

- **On any box**: plain, of any `shape`, with a `style` of the kit, a container, a box with a
  `table`. Not on `shape = "text"`, which has no border (S013).
- **One word**, as an edge's `style` is one word. Another word is a border of the kit (below);
  one the kit lacks is K003 with the nearest name.
- **The border stays inside the box**, as every border does. A thick border is wider inwards and
  the box grows by the difference, so the words keep their room. Boxes in one row are equally
  tall as before.
- **Dashes are fitted.** Each straight side begins and ends with a dash, and a round corner is
  solid, so a corner is never a hole; the gaps of a side are stretched or shrunk to fit, and a
  side too short for dash, gap, dash is solid. These are the rules of a dashed edge. On a curved
  outline (an oval, the ends of a pill, a cylinder's rims) a whole number of dashes goes round.
- **A line meets ink.** Where an edge ends on a dashed border, the gap it would end in is closed:
  the dashes on either side of it are joined. A line never points into a hole.
- **Round the heading of a table** a dashed border is solid, down to the foot of the heading: gaps
  on its solid fill look like damage. Beside and under the rows it is dashed.
- **Colour** is the box's `line`, as now.
- **A report** gives the border of a box that names one in `--geometry` (`"border": { "stroke":
  2.5, "dash": null }`). The plan's step for a box has a `border` already, with colour and width; a
  dashed one adds `dash`. So a figure drawn again elsewhere keeps it, and no other report or plan
  changes.

**In a kit**, `[border.<name>]` is a new optional table. Both keys are optional.

| Key | Type | Meaning |
|---|---|---|
| `stroke` | length, above 0 | The border's width; absent, the box style's `stroke` |
| `dash` | two lengths above 0 | Dash and gap; absent, solid |

The built-in kit has `dashed`, `dotted` and `thick` with the values above. A kit that extends it
has them too and may restate them or add its own (`[border.double]` is not offered: there is no
key for it). K009, the round corner that reaches into the padding, is judged with the border's
stroke.

### `shape = "text"`

A box of words alone. It stands in `areas` like any box, so the author says where it goes, and it
is measured and checked like any box.

- **Keys**: `label`, `note`, `color`, `text`, `symbol`, `align`, `offset`, `width`, `height`,
  `min_width`, `min_height`. Not `border`, `style`, `table` or `areas`.
- **Words**: the label in the theme's `ink` and the note in `muted`; with a `color`, both in that
  role's `text`. `text = "note"` sets the label in the quieter role, which suits a footnote.
- **Size and place**: it is as large as its words and a small padding, and does not fill its
  cell. `align` places it as it places any box that keeps its own size, `center` unless stated.
  Its lines are flush with the side it is aligned to: `start` left, `end` right, `center`
  centred. So a footnote of three lines with `align = "start"` stands at the left of its cell
  with its lines flush left.
- **Flush words line up with the boxes of their column.** The ink of a `start` text begins on the
  left edge of its cell and that of an `end` text ends on the right edge, as the title's ink begins
  on the margin. The padding is air for a line that ends there and is kept, so on that side the
  text box hangs out of its cell by its side padding. What hangs out is part of its rectangle: the
  checker judges it against neighbours, containers and the canvas, and the plan and lines use the
  same rectangle. With no room for it, as in a container with
  `padding = 0`, the figure is refused.
- **Lines** may end at it, on the sides of its rectangle, as at any box: a remark with a line to
  what it is about.
- **In a kit** it is the box style `[box.text]`, with `shape = "text"`, `stroke = 0`, `radius =
  0` and a padding of `[2, 4]` in the built-in kit, as every shape is the style of its name. A
  kit that does not extend the built-in one and has no such style refuses the shape with K003,
  as for any shape it lacks.
- **A kit that already has a `[box.text]`.** Tables merge key by key, so a kit that extends the
  built-in one and has a style of that name would take the new `shape` into it and draw its
  boxes without a border. Such a style that states no `shape` is refused with a new K code whose
  fix, tried, writes `shape = "rectangle"` into it, which keeps what it drew (P18); the release
  notes list it. Under that kit a figure's `shape = "text"` is K003, since the kit's `text` is
  no text shape.
- **The plan** gives it as a `text` step, which the format already has.

### What is declined: a glow

A soft halo round a box is not built. A blur has no edge to check, to snap to pixels or to draw
alike in every viewer, and the paper round a box is where lines and labels go, so a glow would
lie under them. `border = "thick"` in the box's own hue is the emphasis, and it is inside what is
checked. What would reopen it: a figure in which a thick border fails to mark the one box, shown
with its render.

## Proof obligations

**No kernel change and no new theorem.**

- A border is paint inside the box's `rect`, within the border the layout already reserves. The
  box's `slot`, the inside of its border, is computed from the border's stroke, so G002 and G004
  judge the words against the room that is really left. A dash removes ink and adds none.
- `shape = "text"` is a `Box` item with its `Label`s, like every shape: "ten box shapes judged by
  their bounding rectangle" (P17) becomes eleven. Clearance, parents and lines that end at it are
  judged by the proved rules G001 to G009.

Tested, not proved: that the exporters paint the border inside the rectangle (the pixel audit,
which learns a box's dashes as it learnt an edge's); that a line's end on a dashed border meets
ink; that the lines of a text box are flush with the stated side.

Mutants, each to be killed by a fixture or a property test: a thick border drawn outwards; the
slot computed from the plain stroke under a thick border; a dash phase that leaves a corner open;
a gap left under a line's end; a text box that fills its cell; flush words that stand their padding
inside the edge of their column.

## Design and boundaries

- `tympan-model`: a box carries its border (stroke and dash) and the text shape; the drawn form
  of a dashed outline is shared by export, snapping and the audit, where an edge's dashes are.
- `tympan-source`: `border`, `shape = "text"` and their refusals. `schema/figure-v1.json`,
  `docs/spec/figure.md`.
- `tympan-kit`: `[border.<name>]`, the three borders and `[box.text]` in the built-in kit,
  `schema/kit-v1.json`, `docs/spec/kit.md`, the specimen of `tympan kit check`.
- `tympan-layout`: the box's size and slot from its border's stroke; a text box's size and the
  alignment of its lines; ports on a dashed border.
- `tympan-export`: dashes along an outline in SVG and PNG, snapped along the side with each dash
  and gap at least one pixel, as for edges.
- `tympan-engine`: `--geometry`, the plan's `border`, K009 with the border's stroke.

The kit format stays `kit = 1`: an optional table and an optional style whose absence means what
it meant before (the kit format, "Compatibility").

## Compatibility and reversibility

A figure or kit without the new keys reads, checks and draws as before, byte for byte. An older
`tympan` refuses the new keys by name. The built-in kit gains a box style, `text`, and three
borders; a kit that extends it and already has a `[box.text]` is told so by name, with the
rewrite (above).

The names (`border`, its three words, `shape = "text"`) are what is costly to undo once figures
use them. They are the words edges and D2 already use.

## Alternatives

- **`style = "dashed"` on a box**, as on an edge. A box's `style` is a kit style that carries
  padding and radius and excludes `shape`, so a dashed cylinder could not be said. Widening
  `style` to combine with `shape` would change what an existing key means.
- **`emphasis = true`**, with the kit deciding how. One more word for what `thick` says on an
  edge already, and nothing else to build on.
- **A caption key on `[figure]`** for the footnote. It serves one place, under the figure. A box
  of words serves that place and every other, and the author states where it goes, which is the
  principle.
- **A borderless style in the author's own kit** works today for a block of words, but it needs
  a kit, it still has a fill, and its lines are centred.
- **Leave it.** "(proposed)" in a label, and footnotes kept outside the picture.

## Evidence and rollout

Two pull requests, each gated on its own, the first before the second since both change the kit
and the exporters:

1. `border`: the kit table, the three borders, layout, export, the plan, fixtures in both
   themes for a plain box, a container, a cylinder, a diamond and a table, with lines ending on
   dashed sides; renders at 1x and 2x.
2. `shape = "text"`: the kit style, layout, fixtures for a footnote under a figure, a remark
   with a line, and each refused key; renders at 1x and 2x.

Each adds its line to the guide within its limit, its showcase figure, and the row of
`docs/spec/coverage.md`.

## Unresolved questions

None. The widths and dashes above are where to start; the pull requests show renders, and a kit's
look may change between releases.

## Decision log

- 2026-12-25: Drafted from the first report of real use of 0.2.0, and accepted under the owner's
  delegation the same day. Decided at acceptance: a key of its own, `border`, with the words an
  edge's `style` has; `thick` is the emphasis and a glow is declined; `shape = "text"` and not a
  caption key; a text box's lines follow its `align`; a line's end closes the gap it meets.
- 2026-12-25: `border` built (#321). The plan keeps its names for a border, `color` and `width`, and
  adds `dash` to a dashed one; `--geometry` gives a border only for a box that names one. So the
  reports and plans of other figures stay as they were.
- 2026-12-25: `shape = "text"` built (#322); the new code is K010. Settled while building: a label
  with `text = "note"` is in `muted` as a note is; a text box neither takes the height of its row
  nor gives it one; a text without a word is S013; a sequence's participant is always a box (S013);
  a kit's `plain`, and its styles named after another shape, cannot be a text. In a plan its
  `text` step holds the label and the note.
- 2026-12-25: Flush words hang out of their cell by the side padding, on the review of #356. Standing
  inside it, a footnote began 4 units right of the boxes above it, which could be seen.
