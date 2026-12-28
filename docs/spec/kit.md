# The kit format, version 1

A kit says how a figure looks: fonts, colours, the geometry of boxes and edges, spacing and
symbols. A figure says what is in it and where ([the figure format](figure.md)). This file is the
definition of the format; [`schema/kit-v1.json`](../../schema/kit-v1.json) is the same for tools,
and `tympan schema kit` prints it.

**Accepted under the owner's delegation on 2026-12-23.**

## Three levels

1. Built-in colour names (`blue`, `iris`, ...). Most figures need nothing else.
2. `[colors]` in a figure: colours of its own.
3. A kit directory, for what several figures share.

```toml
# figure.toml
[figure]
kit = "house"              # the directory house/ beside this file
areas = "api store"

[colors]
brand = "#B4530F"

[box.api]
label = "Our service"
color = "brand"
```

```toml
# house/kit.toml
kit = 1
name = "house"
extends = "tympan"

[colors]                   # the same section, moved by cutting and pasting
brand = "#B4530F"
```

## Which kit draws a figure

The first of these that is given:

1. `--kit DIR` on the command line, or `kit=DIR` in a Markdown marker.
2. `[figure] kit` in the figure. `"tympan"` is the built-in kit. Any other value is the path of a
   kit directory.
3. The built-in kit `tympan`.

The path of `[figure] kit` is relative to the figure's directory, with `/` between parts; it is not
absolute and has no empty part and no backslash. `..` is allowed, so that figures in different
folders can share a kit, as long as the directory it leads to, links followed, lies inside the
figure's repository: the nearest directory at or above the figure's that holds `.git`. Outside a
repository that is the figure's directory itself, so the kit lies there or below, and K001 says
why. The rule is the same for a figure drawn alone and for one in Markdown. A path that breaks a
rule or leads to no kit is K001 at the figure's line. A chart's data file keeps its stricter rule,
without `..`.

The theme is `--theme`, else `[figure] theme`, else `light`.

The kit's files are part of the figure's digest, so changing `kit.toml`, a font or a symbol makes
embedded images stale.

## A kit directory

`kit.toml`, and the font and symbol files it names. A path inside a kit is relative to the kit
directory, with `/` between parts, and no empty, `.` or `..` part: a kit is self-contained.

`extends = "tympan"` starts from the built-in kit. Tables merge key by key; any other value
replaces what was there. A file is looked for in the kit first, then in the built-in kit. Only
`tympan` can be extended. Without `extends`, the kit states everything marked required below.

## Values

TOML 1.1 is the syntax. These values have a smaller syntax of their own (EBNF):

```ebnf
name    = lower, { lower | digit | "_" | "-" } ;
colour  = hex | oklch ;
hex     = "#", 6 * hexdigit ;
oklch   = "oklch(", sp, lightness, ws, number, ws, number, sp, ")" ;
lightness = number, [ "%" ] ;          (* 0 to 1, or 0% to 100% *)
                                       (* then chroma 0 to 0.5, then hue in degrees *)
number  = ( digit, { digit }, [ ".", { digit } ] ) | ( ".", digit, { digit } ) ;
feature = 4 * printable, [ "=", digit, { digit } ] ;     (* "kern", "liga=0" *)
path    = part, { "/", part } ;        (* a part is not "", "." or ".." and has no "\" *)
lower = "a" ... "z" ;  digit = "0" ... "9" ;  ws = space, { space } ;  sp = { space } ;
```

A colour is opaque. `#F60` is refused with a tried fix that writes `#FF6600`, and eight digits
such as `#B4530FFF` are refused saying that there is no alpha.

A **length** is a TOML number of scene units, a multiple of 0.125, at most 16384 either way
(so it is stored exactly). **Insets** are one length, or an array of one, two or four, in the
order of CSS: all; vertical and horizontal; top, right, bottom, left.

## Tables

Unknown keys and tables are faults. "Req." means that a kit without `extends` must state it.

### Top level

| Key | Type | Req. | Meaning |
|---|---|---|---|
| `kit` | integer, `1` | yes, also with `extends` | The format version, checked before anything else |
| `name` | name | yes; inherited through `extends` | The kit's name in reports |
| `extends` | `"tympan"` | no | Start from the built-in kit |
| `colors` | table of name = colour | no | Colours by one value each, in every theme |
| `color_words` | table of role = array of strings | no | Words people write for a colour. A figure that writes one is told the role, with a fix; they are not aliases |
| `min_px` | length, above 0 | no; 8 | The smallest type that reads where a figure is shown, in pixels (W014) |

### `[font.<name>]`

| Key | Type | Req. | Meaning |
|---|---|---|---|
| `file` | path | yes | A TrueType or OpenType font in the kit |
| `sha256` | 64 hex digits | yes | Of the file; a mismatch is K002. Left out, it is K005, which says the file's digest and offers it as a tried fix |

### `[math]`

| Key | Type | Req. | Meaning |
|---|---|---|---|
| `font` | name of a `[font]` | yes | A font with a `MATH` table, which sets the math of a figure with `math = true` |
| `smallest` | length, above 0 | yes | Scripts are not set smaller than this |

A kit need not have the table; a figure with math under such a kit is K008.

### `[text.<name>]`

`title`, `box`, `note`, `group` and `edge` are required. Further names are roles a figure may ask
for with `text = "<name>"`.

| Key | Type | Req. | Default | Meaning |
|---|---|---|---|---|
| `font` | name of a `[font]` | yes | | |
| `size` | length, above 0 | yes | | The em size |
| `weight` | integer, 1 to 1000 | yes | | The variable font's weight |
| `optical_size` | length, above 0 | no | follows `size` | The variable font's optical size |
| `tracking` | length, may be negative | no | 0 | Added after every glyph. Above 0, no optional ligature (`liga`, `clig`) is formed, whatever `features` say |
| `line_height` | length, above 0 | yes | | Between baselines |
| `uppercase` | boolean | no | `false` | Set in capitals |
| `wrap_width` | length, above 0 | no | none | Maximum line width in scene units before automatic balanced wrapping |
| `features` | array of feature | no | none | OpenType features that depart from the defaults of the shaper; stating a default changes nothing |
| `fallbacks` | array of `[font]` names | no | none | Fallback faces tried in order when the primary face lacks a character |
| `mono` | name of a `[font]` | no | none | Monospace face for inline `` `code` `` spans |
| `italic` | name of a `[font]` | no | none | Italic face for inline `*italic*` spans |

### `[box.<name>]`

`plain` and `container` are required. Further names are styles a figure asks for with
`style = "<name>"`; a figure's `shape` uses the style of that shape's name.

| Key | Type | Req. | Default | Meaning |
|---|---|---|---|---|
| `radius` | length, 0 or more | yes | | Corner radius |
| `stroke` | length, 0 or more | yes | | Border width, inside the box |
| `padding` | insets, 0 or more | yes | | Between border and content. A shape asks a least padding, which the fault names; a round corner asks at least about 0.29 of `radius - stroke` (K009) |
| `color` | colour role | no | the theme's `neutral` | The colour of a box that names none |
| `heading_gap` | length, 0 or more | no | 0 | Between a container's heading and its grid; at least 4 where the heading has a symbol |
| `shape` | `rectangle`, `cylinder`, `document`, `hexagon`, `queue`, `diamond`, `pill`, `oval`, `circle`, `person`, `cloud`, `text` | no | `rectangle` | The outline. A container is a rectangle. `text` is words without a box, with a `stroke` of 0; `plain` and the styles named after another shape cannot be it |
| `widths` | array of even positive whole scene units, strictly ascending | no | `[]` | Short scale of box widths: a box without `width` snaps its natural width up to the least entry at least its own width (or `even_up` above the last entry); empty disables quantization |

The built-in kit's style for `shape = "text"` is `[box.text]`, with a padding of `[2, 4]`. A kit that
extends it and had a style of that name before says which it is: one without `shape` is K010, and
the tried fix writes `shape = "rectangle"`, which keeps the boxes it drew. A figure's `shape = "text"`
is then K003.

### `[border.<name>]`

A border a figure gives any box with `border = "<name>"`. The table is optional, and so is each key.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `stroke` | length, above 0 | the box style's | Border width, inside the box |
| `dash` | two lengths above 0 | solid | Dash and gap, fitted to each side |

The built-in kit has `dashed` (`[6, 4]`), `dotted` (`[2, 3]`) and `thick` (`stroke = 2.5`). The
padding of a style is judged under its own `stroke`. Under a thinner border the round corner reaches
further in, and a figure in which something is then drawn across it is K009.

### `[edge.<name>]`

`default` is required. Further names are styles a figure asks for with `style = "<name>"`.

| Key | Type | Req. | Default | Meaning |
|---|---|---|---|---|
| `stroke` | length, above 0 | yes | | Line width |
| `corner` | length, 0 or more | yes | | Radius of a bend |
| `head` | `"arrow"` or `"none"` | yes | | At the `to` end |
| `head_length`, `head_width` | number from 0, at most three decimals | no | 6, 5 | In strokes. Times the stroke it must be a whole number of 1/1024 |
| `label_gap` | length, 0 or more | yes | | Between a label and its line |
| `label_margin` | length, 0 or more | no | 0 | Kept free at each end of the leg under a label |
| `dash` | two lengths above 0 | no | solid | Dash and gap |

### `[spacing]`

All required: `column_gap`, `row_gap` (lengths, 0 or more; labels and routes widen them),
`clearance` (0 or more, the least distance between unrelated boxes), `lane_pitch` (above 0,
between two routes in one channel), `margin` (insets, between drawing and canvas edge),
`title_gap` (0 or more).

### `[sequence]`

How a sequence diagram is spaced. The table and each key may be left out.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `gap` | length, 0 or more | 112 | The least distance between two lifelines |
| `box_gap` | length, 0 or more | 28 | The least distance between two participants' boxes; `clearance` if that is more |
| `margin` | length, above 0 | 14 | Between words and the lifelines beside them, and under the last step |
| `loop_width`, `loop_height` | length, above 0 | 30, 20 | The loop of a message to oneself |
| `bar_width` | an even whole number above 0 | 10 | The width of an activation bar |
| `frame_inset` | length, above 0 | 14 | Between a group's frame and the outermost lifeline it holds |
| `lifeline` | whole number, 1 to 100 | 50 | Percent of the participant's line colour a lifeline has; the rest is paper |

Words are set in `text.edge`, lines take the stroke, corner and head of `edge.default`, and a
reply the dash of `edge.dashed`.

### `[timeline]`

The sizes of a timeline (a chart of `kind = "timeline"`). The table and each key may be left out.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `bar_height` | length, above 0 | 26 | The height of a bar with words on one line |
| `gap` | length, 0 or more | 6 | The least distance between two items of a lane; a bar stops half of it short of each of its dates |
| `inset` | length, 0 or more | 8 | A lane's room above and below its rows |
| `diamond` | length, above 0 | 12 | The width and height of a milestone |
| `radius` | length, 0 or more | 4 | A bar's round corner |
| `padding` | length, 0 or more | 6 | Between words in a bar and the bar's ends |
| `arrow` | length, above 0 | 1.5 | The width of an arrow's line; its head is four fifths of `edge.default`'s |

Words are set in `text.edge`, lanes' names in the same face in bold, and a bar takes the border
of `box.plain`.

### `[table]`

The sizes of a box with `table` ([the figure format, "`table`"](figure.md#table)). Neither the
table nor any key is required. **A key that is absent has the standard value below**; the built-in
kit states none. Every key is a length.

| Key | Range | Standard | Meaning |
|---|---|---|---|
| `head` | an even whole number above 0 | 34 | Height of the head |
| `row` | an even whole number, at least `spacing.lane_pitch` | 26, or `lane_pitch` to the next even number where that is more | Height of a row |
| `inset` | a whole number, 0 or more | 6 | Above the first row and below the last |
| `padding` | 0 or more | 14 | Between the border and the words, left and right |
| `column_gap` | 0 or more | 18 | Between the names and the types |
| `key_gap` | 0 or more | 14 | Between the types and the keys |
| `head_size` | above 0 | 16 | Size of the head's words, set as `[text.box]` |
| `name_size` | above 0 | 15 | Size of a row's name, set as `[text.edge]` |
| `type_size` | above 0 | 14 | Size of its type, set as `[text.note]` |
| `key_size` | above 0 | 11 | Size of `PK` and `UQ`, set as `[text.group]` with half its tracking |

The heights are whole, so every edge of a row and every baseline is on a whole pixel at one and at
two pixels to a unit. The head is the box's `solid` with words in whichever of `paper` or `ink`
has higher APCA contrast against it (`paper` on light solids, `ink` on dark Variant B solids);
names are `ink`, types `muted` (in `note.mono` when present), keys the box's `text`; the rows
stand on `paper`. The border and its radius are those of `[box.plain]`, the radius at most three
eighths of `head`.

### `[theme.<name>]`

A theme holds every colour. All themes are checked whichever one is drawn.

| Key | Type | Req. | Meaning |
|---|---|---|---|
| `paper` | colour | yes | The background |
| `ink` | colour | yes | Text on paper |
| `muted` | colour | yes | Notes and headings |
| `neutral` | colour role | yes | The role of a thing that names none |
| `line_contrast` | number, 1 to 7 | no, 3 | What a line made from a `[colors]` value needs against `paper`. The built-in dark theme states 4.5 |
| `derive.fill`, `derive.line`, `derive.border`, `derive.text` | `{ lightness = 0..1, chroma = 0..4, mix = 0..1, hue_shift = bool }`, each part optional | no | How a tint is made from a base: absolute OKLCH lightness and chroma multiplier, or paper-relative OKLab `mix` weight toward the base, with optional dark-mode warm `hue_shift`; `border` derives a calmer default box border while `line` keeps full-chroma routes |
| `panel_depth` | `{ fills = [c0, c1, c2], lines = [l0, l1, l2] }` or `{ flat = true }` | no | Container tones at nesting depths 0, 1 and 2+; omitted, steps automatically by `|ΔL| >= 0.02` from `panel` |
| `color.<name>` | `{ base, fill, line, border, text, solid }`, each a colour, each optional | no | A colour role |

Optional `[role.primary]` and `[role.quiet]` tables at the top level tune `[box.<id>]` `role = "primary" | "quiet"` with `stroke`, `solid`, `fill_shift` (`-100..=100`), `border_strength` (`1..=100`) and `muted_text`; omitted, `primary` uses a 2-unit full-chroma border and deeper fill, and `quiet` uses a fainter border, paper wash and `muted` text.

A role has five tones: `fill` behind text, `line` for routes and emphasized borders, `border` for
default box borders (defaults to `line` when omitted), `text` for words, and `solid`, an area
that holds high-contrast text (`paper` in light themes, `ink` on Variant B deep chromatic dark
solids, chosen by higher APCA `|L^c|`). `fill`, `line`, `border` and `text` are used as written;
one that is not written is made from `base` by the theme's rule, or is `base` itself where the
theme has no rule, and one with neither is K004. `solid` is used as written; else it is derived
via APCA (`solid_apca`: deep chromatic `L` in `0.36..=0.48` on dark themes where `ink` clears
`|L^c| >= 60`, and darkened on light themes where `paper` clears `|L^c| >= 60`). Charts give
unnamed series the roles `blue`, `red`, `cyan`, `orange`, `jade`, `iris`, `pink`, `green`, and
draw gridlines from `panel` when there is one.

A colour that sRGB cannot show keeps its lightness and hue and loses chroma until it fits.

### `[symbol.<name>]`

At most 256. A box asks with `symbol = "<name>"`. It stands half the box's side padding from the
words, and never less than 4.

| Key | Type | Req. | Meaning |
|---|---|---|---|
| `file` | path | yes | An SVG of the subset below |
| `bounds` | `[x, y, width, height]`, width and height above 0 | yes | Around the symbol's origin; what it paints lies inside |
| `ports` | `{ n, e, s, w }`, each `[x, y]` inside the bounds | yes | Where edges meet it |

A symbol file is a subset of SVG in scene units; anything outside it is K007, never skipped.
Elements: `svg` with the SVG `xmlns`, `g`, `path`, `rect`, `circle`, `ellipse`, `line`,
`polyline`, `polygon`, and `defs` holding `linearGradient` with `stop`. Painting: `fill`,
`stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `transform`, `id`. Colours:
`var(--fill)`, `var(--line)`, `var(--text)` (the box's role), `var(--paper)`, `var(--ink)`, each
with an optional `#RRGGBB` fallback; `currentColor`, which is the box's line; `#RRGGBB`; `none`.
Gradients fill only, with 2 to 16 stops. Every shape but `line` states its `fill`. Caps are `butt`
(the default) or `round`, joins `miter` (the default, limit 4) or `round`; a subpath of no length
with round caps is a dot. What a round cap or join paints counts against `bounds`, rounded
outward. A stroked shape is not stretched. A file is at most 64 KiB, 512 elements, 32 deep and
4096 path steps.

## `[colors]`

One name, one colour, the same in a figure and in a kit:

```toml
[colors]
brand = "#B4530F"
alarm = "oklch(0.60 0.22 25)"
```

Each entry is a role whose `base` is the value, derived in every theme by that theme's rules,
exactly as a `color.<name>` with only a `base`, `solid` included. It works wherever a colour name does: boxes,
containers, edges, chart series, reference lines and marks. It is used only where named: an
unnamed series never takes it. At most 64 entries. An entry that nothing names is accepted.

**A value is a string.** The table form `brand = { light = "...", dark = "..." }` is reserved and
not read: it is refused (S004 in a figure, K005 in a kit) with words that point to the theme
tables of a kit, `[theme.<name>.color.brand]`.

**Names.** A name the kit already has (`blue`, `slate`, `panel`, a role of the local kit, or a
name in its `[colors]`) is refused, so a name has one meaning: S024 in a figure, K003 in a kit. A
kit that wants another `blue` writes `[theme.<name>.color.blue]`, which says so.

**The line is the value.** A theme's `derive.line` is for its own hues and does not apply: the
line of a `[colors]` value is the value itself in every theme, so yellow stays yellow on dark
paper and two values far apart as written stay apart. `fill` and `text` take the theme's
lightnesses like any role's, so fills of values that differ only in lightness look alike; the
line and the label tell them apart. `solid` starts from the line.

**A line that would not be seen.** Where the value has less than the theme's `line_contrast`
against its paper, its OKLCH lightness moves away from the paper's, keeping the hue, until it has
that. The report's `colors` states each such move: the name, what was written, what was drawn and
the theme. W011 warns only where the drawn colour would no longer be taken for the written one,
10 or more apart in OKLab (times a hundred, the measure of W008): yellow drawn as mustard, not
terracotta drawn a shade brighter. One value serves every theme, so the fix that writes the drawn
colour is offered only if, with it, no theme warns about that colour. For a chart, W008 judges the series of every theme, not only the one drawn.

**A colour written where a name goes.** `color = "#B4530F"` stays S005, and offers a tried fix
that adds the value to `[colors]` as `custom` (then `custom-2`, ...) and names it.

## Faults

Every fault of a kit is collected, so one run reports them all.

| Code | Raised when |
|---|---|
| K001 | `kit.toml`, a named file or the kit a figure or `extends` names is missing, or a path leaves where it may |
| K002 | A font's SHA-256 is not the one stated |
| K003 | A role that is named is not there, a required one is absent, or a `[colors]` name is taken |
| K004 | A value is not a colour, or a role has no way to get one of its tints |
| K005 | `kit` is not 1, or the file is not a version 1 kit: syntax, unknown key, wrong type, missing key, a length that is not exact |
| K006 | No theme of the name asked for |
| K007 | A symbol outside the subset, or painting outside its bounds |
| K008 | A figure with `math = true` under a kit without `[math]` |
| K009 | A box style's round corner reaches into its padding; so does a container's own `padding` in a figure |
| K010 | A kit that extends the built-in one has a `[box.text]` that states no `shape` |

As for figures, each fault gives the file, line and column; an unknown key or name says
so in its own words and gives the one near name; and where an edit is certain (a misspelt key or
name, a length to round, a digest that is stale) the fix is applied, checked and offered with the
file it edits.

## `tympan kit check DIR`

Reads a kit alone and reports, in `tympan.report/v1`, every fault of it, as W002 every text colour
that reads too faintly and as W026 every line colour that reads too faintly, in every theme, by
APCA-W3 `|L^c|`:

| Measured | Needs |
|---|---|
| `ink` on paper; each role's `text` on its `fill` | APCA threshold for `box` size and weight |
| `muted` on paper | APCA threshold for `note` size and weight |
| Each role's `text` on paper | APCA threshold for `edge` size and weight |
| Text (`paper` or `ink`) on each role's `solid` | APCA threshold for `box` size and weight, at least `Lc 60` |
| Each role's `line` on paper (W026) | `Lc 30`; `panel`, which draws gridlines and container rims, is not measured |

It also draws a specimen: a figure with a box in every colour, every box style, border, text role
and symbol, a container, a table, and an edge in every edge style, checked like any figure. With
`-o OUT.svg` or `-o OUT.png` it writes `OUT.toml`, the specimen, which the report's lines point
into, and one picture to a theme, `OUT.light.png` and so on. `ok` is false, and no picture is
written, when the kit has a fault or cannot draw its specimen; `--deny-warnings` makes a warning
fail the run.

## What a kit does not set

Where a baseline sits and how lines are centred, how strokes and glyphs are fitted to pixels, how
light text on dark is mixed and whether figures (digits) are of one width are Tympan's to get
right, the same in every kit; none of them is a key. A later version may add, as optional keys, a
floor for the size of type in device pixels and a switch for typographic quotes per text role.

## Compatibility

Within `kit = 1` a new version may add optional keys, tables, shapes and symbol elements whose
absence means what it meant before. An older `tympan` refuses what it does not know, by name. A
key that is removed, renamed or given another meaning or default, or a new required key, makes
`kit = 2`.

The built-in kit gains no colour role within `kit = 1`: a figure or kit may give a new name to a
colour of its own, and a later release must not take it. Its roles are `blue`, `iris`, `jade`,
`orange`, `red`, `green`, `pink`, `cyan`, `slate` and `panel`, and a test holds the list. Its
look may change between releases; a kit that extends it changes with it, and its digest says so.

Until 1.0, a kit that is `ok` in one release is read in the next with the same meaning, or gets a
named diagnostic that gives the rewrite as a tried fix, and the release notes list it (decision
P18 in the [decision log](decisions.md)).
