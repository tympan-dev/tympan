# The figure format, version 1

A figure says what is in a picture and how it is arranged. A [kit](kit.md) says how it looks.
This file is the definition of the figure format;
[`schema/figure-v1.json`](../../schema/figure-v1.json) is the same for tools, and
`tympan schema figure` prints it. The [guide](../guide.md) teaches it by examples.

## The file

TOML 1.1, UTF-8, at most 1 MiB. An unknown table or key is refused (S003), with a near name
where there is one. A figure takes one of these forms:

| A figure of | Top-level tables |
|---|---|
| boxes (with or without charts) | `[figure]`, `[box.<id>]`, `[chart.<id>]`, `[[edge]]`, `edges`, `[zone.<id>]`, `[callout.<id>]`, `[preset.<id>]`, `[shape.<id>]`, `[[key]]` / `[key]`, `[[allow]]`, `[colors]` |
| one standalone chart | `[figure]`, `[chart.<id>]`, `[[allow]]`, `[colors]` |
| one sequence | `[figure]`, `[sequence]`, `[box.<id>]`, `[colors]` |
| one timeline | `[figure]`, `[chart.<id>]` with `kind = "timeline"`, `[[allow]]`, `[colors]` |

It holds at most 4096 boxes, edges, key entries and exceptions together, 16384 cells of `areas`, containers
32 deep, and 4096 waypoints of `via`.

### Keys from other diagram languages

In a figure of boxes, S003 answers these keys with what to write instead. They are not aliases.
Where the change is known, Tympan tries it before offering it as a fix.

| Where | Refused | What to write |
|---|---|---|
| `[figure]` | `direction`, `rankdir`, `layout` | Remove the key. The order in `areas` says the direction. |
| `[[edge]]` | `bidirectional = true`, `both = true`, `dir = "both"` | `from_head = "triangle"` |
| `[[edge]]` | `arrow`, `arrowhead`, `head` | `to_head` with the same head, e.g. `to_head = "none"`. For any other value the message lists the heads. |
| `[[edge]]` | `source`, `target` | `from`, `to`, respectively |
| `[box.<id>]` | `name`, `title` | `label` |
| `[box.<id>]` | `group`, `parent`, `children` | A container is a box with its own `areas`. Tympan does not guess the arrangement. |

## Values

```ebnf
name    = lower, { lower | digit | "_" | "-" } ;
areas   = row, { newline, row } ;           (* blank lines are skipped *)
row     = cell, { space, cell } ;
cell    = name | "." ;                      (* "." is an empty cell *)
port    = side, [ ":", ( share | offset ) ] ;
side    = "n" | "e" | "s" | "w" ;
share   = digits, "/", digits ;             (* 0 <= first <= second, second > 0 *)
offset  = ( "+" | "-" ), decimal ;          (* units from the middle of the side *)
lane    = "above" | "below" | "left" | "right" | "row:", count | "column:", count ;
date    = year | month | day | minute ;
year    = 4 digits ;          month  = year, "-", 2 digits ;
day     = month, "-", 2 digits ;
minute  = day, ( "T" | " " ), 2 digits, ":", 2 digits, [ ":00" ] ;
item    = "figure.title" | "figure.subtitle" | name, [ ".label" | ".note" ]
        | edge, [ ".label" | ".from_label" | ".to_label" | ".mark" ] ;
edge    = name | made ;                     (* the edge's id, or what its ends make *)
made    = end, ">", end, [ "~", digits ] ;  (* ~2 and on: the next with the same ends *)
end     = name, [ ".", row ] ;              (* a box, or a row of its table *)
digit   = "0" ... "9" ;   lower = "a" ... "z" ;   digits = digit, { digit } ;
count   = digits ;                          (* at least 1 *)
```

A **size** is a number of canvas units, a whole number of 1024ths: with decimals, a multiple of
0.125; at most 65536. A colour *name* is a role of the kit (`blue`, `iris`, `jade`, `orange`,
`red`, `green`, `pink`, `cyan`, `slate`) or a name of `[colors]`; a value such as `"#FF6600"`
is never written at a `color` (S005). A label breaks at `\n`; where the kit states `wrap_width` for its text role, a single-line label wider than that wraps into balanced lines unless `wrap = false`.

## `[figure]`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | none | Drawn above the figure |
| `subtitle` | string | none | Quiet subtitle drawn beneath the figure title |
| `alt` | string | the title | What the picture says, for readers who cannot see it |
| `theme` | name | `"light"` | A theme of the kit; `--theme` comes first |
| `kit` | path or `"tympan"` | `"tympan"` | [Which kit draws a figure](kit.md#which-kit-draws-a-figure) |
| `imports` | array of strings or tables | none | Shape and preset packs (e.g. `["editorial"]`); `{ path, sha256 }` pins one. See [Presets, shapes and packs](#presets-shapes-and-packs) |
| `edges` | string | none | Compact multi-line edge block (`from -> to: "label" [attrs]`) |
| `math` | true or false | false | Set what stands between `$` as math; `tympan guide math` |
| `wrap` | true or false | true | Automatically wrap long single-line labels at the kit's `wrap_width` |
| `flow` | `"right"` or `"down"` | `"right"` | Primary reading direction hint for `tympan arrange` |
| `target` | table: `width_mm` with `min_pt`; `width_px`, with `min_px` or without | none | Where the figure is shown, on paper, on a screen or both; G011 if type would be smaller than the figure's own minimum, W014 if smaller on the screen than the kit's; a chart is made to fit by its `size`. On paper and on a screen alike, a line of math counts at the size of its words: scripts are not counted |

Without `width_px` the screen page is 830 pixels wide. For type size a narrower canvas counts at
its own width. All type counts, including titles, container headings and table keys. The kit's
floor is 8 pixels unless it says otherwise. A requested `--width` replaces the default page, not
an explicit type requirement.

`check` also snaps the scene to the pixel grid and checks it again, like `render` for a PNG.
`--width PX` selects that grid; otherwise `check` uses the screen page, rounded to the nearest
whole pixel (ties up, at least one). `--scale N` multiplies that width for the device, not for
the type-size rule. The width is a positive whole number. The scale is at least 1, in quarters
(1, 1.25, 1.5, 2), and defaults to 1; the pixels are width times scale to the nearest whole number. A PNG
without `--width` still uses the canvas width. X001 (size limit) and X002 (snapping finding)
fail either command with exit status 1.

For `check`, PNG, GIF and SVG with `--snap-width`, the page width is a maximum. Limit it to
canvas width (rounded as above) before multiplying by the device scale. `--upscale` permits
enlargement. A 506-unit figure at `--width 830 --scale 2` is 1012 device pixels wide, or 1660
with `--upscale`. In the first case the artifact records `clamped_from: 830`; this is not a
warning. A plain SVG retains its own size.

Markdown PNG markers write the fitted width before scaling on `<img>`. An explicit
`upscale=true` or `upscale=false` on the marker takes precedence over `--upscale` on `md render`
and `md check`. Use the same options on both; the PNG stamp includes the width policy. A marker's
`scale=1,1.5,2`, a list that starts at 1 and rises, writes `name.light.png`, `name@1.5x.light.png`
and `name@2x.light.png` (and dark alike) and names the larger ones in `srcset`. SVG
markers have no width attribute.

`check` and `render` judge the geometry in every kit theme, even when `--theme` names one.
A fault in any theme fails the run. A shared snapping fault is reported once; a fault in
only one theme names it. Once the selected scene passes, each sound placement contributes
its own `contrast` and, for a size-bound run, its own snap. A failed snap still appears.
The selected theme comes first, then the others in the kit's order. Only the requested images
are drawn. An exception for a contrast warning applies in each theme in which it matches.

The report's `judged` lists the grids tried in that order. Each entry gives `width_px` before
scaling, `scale`, `theme` and `ok` for that grid. The list is absent when no grid was tried,
including a plain SVG and an error that prevented snapping. `canvas` and `--geometry` remain in
scene units.

A figure of boxes (including one holding charts in `areas`) has these too. A standalone chart or a sequence takes none of them.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `areas` | areas | required | The grid: each name a box or chart id, one line per row |
| `edge_color` | `"neutral"`, `"target"`, `"source"` | `"neutral"` | Default colour of edges without `color`: kit neutral (`slate`), the target box's colour, or the source box's colour |
| `columns`, `rows` | array, one `"fit"` or size per track | all `"fit"` | Track sizes |
| `gap` | `"fit"` or size | the kit's | Every gap |
| `column_gap`, `row_gap` | `"fit"`, size, or array of one per gap | `gap` | Gaps of one direction |
| `padding` | size, or `[v, h]`, or `[top, right, bottom, left]` | the kit's margin | Room inside the edge |

### `areas`

Every row has the same number of cells (S007). The cells of one name fill one rectangle (S008):
that box or chart spans them. Every name has its `[box.<name>]` or `[chart.<name>]` (S009), and
every box or embedded chart is in exactly one `areas`: the figure's, or a container's that the
figure's leads to (S010, S011). A figure with several `[chart.<id>]` tables requires `areas`
(S004).

## `[box.<id>]`

The id is a name (S005). Without `label`, a box or container shows its id in words: each `_`
and `-` becomes a space and the first letter a capital. `[box.rain_gauge]` alone says “Rain gauge”.
Write `label = ""` for no words. A table keeps its id as written for its default head.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `label` | string | the id in words; with `table`, the id as written | The text of the box |
| `table` | rows, below | none | The box is a table: a head and its rows |
| `slots` | string | none | Unified compartment card rows (`id: "label" [meta = ..., color = ..., surface = ...]`, `---`, `... N more`) with row-level ports |
| `note` | string | none | A quieter line under it |
| `footer` | string | none | Quiet footer band along the bottom of a box or slots card |
| `color` | colour name | none: slate | The box's colour; edges into it take it |
| `symbol` | name of a kit symbol | none | Drawn beside the label: `store`, `queue`, `service`, `document`, `screen` |
| `shape` | `"circle"`, `"cloud"`, `"cylinder"`, `"diamond"`, `"document"`, `"hexagon"`, `"oval"`, `"person"`, `"pill"`, `"queue"`, `"rectangle"`, `"text"`, or a pack shape name | `"rectangle"` | The outline, or `"text"`: only the words; not with `style` or on a container |
| `style` | name of a kit box style | `plain` or `container` | How it is drawn |
| `border` | name of a kit border: `"dashed"`, `"dotted"`, `"thick"`, `"none"` | the style's own | Its border; see below |
| `role` | `"primary"` or `"quiet"` | none | Visual emphasis, valid on any `shape`: `"primary"` steps up to a heavier border and deeper fill; `"quiet"` recedes with a fainter border and muted text |
| `surface` | `"card"`, `"tint"`, `"solid"`, `"wash"`, `"none"` | `"card"` | Orthogonal surface fill treatment |
| `accent` | `"n"`, `"e"`, `"s"`, `"w"` | none | Directional 4-unit accent bar painted inside one side of the box |
| `copies` | integer `2` to `4` | none | Stepped stacked copies drawn behind the primary box |
| `kind` | `"ellipsis"` | none | Special content kind (e.g. an ellipsis separator between repeated stages) |
| `use` | preset name or array of preset names | none | Apply reusable styles from `[preset.*]` or an imported pack |
| `heading` | a side (`"nw"`, `"n"`, `"ne"`, `"sw"`, `"s"`, `"se"`), a mode, or `{ at = side, mode = mode }` | `"nw"` | Where a container's label stands, and how |
| `heading_mode` | `"inset"`, `"banner"`, `"badge"` | `"inset"` | Heading style for containers and slots cards |
| `text` | name of a kit text role | `box` | The type of its label |
| `width`, `height` | size above 0 | fit | A size, which may be too small (G004); see below for diamonds and ovals |
| `min_width`, `min_height` | size | none | At least this; not above `width`, `height` |
| `align` | `"start"`, `"center"`, `"end"`, `"stretch"`, or `[x, y]` of them | centred for leaves; stretched for containers | Where it stands in its cells |
| `align_with` | `{ x = "<id>", y = "<id>" }` (at least one) | none | Symmetric hard centre equality with another box; not with `offset`, nor with `align` on the same axis (S013) |
| `offset` | `[x, y]` | `[0, 0]` | Moves the box, what it holds and the lines that end on it |
| `reveal` | whole number 1 to 64 | 1, or what holds it says | The first [frame](#frames) it is in |
| `wrap` | true or false | `[figure].wrap` | Automatically wrap this box's `label` and `note`; overrides `[figure].wrap` |
| `rank` | `"first"` or `"last"` | none | Optional layer rank hint for `tympan arrange` |
| `holds` | array of box ids | none | Unarranged container membership; replaced with `areas` by `tympan arrange` (refused by `check`/`render` with S035) |

A key that a box would not draw is refused (S003), not passed over:

| A box | Does not take |
|---|---|
| with `areas` | `wrap`: break what a container says with `\n` |
| with `table` | `areas`, `note`, `symbol`, `shape`, `style`, `text`, `slots`, `kind`, `holds`, `wrap`, `accent`, `surface`, `copies` |
| with `slots` | `copies`, `symbol` |
| with `kind = "ellipsis"` | `accent`, `border`, `surface`, `role`, `shape`, `style` |
| with `shape = "text"` | `accent`, `surface`, `role`, `border` |

Nor does a figure that is one chart take `wrap`, unless the chart is a timeline.

Diamonds, and likewise ovals, that stand alone in cells of one column take **one height**, the
lowest of theirs, each growing wider instead; where one would then be more than a quarter wider
than the widest of them was, the height goes up until none is. A stated `height` is kept, and the
others take it if each can hold its words at it within that quarter and no two stated heights
differ; otherwise they go by the rule among themselves. A stated `width` is kept, and the one
height goes up until that box holds its words at it.

A `border` goes on any box: of any `shape`, with a `style`, a container, a `table`. By habit a dashed
box is planned or outside the system, a dotted one a looser grouping, and a thick one the box that
matters. It is inside the box, in the box's line colour; a thick one makes the box larger, so that
the words keep their room. Dashes are fitted: every corner is solid and every straight side begins
and ends with a dash, a whole number of them goes round a curve, and where a line ends the gap is
closed. Round the heading of a table it is solid, and dashed beside and under the rows. A word the
kit lacks is K003.

A box with `shape = "text"` is **only its words**: a footnote, a caption, a remark. Nothing is drawn
round them or under them. It stands in `areas` and is checked as any box is, and lines may end at it. It takes
`label`, `note`, `color`, `text`, `symbol`, `align`, `offset` and the sizes; `border`, `style`, `areas`
(S013) and `table` (S003) are refused beside it, and so is a text without words (S013). It is as large
as its words and does not fill its cell or take its row's height. `align` places it, `"center"`
unless stated, and its lines are flush with that side: `"start"` left, `"end"` right. There the ink is on the edge of
the cell, in line with the boxes above and below, and the padding round the words, 4 units in the
built-in kit, hangs out of the cell; it is checked too, so it needs that room. The label is in
the theme's `ink` and the note in `muted`; `text = "note"` makes the label as small and quiet as a
note, and with a `color` both are in that colour. A participant of a sequence is always a box (S013).

A box with `areas` is a **container**. It takes the grid keys of `[figure]` (`areas`, `columns`,
`rows`, `gap`, `column_gap`, `row_gap`, `padding`) and `heading`: `"nw"`, `"n"`, `"ne"`,
`"sw"`, `"s"`, `"se"`, where its label stands. These keys on another box are S003.

### `table`

One string, one row to a line, best between `'''`:

```toml
[box.loan]
color = "orange"
table = '''
# a comment
id: integer PK
member_id: integer -> member.id
code: text unique
taken: timestamp with time zone
... 3 more columns
'''
```

```ebnf
row  = name, ":", type, [ "PK" ], [ "unique" ], [ "->", box, ".", name ] ;
rest = "...", words ;
```

- The first colon ends the name, which is one word without a dot, quotation mark or space. The
  type is the words after it. Indentation and blank lines mean nothing; a line that starts with
  `#` is a comment.
- `PK` is drawn as PK, `->` as FK and `unique` as UQ, in a column of their own.
- `-> box.row` says which row this one refers to, and draws the line, so no `[[edge]]` does (S011).
  The line has the colour of the box referred to. This end is `cf-many`, or `cf-one` where the
  row is `unique` or its table's only `PK`; the other is `cf-one-required`, or `cf-one` where the
  type ends in `?`. Lines to one row with one head there run as one. For anything else, a label or
  a lane, leave `->` out and write an `[[edge]]`.
- A line that starts with `...` is drawn quietly, as written, and says what is left out. A bare
  `...` is refused.
- The head is the `label`, which is one line, or else the id. `color` and the keys that size and
  place a box mean what they mean on any box. `areas`, `note`, `symbol` and `shape` do not go with
  `table`, nor do `style` and `text`: the look of a table is [`[table]` of the
  kit](kit.md#table) (S003).
- A table is as tall as its rows and takes no height from the boxes beside it. Nothing wraps. At
  most 60 lines, comments not counted (S016).
- A line that cannot be read is S027 with the line to write: SQL's `PRIMARY KEY` and `NOT NULL`,
  Mermaid's `int id PK`, D2's `{constraint: primary_key}`. A row named twice is S011.
- A line at a row ends at the left or the right side of the box, at the middle of the row, and
  never elsewhere: a port or a waypoint that asks for more is refused (S014, S017). Between boxes
  of one column, and within one box, it leaves and enters by the same side.
- A box moves up or down within its cell so that a row stands level with the one it is joined to,
  where no box is in the way; the first line written decides. A box with `align` or `offset`
  stays.
- A row that is not there is S028, with the rows there are.
- The report names the words of a row `loan.due`, `loan.due.type` and `loan.due.keys`. A row
  called `label` or `note`, and a line `...`, stand between quotation marks: `loan."label"`. The
  line that a row states is `loan.member_id.line`.

## `[[edge]]`

An edge without an `id` is named by its ends as written: `desk>shelf`, a loop `press>press`, at
rows `loan.member_id>member.id`. A second and third edge from `desk` to `shelf` are `desk>shelf~2`
and `desk>shelf~3`, in the order written; `shelf>desk` is another. The line a row states is
`loan.member_id.line`. An edge written above renames none, except such a twin. `edge[n]`, its place
from 0, is in a finding's `path` (for a list of ends, `edge[n].to[i]` or `edge[n].from[i]`); in an
`[[allow]]` it is S029, with a fix that writes the id.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `from`, `to` | box id, `box.row`, or array of box ids | required | The ends; equal for a loop. `loan.due` is a row of a [table](#table). Either `from` or `to`, not both, may be a non-empty array of box ids (no rows), which expands to one edge per id in the order written with every other key copied; `id` and `label` are refused (S013; `label` offers the separate `[[edge]]` tables as a tried fix) |
| `id` | name | `from>to` | A name of its own, not a box's (S010) |
| `label` | string | none | Beside the line |
| `from_label`, `to_label` | string | none | Small text next to an end |
| `color` | colour name | `[figure].edge_color` (default neutral `slate`) | The line and its label |
| `style` | name of a kit edge style | `default` | `dashed`, `dotted`, `thick` |
| `text` | name of a kit text role | `edge` | The type of its labels |
| `from_port`, `to_port` | port | chosen | The side, and where on it |
| `to_head` | head | `"triangle"` | What the line ends in |
| `from_head` | head | `"none"` | What it starts with |
| `lane` | lane | none | Which free gap the route takes; a loop takes a side |
| `trunk` | name | none | Edges of one trunk run as one line from the box they share; after they part they are judged like any two |
| `via` | array of `[x, y]` | none | The route's bends; consecutive points differ in one of x and y (S017) |
| `label_at` | whole number from 1 | chosen | The leg of the route that carries the label |
| `label_offset` | `[x, y]` | `[0, 0]` | Moves the label alone |
| `reveal` | whole number 1 to 64 | the later of its ends' | The first [frame](#frames) it is in |
| `wrap` | true or false | `[figure].wrap` | Automatically wrap this edge's `label`, `from_label` and `to_label`; overrides `[figure].wrap` |
| `route` | `"ortho"`, `"curve"`, `"direct"` | `"ortho"` | Routing geometry: orthogonal legs, certified smooth cubic Bézier, or straight angled direct line |
| `join` | `"trunk"`, `"whisker"` | none | Shared fan-in/fan-out join style (`whisker` uses tangential quarter-circle tributary curves) |

`label_at` and `label_offset` need a `label`. A head is `none`, `triangle`, `open`,
`hollow-triangle`, `diamond`, `hollow-diamond`, `circle`, `hollow-circle`, `cross`, `cf-one`,
`cf-many`, `cf-one-required` or `cf-many-required`. The last four are crow's feet: zero or one (a
bar and a ring), zero or many (a foot and a ring), exactly one (two bars), one or many (a foot and
a bar).

## Frames

A figure may be built up in steps ([frames RFC](../rfcs/2026-12-25-frames.md)). `reveal = 2` on a
box or an edge is the first frame the thing is in; it stays from then on. What a container holds
appears no earlier than the container, and an edge no earlier than both its ends, so most things
need to state nothing. A box's words and an edge's labels and heads appear with them; the title is
in every frame.

The figure is laid out once, so nothing moves from one frame to the next, and every frame is
checked. An exception is judged on the whole figure. A `reveal` that says less than what follows,
or numbers that leave a frame with nothing new, are S030; the fix writes the least numbers that
hold. The report gives each frame and what first appears in it under `frames`. `tympan render
--frames` writes each frame to a file of its own, `-o f.png` giving `f.1.png` on, the last the
same as without it.

## `[[key]]`

An ordered array of legend entries on a figure of boxes (`key`, refused beside a standalone
`[chart.*]` or `[sequence]`). Drawn as a quiet horizontal row below the grid, flush left with the
margin, wrapping into rows within the grid's width without widening the canvas. Every entry
requires `label` and at least one of `color`, `style`, `border` or `shape` (S013). `style` draws a
short line sample and does not combine with `border` or `shape`; the others draw a small box
swatch. Every entry is checked against drawn boxes (without `style`) or drawn edges (with
`style`): an entry that matches nothing drawn is refused with A002 (`unused-key`, exit 1),
offering removing the `[[key]]` table as a tried fix.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `label` | string, not empty | required | What this entry explains |
| `color` | colour name | kit neutral | Colour role or `[colors]` name |
| `style` | `"solid"`, `"dashed"`, `"dotted"`, `"thick"`, or a kit edge style | none | Draws a line sample matching edges of this style |
| `border` | name of a kit border (`"dashed"`, `"dotted"`, `"thick"`) | none | Draws a box swatch matching boxes with this border |
| `shape` | any box shape except `"text"` | none | Draws a box swatch matching boxes of this shape |
| `role` | `"primary"` or `"quiet"` | none | Draws a box swatch matching boxes with this role |
| `surface` | `"card"`, `"tint"`, `"solid"`, `"wash"`, `"none"` | none | Draws a box swatch matching boxes with this surface |

A grid-placed legend card may also be written as `[key]` with `title`, `surface`, `columns` (`1` to `4`), and `entries` / `entry` (`[[key.entry]]`).

## `[zone.<id>]` and `[callout.<id>]`

Non-hierarchical z-layer `-1` backdrops (`[zone.<id>]`) wrap named boxes without altering grid ownership. Keys: `over` (required array of box ids), `shape`, `surface`, `color`, `border`, `label`, `note`, `heading`, `heading_mode`, `footer`, `use`. A zone is in every frame: it takes no `reveal`.

Box-anchored exterior captions (`[callout.<id>]`) sit beside a box and are checked by the kernel against detaching or encroaching on foreign boxes. Keys: `to` (required box id), `side` (`"n"`, `"e"`, `"s"`, `"w"`), `label` (required), `note`, `color`, `gap`, `leader` (boolean). A callout takes no `reveal` either.

## Presets, shapes and packs

`[preset.<id>]` names looks that a box or a zone takes with `use`; a key the box writes itself
wins. `[shape.<id>]` is an outline that `shape` may name. Both may also stand in a pack, a TOML
file of `pack = 1`, `imports`, `[preset.*]` and `[shape.*]` named in `[figure].imports`. There are
no components: write the boxes out.

| Table | Keys |
|---|---|
| `[preset.<id>]` | `color`, `surface`, `accent`, `border`, `role`, `shape`; a zone takes `color`, `surface`, `border`, `shape` |
| `[shape.<id>]` | `path` or `contour_1000` (one of them), `detail`, `sizing`, `ports` |
| `sizing` | `kind` (`"nine_slice"` with `insets` and `slant` or `fold`; `"extruded"` with `insets` and `cap`; `"proportional"` with `slot`) |
| `ports` | `n`, `e`, `s`, `w`: `"all"`, `"mid"`, `"slant_e"`, `"slant_w"`, or two ends |

The ports of a shape, and the `slant` or `fold` that places the slanted ones, are checked against
the outline (K012); edges do not attach by them yet.

## `[[allow]]`

A finding that is meant: a geometry error, or a warning ([accepted warnings
RFC](../rfcs/2026-12-25-accepted-warnings.md)). All three keys are required (S015); one that matches
nothing is A001.
A finding that is excused is not dropped: the report lists it under `excused`, with what it would
have said and the exception's place and `reason`, and counts it in `counts.excused`.

| Key | Type | Meaning |
|---|---|---|
| `code` | `"G001"` to `"G009"`; with a chart `"G001"`, `"G002"`, `"G004"`, `"G005"` or `"G013"`; or a `W` code, in a timeline only that | The finding |
| `items` | array of one or two items; for a `W` code, all the subjects of the warning | What it is about |
| `reason` | string, not empty | Why it is right |
| `max` | non-negative number (reading rules `W022`–`W025` only) | The largest measured value accepted; without `max` a reading-rule allow is refused (S015) with the measured value as a tried fix |

In a figure with a chart an item is a label as the report names it (`c.y[2]`,
`c.mark[0].label`), the chart's id, `figure.title`, or a line: `c.series[0]`, `c.line[0]`,
`c.band[0]`, `c.mark[0]` (its point and leader) or `c.y` (the gridlines and axes). G013 names a
label and a line. It excuses lines only: a label on the fill of a bar is not excused.

In a figure with a timeline a warning is excused and an error is not: another code is S015.

### Accepted warnings

An exception for a warning excuses every warning of its code about exactly its items. They are
the `id` of each subject the report gives the warning, or the `path` of a subject without one, in
any order; another number of them is S015.

| Code | Items | For example |
|---|---|---|
| W001 | the two lines that cross | `"flour>mixer", "water>oven"`; in a timeline `"c.licence>c.pave", "c.recipes>c.opening"` |
| W002 | the faint text | `"a.label"` |
| W003 | the three boxes of the two spaces | `"a", "b", "c"` |
| W004 | the line that goes the long way | `"desk>shelf"` |
| W006 | the line that bends | `"rain>water"` |
| W007 | the `y` keys of the two levels; in a timeline the `x` keys | `"chart.c.lines[0].y", "chart.c.lines[1].y"`; `"chart.c.lines[0].x", "chart.c.bands[0].x[1]"` |
| W008 | the two `color` keys | `"chart.c.series[0].color", "chart.c.series[1].color"` |
| W009 | the chart; a scatter chart only | `"chart.c"` |
| W010 | the column of the hidden series | `"chart.c.series[0].column"` |
| W011 | the colour: its key in `[colors]` | `"colors.brand"` |
| W012 | the label | `"a.label"` |
| W013 | the label | `"a.label"` |
| W014 | the figure's page, without `min_px` | `"figure.target.width_px"` if stated, `"figure"` for the default |
| W015 | the chart | `"chart.c"` |
| W016 | the x column | `"chart.c.x"` |
| W017 | the line off the middle | `"camera>frames"` |
| W018 | the crowded words and the line | `"a>b~2.label", "a>b"` |
| W019 | the column of the total | `"chart.c.series[2].column"` |
| W020 | the low column of the range without a name | `"chart.c.bands[0].y[0]"` |
| W021 | the arrow of many corners | `"c.licence>c.pave"` |
| W022 | the duplicate edge (promoted; requires `max`) | `"till>safe~2"` |
| W023 | the box with repeated words (requires `max`) | `"desk_b"` |
| W024 | the isolated leaf box (requires `max`) | `"stray"` |
| W025 | the crowded box side (requires `max`) | `"hub.s"` |
| W026 | the box, edge or chart line that is faint | `"a"`, `"a>b"` |
| W027 | the box with a redundant or replaceable `offset` | `"spinner"` |

Whether such an exception is used is judged by what the figure says by itself: the sizes given
on a command line do not enter it, and a warning of colour (W002, W008, W011, W026) that arises in any
theme of the kit uses it. So a warning that depends on a width given on the command line cannot
be accepted: the W009 of points that share a column of pixels, and the W014 of `--width`, which is
given and counted as always. Warnings are given only for a figure with no error, and only there
is such an exception judged. A fix that would leave an exception unused is not offered.

W005 is retired. An old exception for it gets A001 with a tried edit: change the code to W014
if the default page still gives that warning, otherwise remove the exception.

## `[colors]`

Names of the figure's own, each one colour as a string: [the kit format,
"`[colors]`"](kit.md#colors). At most 64.

## `[chart.<id>]`

A single `[chart.<id>]` without `areas` is a standalone chart. Naming one or more `[chart.<id>]`
ids in `[figure].areas` (or a container's `areas`) embeds them as chart boxes alongside `[box.*]`
and `[[edge]]`, or arranges several charts side by side; edges attach cleanly to a chart box's
border, all chart strokes and labels are checked together with the diagram, and `check --plan`
emits a `"chart"` picture step for each embedded chart. Multiple `[chart.<id>]` tables without
`areas` are refused (S004), and a timeline (`kind = "timeline"`) cannot be placed inside a
diagram or beside other charts (S003). Every column a chart names is in the data (S022).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `kind` | `"line"`, `"bar"`, `"area"`, `"scatter"`, `"heatmap"` or `"waffle"` | `"line"` | What is drawn (see below for heat maps, waffle charts and timelines) |
| `data` | table of columns, or a `.csv` or `.json` file name | required | [Data](#data) |
| `x` | column name, or `{ column, title, unit, time, scale }` | required | Along the x axis; `title` is set under it, `unit` follows a number in a label and on the last x label, and is S013 on dates and names; `time` is `"unix"` or `"unix-ms"`; `scale`, for the numbers of a scatter chart, is `"linear"` or `"log"` |
| `separator` | `","`, `";"` or `"\t"` | `","` | What separates the fields of a `.csv` file; never guessed |
| `decimal` | `"."` or `","` | `"."` | The decimal mark of a `.csv` file's numbers |
| `series` | 1 to 8 of `{ column, label, color, end_label }` | required | What is drawn; `column` is required, `label` names it, `end_label` (true) writes the name at the line's end. With `by`, entries `{ value, label, color, end_label }` follow the one that names the column |
| `subtitle` | string | none | Under the title |
| `y` | `{ title, unit, from, to, scale }` | from the data | The value axis; `from` below `to`; `scale` is `"linear"` or `"log"` |
| `by` | a column | none | Line charts: the column that names each row's series, one value a row; `series` then names the column of values, and the rows may come in any order. Series stand in the order their names first appear; an entry of `series` with a `value` in place of `column` says how that one is labelled or coloured, over what the column's entry says for all, and a value the data does not hold is refused. A name with a space before or after it is refused; an empty value is a gap |
| `panels` | true or false | false | Line charts: each series in its own plot on shared scales, up to 16 |
| `columns` | 1 to 16 | chosen | The columns of panels |
| `size` | `[width, height]` | `[774, 360]`, taller for three rows of panels or more | The chart's size |
| `lines` | up to 16 of `{ y, label, color, label_offset }` | none | Reference levels |
| `bands` | up to 16 of `{ y = [low, high] }`, `{ y = ["column", "column"] }` or `{ x = [from, to] }`, with `label`, `color`, and on a `y` of numbers `label_offset` | none | A range of values, a range between two columns, or a span of x |
| `marks` | up to 16 of `{ x, series, label, note, label_offset }` | none | A point called out: `x` is a value of the x column, `"max"` or `"min"`; `series` is needed with several |
| `names` | a column | none | Scatter charts: what each row is called. A mark may then give `name` in place of `x` |

`label_offset = [dx, dy]` moves a name (and a mark's note) from where it was placed, in canvas
units; it is checked where it lands, and a mark moved far from its point gets a leader.

In a label `{y}` is replaced by the value (of a level, range or mark), and in a mark's label or
note `{x}` by its place on the x axis. `{x}` on a line or a band is refused.

A bar chart takes three more: `stack`, `horizontal` and `values`, each true or false. An area
chart takes `stack`.

A range between two columns is drawn in a line chart without `panels` or `by`, and its columns
are part of what the y axis holds. A row without both ends is a gap, a low end above its high one
is S021. Ranges may lie over one another only where one holds the other at every row; both then
have one `color`, and up to three inside one another (S016) are drawn widest first, each a step
deeper. Ranges that cross are S013, which names the row. One of several inside one another without
a `label` is W020. Two numbers in quotes are numbers.

An area chart draws one series, filled to zero, or with `stack = true` several, each on the sum of
those before it. A stack has no `marks` (S013), and a value that is missing or below zero is S021:
an empty cell may mean zero, and only the author knows. An area takes no `bands` (S013), which the fill would
hide, and its axis holds zero: a `from` above it, a `to` below it and a log scale are G015.

A scatter chart draws a point for each value and joins none. Its x is in any order and may repeat,
its y need not hold zero, and a missing value is no point. A mark finds its point by `x`, or by
`name` in the column that `names` says, and `{name}` in its label or note writes that name; a name
or an x that several rows have, or none, is S021. A log scale takes no value at or below zero
(G014). Several series are named in a line of keys. Up to 20,000 points are drawn (S016). A point
of which less than a quarter shows from under the others is counted in W009. No label lies on a
point (G013); the leader of a mark may cross points no mark names, and the fewer the better.

The x of a line or an area chart is numbers or dates of one form, rising. The forms are `2026`, `2026-03`,
`2026-03-01` and a time, `2026-03-01T14:00`, with a space allowed for the `T`, seconds, and a
fraction of them down to a microsecond (finer is S021, never rounded). A time may carry an
offset from UTC, `Z`, `+02`, `+0200` or `+02:00`, after a space or not, or ` UTC` or ` GMT`: every
row then has the same one (S021), and the chart shows the clock time as written, converting
nothing. No other zone name is read, and no date written with slashes. Unix time is read only
where `x` says `time = "unix"` (seconds) or `"unix-ms"`, and is drawn as UTC; numbers that look
like it are drawn as numbers, with W016. A bar chart's x is any text, each
once, in the order written. Values are numbers of at most 15 significant digits, between 10^-12
and 10^13 either way, or empty or `nan` for a gap; no thousands separators.

### Data

In the figure, one array per column, all of one length:

```toml
[chart.visits.data]
month = ["2026-01", "2026-02"]
visitors = [120, 135]
```

Or a file beside the figure, named by a relative path without `..` (S020), at most 8 MiB and
65536 values drawn: CSV with a header row (`separator`, `decimal`), or JSON as an object of arrays or an array of objects.
Inline data may also be written as an array of row tables (`data = [{ x = "...", y = "...", v = 1 }]`).

## Heat maps and calendars: `[chart.<id>]` with `kind = "heatmap"`

A 2D grid of coloured cells with a verified perceptual colour ramp and a stepped horizontal key
below the grid ([cells-in-a-grid RFC](../rfcs/2026-12-27-cells-in-a-grid.md)).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `kind` | `"heatmap"` | required | Heat map or ISO-week calendar |
| `data` | array of row tables, table of columns, or `.csv`/`.json` file | required | The cell values (`separator` and `decimal` apply to `.csv`) |
| `x` | column name | required | X category column, or daily dates `YYYY-MM-DD` when `y` is omitted |
| `y` | column name | none | Y category column; omit for an ISO-week calendar (7 weekday rows `Mon`..`Sun`, up to 53 weeks) |
| `value` | column name | required | Numeric cell value column |
| `x_order`, `y_order` | array of distinct strings | first-seen order | Explicit category order on a matrix heat map |
| `color` | colour name | `"blue"` | Sequential ramp colour role |
| `steps` | whole number `2` to `6` | `5` | Number of discrete ramp buckets; neighbouring steps must clear `OKLab` distance 8.0 (S012 otherwise, naming the maximum) |
| `range` | `[min, max]` | from data | Pinned scale domain; any value outside it is S012 |
| `mid` | number | none | Midpoint for a symmetric diverging scale through neutral |
| `low_color`, `high_color` | colour name | `"blue"`, `"orange"` | Low and high colour roles for a diverging scale (require `mid`) |
| `values` | true or false | false | Write each cell's formatted value centred inside its cell, picking `ink` or `paper` by contrast; cells too small omit text with W015 |
| `unit` | string | none | Unit written on the stepped key |
| `subtitle`, `size` | | | As in any chart |

Duplicate `(x, y)` pairs or duplicate calendar dates are S012 naming both rows. Missing pairs
render as empty outline-only cells on `paper`. Grids above 400 cells (or 53 calendar weeks) are
S016.

## Waffle charts: `[chart.<id>]` with `kind = "waffle"`

A grid of equal unit squares filled deterministically column-major, bottom-to-top, left-to-right,
with a checked swatch legend below the grid ([cells-in-a-grid RFC](../rfcs/2026-12-27-cells-in-a-grid.md)).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `kind` | `"waffle"` | required | Waffle chart |
| `rows`, `columns` | positive whole numbers | `10`, `10` | Grid size; `rows * columns` at most 400 (S016) |
| `parts` | 1 to 16 of `{ label, count, color }` | required | Named shares; `sum(count) > rows * columns` is S012, remaining cells render as empty neutral cells |
| `subtitle`, `size` | | | As in any chart |

## A timeline: `[chart.<id>]` with `kind = "timeline"`

Lanes down the left, time along the bottom, a span for each stretch of work and a point for each
milestone ([the timelines RFC](../rfcs/2026-12-25-timelines.md)).

| Key | Type | Meaning |
|---|---|---|
| `lanes` | array of names, or of `{ name, color }` | The lanes, top to bottom, each name once; 1 to 24 (S016) |
| `spans` | array of `{ lane, label, from, to, id, color, after }` | A stretch from `from` to `to`; the first four are required |
| `points` | array of `{ lane, label, at, id, color, after }` | A milestone at `at`; the first three are required |
| `x` | `{ from, to, title }` | The axis. An item, line or band it does not hold is S013: nothing is cut off |
| `lines` | array of `{ x, label, color, label_offset }` | A day that matters: a dashed line down all lanes; at most 16 |
| `bands` | array of `{ x = [from, to], label, color }` | A stretch of time behind all lanes; at most 16 |
| `subtitle`, `size` | | As in any chart |

Any other key of a chart is S003. At most 400 spans and points together, and 400 arrows (S016).

**Dates** are `2027`, `2027-03`, `2027-03-01` or `2027-03-01T14:00`, and one timeline may mix
them. A date names a stretch of time and a span holds all of it: `from = "2027-03", to =
"2027-03"` is the whole of March. A point's `at` and a line's `x` stand at the beginning of what
they name. A time of day names an instant, and so does a number: numbers may stand in place of
dates, all or none. Times have one UTC offset or none, as a chart's. A span that holds no time
is S013.

**`after`** is an id or an array of ids: the item comes after those. It is S031 when the dates
as written deny that: all that the later item's `from` or `at` names is over before the earlier
item ends. After a span to `2027-03-12`, the twelfth is allowed and the eleventh is not; after
one to `2027-03`, `2027-03` is allowed and `2027-03-12` is not. A time of day and a number are
instants, and one before the earlier item ends is S031. After a milestone, its own day is
allowed. An id of no item is S012; an item after itself, or a ring of items, is S013.

An item's `id` is as a box's, each once. A report names an item with none by its lane and its
words, as `<chart>.shop.sell-off-the-old-stock`.

**What is drawn.** A span is a bar and a point a diamond, in the colour of its lane, or its own.
Lanes that state no colour take blue, orange, jade, iris, cyan, pink, green and red in order, as
far as the kit has them. Each item, in the order written, takes the first row of its lane where
it and its words are clear of what is there. A bar stops half the gap short of each of its dates
and is at least 8 units wide; its words stand inside it when they fit with the kit's padding, else
right of it, else left of it, and words that find no place are G004. `size` gives the width of the
lanes' names and the plot, and a height that must hold the lanes. The sizes are the kit's
[`[timeline]`](kit.md#timeline).

**Lines and bands** take `slate` unless they state a colour, and lie behind the bars: the bands
first, then the gridlines, then the lines, which break where words stand. An axis that is not
stated holds them as it holds the items. Their names stand above the lanes, level with each other,
each centred over its day or stretch. Where two would meet, or a line would run through the name
of another on its way up, a name moves to a side of its line or to a row further up: the fewest
rows first, then the most names centred. A name with no place is G004. `label_offset` moves the
name of a line from there, and it is judged where it lands. Two lines, or a line and an end of a
band at another date, too close to tell apart are W007.

**Arrows.** Each id in `after` draws one arrow to this item: straight along a row; else down or up
out of the earlier item and level into the later one, leaving near its end, its middle or its
beginning; else straight down or up into the later item; else level out and then into its top or
bottom; else just off the earlier item's row, along, and into the later one from above or below.
The first of these that passes no bar, no words and no other arrow and runs along no lane rule or
axis is taken; where none does, a way round is searched for, and the words and lanes give it room.
Arrows out of one place or into one place run as one line there. An arrow that finds no way is
G018; one that turns more than four corners is drawn and warned of (W021). A plan of at most 60
items with either is tried wider and with neighbouring lanes swapped, and what clears it is
offered. Arrows are placed in the order the items and their `after` are written.

## `[sequence]`

One sequence is the whole figure. The format of a line, and how activation bars follow from
calls and replies, is in [the sequence RFC](../rfcs/2026-12-23-sequence.md). What is drawn:

- A message ends on its receiver's lifeline, or on the side of a bar there. It is broken where it
  passes a bar it does not end at.
- The latest call is the bar on top. One that outlasts the bar under it stands where it was.
  Where each branch of an `alt` answers one call, its bar ends at each reply and starts again at
  the top of the next branch.
- A bar is closed only where it begins and ends. It runs on behind a note, and stops short of the
  words at the top of a frame.
- A group is a frame with its kind and words at the top, clear of a lifeline where there is room
  for them; the branches of an `alt` are parted by a dashed line. A frame's sides, and a note's,
  stand the kit's margin clear of every lifeline and bar outside them; the lifelines are set
  further apart where needed.
- A `gap` is a row where the lifelines are dotted.

`--before` compares two versions step by step, and a GIF draws one message at a time.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `lifelines` | array of names | required | The participants, left to right, at most 32 |
| `steps` | string | required | One step to a line, at most 400 |

A participant needs no table. `[box.<id>]` of a participant takes `label`, `note`, `color`,
`shape`, `symbol` and `wrap`. Without `label`, a lifeline shows its id as written, even with a table:
`rain_gauge` stays “rain_gauge”.

## Compatibility

A later Tympan may add an optional key, table or value whose absence means what it meant before;
an older one refuses it by name. A key that is removed, renamed or given another meaning or
default makes a new version of the format.

Until 1.0 the format is not frozen, but it does not break in silence: a figure that is `ok` in one
release is read in the next with the same meaning, or gets a named diagnostic that gives the
rewrite as a tried fix, and the release notes list it. Drawings may improve between releases. At
1.0 the syntax freezes (decision P18 in the [decision log](decisions.md)).
