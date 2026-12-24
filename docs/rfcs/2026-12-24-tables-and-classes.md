---
rfc: "2026-12-24-tables-and-classes"
title: "Tables and classes: rows in a box, and lines that end at a row"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-24
updated: 2026-12-24
issue: https://github.com/tympan-dev/tympan/issues/88
milestone: "0.3.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Tables and classes: rows in a box, and lines that end at a row

## Summary and motivation

A box may hold rows: a table's columns, or a class's fields and methods. An edge may end at a
row. An entity-relation figure and a class figure are then ordinary grid figures: the author
places the boxes in `areas`, Tympan measures the columns, routes the lines and checks the
result.

With sequence diagrams this is the last large thing D2 has that Tympan lacks (#88). D2's table
routing is good and clean, so that is the bar. Rows are not a new stage: a table is a box, and
routing, lanes, labels, heads, themes and the kernel are those of every figure.

Out of scope: indexes and constraints beyond the three key words below, generics and
stereotypes in classes, a row that is itself a box, ends on the top or bottom of a row, and
sorting or reordering rows. So is **a reference of several columns (a composite key) as one
line**: it is two rows, each with its own `->`, and two lines. `unique` is likewise said of one
row, not of several together.

## Observable behaviour

### Tables

```toml
[figure]
title = "A tool library"
alt = "Members take tools on loan from branches, and tools carry tags."
areas = """
loan      member  branch
.         tool    branch
tool_tag  tag     .
"""

[box.loan]
color = "orange"
table = '''
id: integer PK
member_id: integer -> member.id
tool_id: integer -> tool.id
taken: date
due: date
'''

[box.member]
color = "iris"
table = '''
id: integer PK
name: text
joined: date
branch_id: integer -> branch.id
'''
```

`table` is one string, one row to a line, written between `'''` as `steps` of a sequence is.
Indentation and blank lines mean nothing; a line starting `#` is a comment.

```text
name: type [PK] [unique] [-> box.row]
```

- **The first colon ends the name.** The name is one word. The type is the words up to the first
  key word or arrow, so `timestamp with time zone` is a type.
- A box with rows needs no `label`: it is headed by its id. `color`, `label` and the box keys
  that size and place a box mean what they mean. `note`, `symbol`, `shape` and `areas` are
  refused beside `table`. (`rows` stays what it is: the row sizes of a container.)
- **`-> box.row` draws the line.** It is the only place the reference is written, so the `FK`
  mark and the line cannot disagree.
- **The key column says what the row states:** `PK`, `FK` (the row has `->`) and `UQ` (it is
  `unique`), in that order where a row has several. Nothing that is read goes undrawn.
- **The crow's feet follow from the row.** At the referring end, zero or many (`cf-many`);
  zero or one (`cf-one`) where the row is `unique` or is its table's only `PK`. A row that is one of
  several `PK` rows is many, as are both rows of a composite reference. At the referred end,
  exactly one (`cf-one-required`); zero or one (`cf-one`) where the type ends in `?`, as in
  `integer?`.
- The line has the colour of the box referred to.

A line may also be written as an edge, with an end that names a row:

```toml
[[edge]]
from = "loan.due"
to = "calendar.day"
label = "on"
style = "dashed"
```

Every edge key applies. **An edge from a row that has `->` is refused**: to set `from_port`,
`color`, `lane` or a label on a reference, the author takes the `->` off the row and writes the
edge. A dot cannot clash with an id, which is `[a-z][a-z0-9_-]*`.

### Classes

```toml
[box.device]
label = "Device"
color = "blue"
fields = '''
# serial: text
# running: bool
'''
methods = '''
+ start()
+ stop()
'''

[[edge]]
from = "pump"
to = "device"
to_head = "hollow-triangle"

[[edge]]
from = "greenhouse"
to = "bed"
from_head = "diamond"
to_head = "none"
to_label = "1..*"
```

A member is `[+|-|#] name[(arguments)][: type]`. The mark is drawn as written (`-` as a minus
sign). Fields stand above a rule, methods below it; either string may be left out. A class is
headed by its `label`, or its id. `table` with `fields` or `methods` is refused.

**`fields` and `methods` have no comments.** In `table` a line starting `#` is a comment; here
`#` is the mark of a protected member. A comment written here is refused (S027) with that
explanation where it does not read as a member. One of a single word does read as one, and is
drawn, where its author will see it.

Inheritance and
composition need no new key: the heads exist.

### Lines at a row

- A row's port is on the **left or the right** side of its box, at the middle of the row. No
  line enters a row from above or below.
- **The other box is above or below, in another column:** the line leaves the side that faces
  it and turns up or down in the gap between the columns.
- **Both ends are in one column of the grid:** both ends take the same side and the line goes
  round as a C. It takes the side towards the figure's margin where the column is the first or
  last, else the gap with fewer lines, and the right on a tie. Several nest, the shortest
  inside. This is the least handsome case (pictured in the pull request); two tables that refer
  to each other read better side by side, and the guide says so.
- **A row that refers to a row of its own table** is the same C, with both ends in one box.
- A line may still end at a whole box (`to = "member"`), with today's ports.

### Rows stand level

A line between two rows runs straight where the boxes allow it, as a line between two boxes
does today: **a box moves up or down so that its row stands level with the row it is joined
to**, within its cell, and only where it costs no crossing and no bend. The height a line meets
a box at is then its row's middle and not the box's.

Two things differ from a plain box:

- **A table keeps its own height.** Boxes of one row of a grid are otherwise equally tall; a
  table neither takes nor gives that height, as a container does not.
- **A grid row holding two tables joined row to row is made tall enough for both to stand with
  those rows level.** Two tables of one height joined at their first and second rows would else
  have a step of 26 units in a line that should be straight. Where two lines between the same
  boxes ask for different heights, the first in order is levelled.

An author who wants it otherwise states `align` or `offset` on the box, as today: such a box
does not move and makes no row taller.

### Lines that arrive at one row

Two references to one key (`tool.id` from `loan` and from `tool_tag`) share their last stretch
and their one head. This is the fork of
[#268](https://github.com/tympan-dev/tympan/pull/268) read from the other end, and not a second
mechanism. #268 covers a shared **source** only. What is added:

- `fork::find` also groups edges by the end they enter (a box, or a box and a row), under the
  same conditions read from that end: the sources beyond one side and level with one another,
  one style and one head, labelled edges of different colours apart, shared whole or not at all.
- The group goes through the same trunk path; there is no second router.
- Labels stand on the legs at the source ends.
- An edge that would sit in a fork and in such a join is the fork's.
- A row end is not a stated port, so it does not take an edge out. The diamond exception has no
  mirror.
- The audit's overlap detector already measures a shared run backwards from a common end; it
  learns to allow a join there.

### Long tables

A row is 26 units, so a table of 30 rows is 826 units tall. It is drawn; the size warnings
apply as to any figure, and nothing is squeezed. A box holds at most 60 lines (S016).

Rows are left out only openly. A line starting `...` is drawn quiet, as written:

```text
... 12 more columns
```

It has no name, so nothing refers to it; a reference to a row left out is an unknown row. A
bare `...` is refused: the words say what is missing. Tympan does not check the number.

### Errors

Sequences hold S025 and S026.

| Code | When | The fix offered |
|---|---|---|
| S027 (new) | A line of `table`, `fields` or `methods` cannot be read | The line to write |
| S028 (new) | A row is named that is not there, or the box has no rows. The message lists the rows there are | The nearest row, tried as a whole like any fix; for a box with no rows, the box alone |
| S011, widened | A row named twice in one box, or a reference stated by `->` and again by an edge | Remove the second |
| S016 | More than 60 lines in a box | |

Spellings an author brings are refused under S027 with the line to write, one finding for each
kind, as for sequences:

| Written | Answer |
|---|---|
| `id integer` | `id: integer` |
| `int id PK`, `int member_id FK` (Mermaid) | `id: int PK`; for `FK`, `-> box.row` |
| `member_id: integer FK` | `-> box.row` in place of `FK` |
| `id: int {constraint: primary_key}` (D2) | `id: int PK` |
| `PRIMARY KEY`, `UNIQUE`, `NOT NULL` | `PK`, `unique`, delete (a type is required unless it ends in `?`) |
| `+String name` (Mermaid) | `+ name: String` |
| `+start() void` | `+ start(): void` |

In a line, every finding names the file, line and column inside the string.

### What is measured

- A table has three columns: names, types, keys. Each is as wide as its widest word over all
  rows; the box is as wide as they are with the gaps and padding, or as its head, to the next
  whole unit. A class has the mark, the name and the type, set to the right edge.
- The head is 34 units and a row 26, whole numbers, so every baseline and every row end falls
  on a whole pixel at 1x and 2x. Nothing wraps.
- New kit keys under `[table]` (head, row, padding, gap between columns); absent keys take the
  built-in values. Words use the existing text roles. The head is the hue's `solid` with words
  in the paper's colour, which the kit already holds to 4.5 to 1.
- **No new font.** Names and types are in DM Sans, aligned in columns. A figure set both ways
  is in the pull request: DM Mono read no better, came out the same width, and would add about
  52 KB a weight to the binary.

### Beside D2 and Mermaid

| | Tympan | D2 0.12 | Mermaid |
|---|---|---|---|
| A table | `table`, `name: type` | `shape: sql_table` | `erDiagram`, `type name PK` |
| A reference | `->` on the row | `a.x -> b.id` | between tables, not rows |
| Mark and line can disagree | no | yes | yes |
| Crow's feet | from the row | two arrowhead keys an edge | written in the arrow |
| A class | `fields`, `methods` | `shape: class` | `classDiagram` |
| Placing | `areas` | automatic (ELK joins rows) | automatic |
| The figure is checked | yes | no | no |

## Proof obligations

**No kernel change and no new theorem.** A table reaches the kernel as a `Box` item, each word
as a `Label` item inside it with its cell of the column as its slot, the rule of a class as a
stroke, and each line as any edge.

The statements are those of [`docs/spec/kernel.md`](../spec/kernel.md); each holds where
nothing is reported.

| Claim | Standing |
|---|---|
| A word's ink is inside its cell (its slot) | **Proved**: `check_sound_slot` |
| A word and its cell are inside the border of its table | **Proved**: `check_sound_parent` |
| The smallest rectangles around two words' ink and cell share no point | **Proved**: `check_sound_labels` |
| Two tables have at least `clearance` between them on some axis | **Proved**: `check_sound_boxes` |
| Tables and cells are inside the canvas | **Proved**: `check_sound_canvas` |
| A class's rule keeps a unit from a word's ink and cell | **Proved**: `check_sound_strokes`; that the rule is handed to the kernel as a stroke is tested |
| A line's segments join, its first reaches the box it comes from and its last the box it goes to | **Proved**: `check_sound_joined`, `check_sound_start`, `check_sound_end` |
| A line is parted from every box that holds neither of its ends, and from the rectangle around every word's ink and cell | **Proved**: `check_sound_through_box`, `check_sound_over_label` |
| Two lines are parted unless they cross, or share a trunk and an end | **Proved**: `check_sound_edges` |
| A row end is on the left or right side, at the middle of its row | Tested: a property test over placed figures, on the snapped grid too (`snap` keeps order and equality, `snap_monotone`) |
| A level pair is level | Tested |
| The ink of rows, heads and lines stays where the items say | Tested: the pixel audit |

That several labels may share one box is what the checker's rules say today; the first pull
request confirms it with a fixture. Mutants to be killed: a column measured without one row;
a row end a unit off its row; a levelled box moved past its cell; a join drawn where the fork
rule's conditions fail.

## Design and boundaries

- `tympan-model`: a box gains rows or members with spans; an edge end gains an optional row.
- `tympan-source`: the three strings, `box.row` ends, S027, S028.
- `tympan-layout`:
  - measure and place rows; a table keeps its own height; `settle` levels by the height each
    line meets each box at;
  - **ports by row** (from the owner of `ports.rs`): a row end is a point span per **end**, not
    per side, carried on the plan's way as a stated offset is. It never moves: it is left out
    of spreading, other ends on its side keep a lane's pitch from it, straightening may only
    move the other end to meet it, `crowded()` counts it as taken, and a run at one height
    through a box takes it as the anchor. Forks do not treat it as stated;
  - lanes order two or more row lines in a gap by the usual rule. **That order is not
    guaranteed free of crossings**: fixtures with five and more rows in both directions come
    first;
  - a row referring to a row of its own box extends the self-loop code, which chooses its own
    ports today;
  - no kernel change, as long as a row (26) is at least a lane's pitch (16).
- `tympan-engine`: codes, report (the line of a row that refers to another is addressed `loan.member_id.line`).
  `tympan-export`: unchanged. `tympan-kit`: `[table]`.

Edges that come from rows follow the `[[edge]]`s, in the order of the boxes in the file and of
the rows in a box, so lanes are stable.

## Compatibility and reversibility

New keys on a box and a new spelling of an edge end. No existing figure changes a byte. The
row grammar is the part that is costly to undo once figures use it.

## Alternatives

- **Edges only** (`from = "loan.member_id"`), no arrow on the row. One way to say a line, but
  the `FK` mark is then written apart from it and can disagree, and each reference takes five
  lines.
- **Both allowed for one reference.** Two places to read, and a question of which wins.
- **`id integer`, without the colon.** Shorter, but Mermaid writes the type first, and an
  author with that habit would draw a table of names that are types. The colon says which is
  which and matches D2 and sequences.
- **A table as a container of row boxes.** Routing would work at once, but every row would be a
  bordered box, the look this avoids.
- **`rows` for the string.** A container has `rows` already, its row sizes; one word would mean
  two things by the type of its value.
- **A mono face.** Above.

## Evidence and rollout

The mock-ups (a throwaway program with the built-in kit, text shaping and exporters; places and
routes set by hand, nothing checked by the kernel) are in the pull request. The same figures in
D2 0.12 come out 943 and 934 units wide against 830.

Each pull request is useful by itself:

1. **Tables with whole-box edges:** `table`, keys, measure, drawing, `...` lines, S027. A table
   is joined box to box with `[[edge]]` and `to_head = "cf-many"`; `->` and `box.row` are
   refused as not there yet.
2. **Ports by row:** `box.row` ends, `->`, crow's feet from the row, levelling, the C, S028.
   It reports, over fixtures with five and more row lines in one gap going both ways, the
   crossings drawn against the fewest that any order of the lanes gives (found by trying them
   all). It does not land drawing more: D2's routing is the bar, so the order is mended first.
3. **Joins at a shared row**, after #268 is on `main`.
4. **Classes:** `fields`, `methods`.
5. **Guide and gallery:** `tympan guide tables`, the two figures beside D2 and Typst, the
   coverage row. Closes #88.

## Unresolved questions

None blocking.

## Decision log

- 2026-12-24: The look (no grid of rules, quiet types and keys, levelled rows, inheritance as
  one trunk) and DM Sans with no new font were accepted by the coordinating agent under the
  owner's delegation, which asked for the points on levelling, joins, the C, errors, long tables
  and the order of the pull requests.
- 2026-12-24: **Accepted** under the owner's delegation, with the row on which a reference is
  written, a grid row that grows for level rows, tables keeping their own height, S027, S028
  and the order of the pull requests. Added at acceptance: `UQ`, no comments in `fields` and
  `methods`, composite keys out of scope as one line, the proof table held to the record, and
  the measure of crossings for the second pull request.
- 2026-12-24: The key is `table`, not `rows`, which a container already has.
- 2026-12-24: The line of a row is reported as `loan.member_id.line`, not `loan.member_id`, which
  is the name of the row as drawn: every id of a report is of one thing. The name of a row holds no
  dot, so `line`, `type` and `keys` after it clash with nothing, and no name is refused for them.
- 2026-12-24: References (`->`) to one row with one head there share its port and their turn from
  the second pull request on: a side of a row takes one line, so without it the example of this
  RFC could not be drawn. Joins of `[[edge]]`s, and of lines that come by different ways, stay
  with the third.
- 2026-12-24: `cf-one` and `cf-many` are drawn with a ring, as the notation has it: without one a
  bar says "one" and `integer?` read as required. D2 draws the same for these names.
