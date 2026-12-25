# Your own look

A figure says what is in it; a kit says how it looks. Take the smallest step that does the job.
Every key: [the kit format](https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md).

## A colour of your own

```toml figure.toml
[figure]
alt = "A service writes to its store."
areas = "api store"

[colors]
brand = "#1F6F8B"          # or "oklch(0.55 0.10 230)"

[box]
api = { label = "Service", color = "brand" }
store = { label = "Store", symbol = "store" }

[[edge]]
from = "api"
to = "store"
```

```console
$ tympan check figure.toml
```

The line is the value; fill and lettering come from it in each theme. A line the paper would hide
is drawn lighter or darker, and the report's `colors` says so.

## A kit that several figures share

A directory with a `kit.toml`, which states only what differs from the built-in kit.

```toml house/kit.toml
kit = 1
name = "house"
extends = "tympan"

[colors]                   # the same table as in a figure: move it here
brand = "#1F6F8B"

[box.plain]
radius = 0
```

A figure names it by a path from its own directory; `"../house"` is fine inside a repository.

```toml shared.toml
[figure]
alt = "A box."
areas = "api"
kit = "house"

[box.api]
label = "Service"
color = "brand"
```

```console
$ tympan check shared.toml
$ tympan check shared.toml --theme dark
```

`tympan kit check house` reads a kit by itself: its faults, every colour that reads too faintly in a theme, and with `-o specimen.png` a figure that uses all of it, to look at.

```console
$ tympan kit check house
```

`--kit DIR` draws any figure with that kit, whatever the figure says. A fault of a kit is reported with its file and line, and where the change is certain the fix edits `kit.toml`: each of its edits names the `file`.

## Type

Five text roles: `title`, `box`, `note`, `group` (a container's heading) and `edge`. A box or an edge takes another of yours with `text = "name"`.

    [text.box]
    font = "display"         # a [font.<name>]; the built-in kit has "sans" and "display"
    size = 15
    weight = 600
    optical_size = 14        # for a font with that axis
    tracking = 0.5
    features = ["kern", "liga"]
    line_height = 20
    uppercase = true

A font of your own is a file in the kit, stated with its SHA-256. Leave `sha256` out and `kit check` offers it:

    [font.serif]
    file = "fonts/MySerif.ttf"
    sha256 = "<64 hex digits>"

Math (`math = true` in a figure) is set with the font `[math]` names, which needs a `MATH` table; a kit that extends the built-in one has it already. Without it such a figure is K008.

    [math]
    font = "math"            # a [font.<name>]
    smallest = 9             # scripts are not set smaller

## Colour roles and tints

A role is a `base`, and each theme says how `fill`, `line` and `text` are made of it: `derive.fill` and the like give an OKLCH `lightness` and a multiple of the base's `chroma`. State a tone on a role to take it as written.

    [theme.light.color.moss]
    base = "#4A7A3A"

    [theme.dark.color.moss]
    base = "#4A7A3A"
    line = "#9BD486"

`paper`, `ink`, `muted` and `neutral` are the theme's own. Give a role to both `light` and `dark`, and look at both.

## Boxes, edges and gaps

`[box.plain]` and `[box.container]` take `radius`, `stroke`, `padding` and `color`; a container
also `heading_gap`. `[box.<name>]` is a style a box picks with `style = "name"`; `cylinder`,
`document`, `hexagon`, `queue`, `diamond`, `pill`, `oval`, `circle`, `person`, `cloud` and `text` (words without a box) are the shapes. `[border.<name>]` takes `stroke` and
`dash` (dash and gap) for `border = "name"` on any box. `[edge.default]` and your `[edge.<name>]` take
`stroke`, `corner`, `head`, `head_length`, `head_width`, `label_gap`, `label_margin` and `dash`.
`[spacing]` sets the gaps. A length is a multiple of 0.125.
A line that layout places keeps 8 units from a box's corner, or `radius` if that is larger, also
when `radius = 0`.

## Symbols

A symbol is a small SVG file in the kit, of paths and basic shapes, painted with `line`, `fill`,
`text`, `muted`, `paper` or a hex value. State what it covers and where lines meet it:

    [symbol.valve]
    file = "symbols/valve.svg"
    bounds = [-11, -11, 22, 22]      # x, y, width, height, about the centre
    ports = { n = [0, -11], e = [11, 0], s = [0, 11], w = [-11, 0] }

Painting outside `bounds` is refused. 22 units is a label's line height, so a symbol of that size makes no box taller.

A line icon drawn on 24 units comes over with two changes: take out `viewBox`, `width` and `height`, and move its middle to the origin. `currentColor` is the box's line, and round ends and joins are kept.

    <svg xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="2"
         stroke-linecap="round" stroke-linejoin="round">
      <g transform="translate(-12 -12)">
        <path d="M12 21V11 M7 21H17 M12 13C12 8 8 6 3 6C3 11 7 13 12 13"/>
      </g>
    </svg>

A round end reaches half the stroke past its point: an icon that keeps 2 units clear of the edge of its 24 fits the bounds above.

## Two kits to read

`kits/tympan/kit.toml` in Tympan's repository is the built-in kit, with every table written out. `kits/drafting/kit.toml` is a second, unlike it: square corners, heavy rules, capitals, cream paper by day and a blueprint by night.
