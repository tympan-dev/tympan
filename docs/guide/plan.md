# Drawing a figure in another app

You hold the tools of a whiteboard or a drawing app, and want your figure there as shapes that
people can move. Write the figure, let Tympan check it, and take its **plan**: one step for each
thing to draw. You translate the steps into the app's calls. The plan is right, so when the app
shows something else, the cause is the app or your translation.

```toml figure.toml
[figure]
title = "A returned book"
alt = "A book scanned at the front desk goes to the shelves."
areas = "desk shelves"

[box.desk]
label = "Front desk"
areas = "scan"

[box.scan]
label = "Scan"
color = "iris"

[box.shelves]
label = "Shelves"
color = "jade"

[[edge]]
id = "shelve"
from = "scan"
to = "shelves"
label = "goes back"
```

```console
$ tympan check figure.toml --plan
```

The plan is the report's last key, `plan`, with one step to a line. It is `null` unless the
report is `ok`. A figure with something a plan has no step for, such as a chart or a timeline, passes its
checks and is refused by name (X004): show a picture of it, from `tympan render`.

## Before the first call

1. **Read `must_know`.** It lists every kind of step (`draw`), `shape` and `head` in the plan. If
   one is unknown to you, or `schema` is not `tympan.plan/v1-draft`, stop and draw nothing.
2. **Choose one scale.** Lengths are Tympan's units. Multiply every one, type sizes and line widths
   too, by one factor, and add one offset. Text left at another size no longer fits its room.
3. **Give an `id` to edges that share both ends** if you will change them later. An edge without
   one is named by its ends, `desk>shelf`; the second of two such is `desk>shelf~2`, and
   `"positional": true` marks an id that another edge between them can shift.

## The calls, in the order of the steps

A parent comes before what is in it, and boxes before their lines. In a figure with `reveal`, each
step also has the first frame it is in, so slides can be built in the app the same way.

| Step | Make | Take care |
|---|---|---|
| `text` | The title, or words without a box | A line may end at them |
| `container` | A frame, `heading` its text's corner | Children: `in_parent`, if the app counts from the frame |
| `box` | The shape with its text in one call | `rect` is a corner and a size, `center` a middle: use what the app asks for |
| `table` | The app's table; or `rect` in `fill`, the `head`, each text, last the `border` | Nothing is drawn between `rows`. An end with a `row` is at the middle of its side; `side` and `fraction` are the whole table's |
| `symbol` | An image from `svg`, at `rect` | |
| `line` | A connector from box to box | Fix its ends: `side` and `fraction`. Fix its bends: `points` |

- A `shape` the app lacks: place `svg`, the outline, as an image and the text over it.
- A text of a line has its middle at `on.point` plus `on.offset`. Where the app only takes a share
  of the line, give `on.share`.
- A text with a formula has `svg`, the text drawn. `align` says which side stays when a text gets wider.
- `shared` names the lines a line runs together with on purpose. Let them lie on each other.
- `checked.allowed` and `checked.crossings` are what the author accepted: leave them.

## Whose difference is it?

Read back what the app made: positions, sizes and routes, not only a screenshot. Undo your scale and
compare with the plan, by `id`.

| What you see | Whose it is | What to do |
|---|---|---|
| Every text wider or narrower by about one factor | The app's font | Plan with that font, below |
| One text wider than its `room` | The app's font, in a tight place | The same, or break the line in the figure |
| A line on another `side`, or with other `legs` | The app routed it | Fix its ends and bends, or turn its routing off |
| A label off its place, the line right | The app placed it | Set its offset, or make it a text of its own |
| Off by exactly half a width and height | You | A corner went where a middle belongs, or the reverse |
| Off by exactly the parent's corner | You | `rect` went where `in_parent` belongs, or the reverse |
| All sizes off by one factor, or places by one offset | You | One value missed the scale |
| Off by less than one unit | Rounding | Leave it |

If all of it agrees and the picture is still not good, the figure is not good: change the figure,
not the board, and plan again.

## What the plan claims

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

Say what you compared, not that the board is checked. With one scale for everything the claims hold,
`clearance` and `line_gap` scaled alike; each place you round takes its rounding off them.

## Will the text fit in the app's font?

Ask before you draw. For Arial or Liberation Sans, which nearly every app has, Tympan's repository has
the folder `kits/arimo` (not in the binary): fetch it and pass `--kit`. If you have the app's font as a file,
a small kit sets the figure in it, and Tympan makes the boxes as wide as that font needs.

```toml board/kit.toml
kit = 1
name = "board"
extends = "tympan"

[font.board]
file = "Board.ttf"         # the app's font; sha256sum prints the digest
sha256 = "acad6de1fc93436f5c0f1f4137751ef04f1aea3063e7036535970ffcfbd79f72"

[text.title]
font = "board"

[text.group]
font = "board"

[text.box]
font = "board"

[text.note]
font = "board"

[text.edge]
font = "board"
```

```console
$ tympan check figure.toml --kit board --plan
```

Draw from this plan. Without the font file, measure every text as the app has set it. The factor is
the largest of app width / `ink.width` over all texts, not that of one text. If it is 1.1, give the
kit's text roles a `size` a tenth larger and draw at the old size: then every room has that tenth to
spare.
