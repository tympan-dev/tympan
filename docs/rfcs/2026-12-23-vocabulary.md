---
rfc: "2026-12-23-vocabulary"
title: "Vocabulary: box shapes, line styles, arrowheads and hues"
status: accepted
implementation: complete
authors:
  - claude
created: 2026-12-23
updated: 2026-12-24
issue: https://github.com/tympan-dev/tympan/issues/86
milestone: "0.2.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Vocabulary: box shapes, line styles, arrowheads and hues

## Summary and motivation

Tympan draws one box shape, one line style, one arrowhead, four hues and slate. D2 and Fletcher
users reach for diamonds, cylinders, dashed lines, two-way arrows and more colours first, so a
flowchart or a data model cannot be said at all. This RFC adds, in the order people use them:

1. four hues: `red`, `green`, `pink`, `cyan`;
2. the line styles `dashed`, `dotted`, `thick`, a head at either end or none, and a set of
   arrowheads;
3. ten box shapes;
4. labels at the ends of a line.

The kernel does not change. Names follow D2 where D2's are sensible, since agents have seen them.

## Observable behaviour

```toml
[box.paid]
label = "Is it paid?"
shape = "diamond"
color = "red"

[[edge]]
from = "paid"
to = "stock"
style = "dashed"            # dashed, dotted, thick; a kit edge style
from_head = "cf-one"        # default "none"
to_head = "cf-many"         # default "triangle"
from_label = "1"            # end labels, later
to_label = "0..*"
```

### Hues

`iris`, `blue`, `cyan`, `jade`, `green`, `orange`, `red`, `pink`, and `slate` for what names no
colour. Jade, orange and slate are unchanged. Iris and blue moved a little (#7846ED to #6D37DF
and #2470FA to #1E79FF; dark lines #9F88FF to #A772FD and #659CFF to #7CAEFF) so that they can
be told apart. Amber and yellow were tried and
left out: a line must be 3 to 1 against white (WCAG 1.4.11), and at that lightness yellow is
olive brown. A second violet was left out for sitting on top of iris.

Tests hold these, in both themes:

- every text is 4.5 to 1 or better on its fill, on paper and on a container's panel, and every
  line 3 to 1 on paper (2.6 on its own tint in the light theme, as jade and orange always have
  been);
- **distinctness**: for every pair with one of the new hues, the line colours are at least 9
  apart in normal vision and 4 apart under protanopia, deuteranopia and tritanopia. The measure
  is Euclidean distance in OKLab times 100, after Machado, Oliveira and Fernandes (2009),
  severity 1.0, applied to linear sRGB.

- **iris and blue**, neighbours in hue, are at least 15 apart in normal vision and 8 under each
  dichromacy.

What that does not give, for a reader with protanopia or deuteranopia: iris and blue both read as
blue and are told apart by lightness alone (8.2 apart in the light theme under deuteranopia, the
closest), and their two pale fills look alike (under 2 apart). A box in either is told by its
outline and its words, a chart series by its name at the line end.

This does not make hue safe as the only channel: no set of eight hues stays far apart for every
reader, and pairs among the older hues are held to no floor but the one above. Every box and line
can carry text, and the line styles give a second channel.

### Line styles

| `style` | Drawn | Meaning by habit |
|---|---|---|
| (none) | solid, 2 units | the normal line |
| `dashed` | 6 on, 4 off | optional, asynchronous, a reply |
| `dotted` | 2 on, 3 off, square dots | weak, a note |
| `thick` | 3 units, the head in proportion | the main path |

The default line and head stay as light as they are. `thick` is a modest emphasis, not a bar:
the figure must still breathe. Three units is centred on a half pixel in a plain SVG at 1x; PNG
and snapped SVG put it on whole pixels.

They are kit edge styles (`[edge.dashed]` with `dash = [6, 4]`), so a kit can add its own and no
source key is new.

A dashed line always inks its ends and its bends: a bend's curve is solid, and each straight run
between bends and ends begins and ends with a dash, the gaps stretched or shrunk to fit. So a
dashed line never appears to stop short of a box, and a corner is never a hole. A run too short
for dash, gap, dash is solid.

### Arrowheads

`from_head` and `to_head`, beside `from_port` and `to_port`:

| Name | Shape |
|---|---|
| `triangle` | filled triangle, the default at `to` |
| `open` | two strokes, a V |
| `hollow-triangle` | outlined triangle (inheritance) |
| `diamond`, `hollow-diamond` | composition, aggregation |
| `circle`, `hollow-circle` | a dot |
| `cross` | an X: refused, lost |
| `cf-one`, `cf-many`, `cf-one-required`, `cf-many-required` | crow's foot, D2's names: zero or one, zero or many, exactly one, one or many |
| `none` | no head; the default at `from` |

`to_head = "none"` is a plain line, `from_head = "triangle"` a two-way one. There is no
`direction = "both"`: one way to say a thing.

D2's `box` is left out.

**Every head fits the box of its style's triangle** (6 strokes long, 5 wide). The two
crow's feet that allow zero are longer, by five twelfths: their ring stands behind the bar or the
foot. Layout reserves the room of the head that is drawn, and the checker's mark is its box or
less. A crow's foot with its bar is small at this size; a kit that wants larger heads sets
`head_length`.

### Shapes

`shape = "..."` on a box; `style` stays the kit role for padding and weight. A shaped box
occupies its bounding rectangle: nothing else enters it.

| `shape` | Text area (w by h is the text with padding) | Where lines may attach |
|---|---|---|
| `rectangle` | the box; the default | all four sides |
| `diamond` | W = w + 2h, H = h + w/2 | the four points, one line each |
| `pill` | between the two semicircles, widened by what the curve takes at the text's top and bottom | top and bottom flat spans; left and right ends, one each |
| `oval` | the inscribed rectangle: W = w√2, H = h√2 | four extremes, one each |
| `circle` | diameter √(w² + h²) | four extremes, one each |
| `cylinder` | below the top cap, above the bottom curve: H = h + 3 cap radii | sides; top and bottom middle, one each |
| `document` | above the wave: H = h + 2 amplitudes | top and sides; the wave's lowest point, one |
| `hexagon` | between the slanted ends: W = w + 2d | top and bottom flats; left and right points, one each |
| `queue` | a cylinder on its side | top and bottom; left and right middle, one each |
| `person` | a head circle over a domed body; text in the body | body sides and bottom; the crown, one |
| `cloud` | the middle half of its height; circular arcs on a flat foot, 1.7 to 2.6 times as wide as high, never stretched | the middle of each side, one each |

**Lines attach only where the outline meets the box's rectangle**: along a flat part of a side,
or at the one point where a curve or corner touches it. So a route ends on the rectangle, as it
does today, and is then on the outline. A side that offers one point takes one line; two that
want it share a `trunk`, take another side, or the figure is refused with a new diagnostic that
says so.

**Built so far** (#92): `cylinder`, `document`, `hexagon` and `queue`, whose insets do not
depend on the text, so they needed nothing from layout. A shape is a kit box style with
`shape = "..."` and padding the kit reader holds to at least the outline's room; `shape` on a box
takes that style, so it excludes `style` and is not for containers. Layout sizes and routes the
rectangle; the engine then draws the outline in its place and refuses, as G017, a line that ends
where the outline is not, so such a figure is never `ok` (and the port at the middle of a side is offered as a tried fix). A document takes no line at its foot
for now. Layout keeps lines to the outline: it spreads ports only along the stretch a side
offers, gives a side with one point one line (more by `trunk`), sends the others to another side,
and reports G017 itself where none is left; the engine's check stays as the backstop (an author's
port can still miss). The text-sized shapes (#124) followed: layout sizes a box by its outline, grows the free side of one
with a fixed side (G010 where both are fixed and too small), keeps a circle as wide as high, leaves
the other boxes of a row with a diamond, oval, circle or person at their own height, and seats a
person by its body: the middle of the body stands on the middle of its row, the head above, and
the row takes that room above and below, so that a line from the person runs level and nothing
leaves its cell. Diamonds, and ovals, alone in cells of one column take one height, the
lowest of theirs, and grow wider instead, by at most a quarter over the widest (#264).

Outlines are generated by Tympan from the box's size, not read from kit SVG: text area and ports
depend on the size. The outline is drawn inset by half the border with round joins, so its ink
stays inside the rectangle.

### End labels

`from_label`, `to_label`: a short text in the `edge` role beside the line, next to its end. It is
an ordinary label item (`edge[3].from_label`, `edge[3].to_label`), so it is checked against
every box, label and line like the label in the middle. Layout places it as near its end as is
clear, on the leg at that end or the next, and widens the gap a box faces where that leg is too
short for it. `label_at` and `label_offset` do not move it.

### What charts take from the kit

Recorded here so that hues are chosen once; a chart's design is its own RFC.

- **Series hues, in this order:** `blue`, `red`, `cyan`, `orange`, `jade`, `iris`, `pink`,
  `green`, then repeat with another line style. Neighbours in the order are at least 12 apart
  under each dichromacy and 19 in normal vision, in both themes, with iris and blue as moved
  apart (with the older two the floor is still met by every neighbour pair, since those two are
  not neighbours). `slate` is for what is not a series.
- **Ordered series:** one hue, from its `fill` to its `text`, through its `line`.
- **Grid, axis, band:** the grid is the `panel` line, the axis `muted`, a band the hue's `fill`.
- **Numbers that line up:** a text role with `features = ["tnum"]`, which a kit can state today.

The chart work adds the keys a kit needs for these when there is something to read them.

## Proof obligations

**None new: the kernel and its theorems are unchanged.** What a report's `ok` then means for a
shaped box:

| Claim | How it is held |
|---|---|
| Nothing else enters a shape's rectangle; shapes keep clearance, stay in their parent and on the canvas | the proved kernel, on the bounding rectangle |
| Text ink is inside its slot, and the slot meets no other slot or foreign box; no line meets a text slot | the proved kernel, with the shape's text area as the slot |
| Text never touches the outline | **tested, not proved**: the text area is inside the outline by construction; a test sweeps sizes, with exact integer arithmetic for the straight-edged shapes |
| A line ends on the outline | **tested, not proved**: the kernel checks it ends on the rectangle's side; that the end is within a span where the outline lies on that side is layout's duty, tested for every shape, and checked again by the pixel audit |
| The outline's ink is inside the rectangle | the pixel audit, as for every item |

Two limits are stated, not hidden. At a pointed vertex a headless line touches with its middle
only; its two corners stop short by up to half the line times the outline's slope (2 units at a
diamond's left or right point). An arrowhead's tip is a point and touches exactly. And the check
is conservative: a line that would pass through the empty corner beside a diamond is refused.

Dashed lines and heads change paint inside items already checked: a segment's rectangle covers
the whole leg, gaps included, and a mark's covers the head.

## Design and boundaries

- `tympan-source`: `shape`, `from_head`, `to_head`, `from_label`, `to_label`, each a closed list
  of names with "did you mean" for the others.
- `tympan-model`: the head and shape enums, the dash of an edge style, the drawn form of heads
  and dashes, and the geometry that export, layout and snapping must share (dash placement, head
  outlines, shape outlines), so there is one definition of each.
- `tympan-kit`: `dash` on an edge style; the three styles and four hues in the built-in kit.
- `tympan-layout`: the slot and port spans of each shape; the second mark for `from_head`; end
  labels. No search over shapes.
- `tympan-export`: draws them; `tympan-kernel`: nothing.

**Snapping.** A shape's rectangle is snapped as a box's is, and the outline is generated again
from the snapped rectangle, so flat sides land on whole pixels and only slants and curves are
antialiased; the slot snaps as labels do now, and the snapped scene is checked again. Dash ends
are snapped along the leg, each dash and gap at least one pixel. A head's tip and base snap as
the triangle's do, and the head is drawn from them.

**GIF.** Tracing already clips the finished line, so dashes appear one by one; the heads of an edge, at either end, appear when its trace arrives. Shapes do not move.

## Compatibility and reversibility

Existing figures keep their geometry; those in iris or blue change shade. Adding to the kit changes its digest, and with it the
digest recorded in committed images and the prefix of the ids in SVG files, so `md check` asks
for those to be rendered again. The new keys are optional. The names are part of the source
format, which changes only as decision P18 allows and freezes at 1.0.

## Alternatives

- **Teach the kernel outlines.** It could then prove the two tested claims, at the price of
  curves in integer proofs. The containment of a rectangle in a convex polygon is within reach
  and can be added later without changing a source file.
- **Ports anywhere on an outline**, the kernel accepting an end inside the rectangle. Rejected
  for now: it weakens route soundness (G006, G009) for a gain only slanted sides need.
- **Shapes as kit SVG.** A fixed drawing cannot say where text may go at every size.
- **D2's `source-arrowhead` tables.** Longer to write than two keys, and unlike `from_port`.

## What is left out, and why

- `parallelogram` and D2's `step` and `callout`: their sides never meet the rectangle's in the
  middle, so left and right lines need a port inset in the kernel. That amendment is the way in.
- `square` (a `rectangle` with `width` and `height`), `page`, `package`, `stored_data`, `image`,
  `code`, `class`, `sql_table`: rare, or their own feature (tables and classes need rows).
- Dashed box borders: worth having as a box style; not needed by this issue.
- Any colour in a figure: figures name kit roles (P7); a kit can add hues.
- Head sizes per edge, double lines, animated dashes, curved lines.

## Evidence and rollout

1. Hues, with contrast and distinctness tests and `examples/vocabulary/hues*.toml`.
2. Line styles and heads: fixtures in both themes, the audit taught dashes and heads.
3. Shapes, with the layout work: the slot and port tests above first.
4. End labels, with layout.

## Unresolved questions

None that blocks acceptance.

## Decision log

- 2026-12-23: Accepted under the owner's delegation (#86): the four hues, the names of styles,
  heads and shapes, one head box per style, ports only where the outline meets the rectangle, and
  the kernel left as it is. Open to the owner's revision.
- 2026-12-23: Iris and blue moved apart, the smallest change found that reaches 15 and 8. The
  owner sees the gallery before and after before it is merged.
- 2026-12-24: Implementation complete: hues, line styles, heads, shapes and end labels are on
  `main` (#86, #92, #124, #274). A parallelogram is #233.
- 2026-12-24: `cf-one` and `cf-many` have a ring and are longer for it (#88).
