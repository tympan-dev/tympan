---
rfc: "2026-12-23-export-and-snapping"
title: "Export: SVG, PNG and pixel snapping"
status: accepted
implementation: complete
authors:
  - claude
created: 2026-12-23
updated: 2026-12-28
issue: https://github.com/tympan-dev/tympan/issues/5
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Export: SVG, PNG and pixel snapping

## Summary and motivation

A figure that is correct in scene units can still look soft: a 1.5-unit rule shown at 0.6 scale
covers a fraction of two pixel rows and turns grey. Tympan knows the size a figure is exported
at, so it can put every rule on whole device pixels for that size. This RFC defines the two
first outputs, SVG and PNG, the snapping pass between the drawing and a raster, and how figures
reach Markdown.

Not in this RFC: PDF, Display P3.

## Observable behaviour

```console
$ tympan render f.toml -o f.svg                      # resolution-independent SVG
$ tympan render f.toml -o f.png --width 830          # snapped for exactly 830 device pixels
$ tympan render f.toml -o f.png --width 830 --scale 2   # 1660 pixels, snapped at 2x
$ tympan render f.toml -o f.svg --snap-width 830     # an SVG whose rules are crisp at 830 px
$ tympan render f.toml -o f.svg --theme dark
$ tympan render f.toml -o f.gif --width 830          # the edges traced in their stated order
```

### SVG

- **Text is outlined by default** (D5): glyphs are paths, so the figure looks the same in every
  viewer with no font loading. Each distinct glyph is defined once in `<defs>` and placed with
  `<use>`.
- `--selectable-text` instead writes real `<text>` with an embedded subset of the font and an
  explicit position for every glyph, so selection and search work and the positions are still
  the measured ones.
- The root has `role="img"`, a `<title>` from the figure's title and a `<desc>` from its `alt`.
- Every `id` in the file carries a prefix derived from the figure's content, so two figures
  inlined in one page cannot take each other's gradients.
- Coordinates are printed as exact decimals of scene units with trailing zeros removed. No float
  formatting is involved, so the bytes are the same on every platform.
- No scripts, external references, embedded rasters or fonts loaded from elsewhere.

### PNG

- The output width in device pixels is `width * scale`, at most 16,384 per side and 64 million
  pixels in all. Height follows from the canvas.
- Before rasterising, the drawing is **snapped for that exact size** (below), and the snapped
  scene is checked again. A finding that appears only after snapping is reported as an `X`
  diagnostic naming the size.
- Without `--width` the PNG is one device pixel to a scene unit.
- Rasterising uses `zeno` for exact-area coverage and the `png` crate for the file. PNGs are
  8-bit RGB, sRGB, with an `sRGB` chunk. Antialiasing is greyscale, composited on the sRGB values;
  text that is lighter than its ground is mixed as light, by the size of its type
  ([type RFC, "Light text"](2026-12-23-type-on-the-grid.md#light-text)). The heights letters
  share are fitted to pixel edges, as under Snapping; glyphs are not hinted otherwise.
- A PNG states its density in a `pHYs` chunk, in pixels to a metre, so that a program which
  places an image by its density (Typst, LaTeX, a word processor) shows it at the size of the
  figure whatever its scale: one unit of the figure to a CSS pixel, 96 to the inch, so 3780 at
  one pixel to a unit and 7559 at two. A figure with `[figure.target]` states the density that
  shows it `width_mm` wide. Browsers ignore the chunk. A GIF has no such field.

### GIF

An animation of the order of a figure's edges. The source says nothing new: **the order is that
of the `[[edge]]` tables.**

- The first frame is the whole figure, snapped and checked as for PNG, so a viewer that shows
  only one frame shows the figure. It stays for 2 s.
- Then each edge in turn: the other edges and their labels are faded towards the background, and
  this edge's line is traced from its start to its end, where its arrowhead appears. It stays for
  0.7 s. The animation loops.
- Frames change paint only. Nothing moves and no pixel is painted that the still does not paint,
  so the check of the still covers every frame.
- One palette of at most 255 colours, and no dithering. The figure's own colours and their faded
  forms are exact; the rest of the palette is chosen from the antialiasing blends. A frame holds
  only the rectangle that changed.
- All frames together are at most 512 million pixels; past that is X001.
- `--width` and `--scale` as for PNG. Bytes are promised stable on Linux x86_64 only.

Steps that reveal boxes, edges drawn together, chosen timing and highlighting need keys in the
source; none is added until a figure needs one.

### Snapping

At an export of `P` device pixels across a canvas `W` sub-units wide, the kernel maps each
coordinate `c` to the device pixel `round(c * P / W)`, in integers, ties upward.

- **Rules land on pixels.** Both edges of a box border, a route segment or a container line are
  snapped, so a rule covers whole pixels and has one solid colour across its width.
- **Widths survive.** A stroke's width is snapped to a whole number of pixels, at least one.
- **Joined things stay joined.** Equal coordinates snap equally, so a route still meets its port
  and corners still close. Order is preserved, so things that did not overlap still do not.
- **Text is moved, and only its heights are fitted.** A text block's baseline and left edge are
  snapped as a whole; glyphs keep their measured positions relative to each other. The top of
  the lowercase and the top of the capitals go to the nearest pixel edge
  ([type RFC, "Fitted heights"](2026-12-23-type-on-the-grid.md#fitted-heights)), and the ink of
  the fitted letters is what the snapped scene holds. Glyph edges are antialiased, as they
  should be.
- **Nothing moves more than half a device pixel.** The one exception is a line of a text block
  that the rounding would bring onto the line above: it goes further down by whole pixels, and
  the label's ink is checked where it then lies.

These are kernel theorems (T5). The default `.svg` is unsnapped, since it has no single size;
`--snap-width` writes an SVG snapped for one stated width.

Two text blocks' baselines are rounded one by one, so ink can meet where it did not. The snapped
scene sees that: it is G005 and so X002. On the grid one unit is one pixel, so the route rules
ask a whole pixel around every line and report a gap that snapping closes. Boxes and labels that
come to touch, which their rules allow once the clearance rounds to nothing, are compared with
the unsnapped scene and are X002 too. So is an arrowhead that comes to touch a bend or leg of its
own route. Two kinds of pair may not touch on the grid at all, whether or not they were apart
before: two texts, and a symbol and a caption of its box, a container's symbol as much as a
leaf's. So is a symbol that comes onto its box's border. A symbol is judged by what the snapped
drawing paints, strokes rounded to whole pixels, not by its rectangle scaled. Words, a symbol or
a box inside that rounding brings across the round corner of a box are X002 as well. A
size where a side has no pixels or an arrowhead is a tick is X002 too. Every X002 names a width that
was tried and passes: the next one up, else the next one down, a multiple of the scale. No
minimum text size is set here. A width asked
for that makes type small is still drawn; the report says so (W014, below).

### Type size at the size shown

The report's entry for a file whose size is in pixels (PNG, GIF, snapped SVG) says the smallest
type of each kind drawn (`type_px`: `title`, `heading`, `label`, `note`, `edge`, `chart`) and the
thinnest border and route (`border_px`, `route_px`), in device pixels. A line counts at the size it is set in: the
scripts, limits and fraction parts of math are not counted, being smaller by design and read with
their base. The rule is the same on paper: G011 against `min_pt`, and W005, count a line so too. When a width was asked for
(`--width`, `--snap-width`) and the smallest type, at that width before `--scale`, is under the
kit's `min_px`, W014 says so, with the widest canvas and the least width that would hold it. A
figure shown at its own size is not judged: its type is the size the kit drew it. Routes coming
down to the width of borders is said in the same warning and is not one of its own.

### Light and dark

`--theme` selects a kit theme. `tympan render f.toml -o f.svg --themes light,dark` writes
`f.light.svg` and `f.dark.svg`, for use with `<picture>` and `prefers-color-scheme`. Both pass or
neither is written. Plain SVGs and PNGs carry the digest described below, so they are the same bytes
that `md render` writes; snapped SVGs and GIFs take the same names and carry no digest. The one report is
that of the first theme that fails, else of the first, with every warning the others have and the
first lacks, so that what one theme hides is said whichever order the themes are written in.

### Without the paper

`tympan render f.toml -o f.png --transparent` leaves the paper out, for a picture that is set on
a ground that is not Tympan's: a slide, a page with its own colour. Added 2026-12-25 from the
first report of real use, whose author had made a kit with the slide's own black as its paper to
hide the edge of the picture.

- **SVG**: no background rectangle. **PNG**: 8-bit RGBA; a pixel that nothing paints has alpha
  0, and the soft edge of ink that stands on the paper carries its coverage as alpha.
- **Only the paper of the canvas is left out.** Whatever else is painted in the paper's colour is
  painted as before: the rows of a table, words on a solid bar, a symbol's `var(--paper)`.
- **Paper that only parts things cuts them out instead.** The paper round a point of a scatter
  chart, beside a level over a stack, and where a sequence's arrow passes an activation bar is
  there to part what is under it from what comes after, and would be a patch on any other ground; so
  what is under it is taken away, and the ground shows there. A chart in a diagram stands on a
  panel, so its paper is the panel's and is painted (#529). The drawing says of each entry whether it parts (`Op::parts`). A PNG lowers the
  alpha; an SVG draws what is parted through a `<mask>`, which only a figure with such paint has.
- **The figure is still drawn for its theme.** Colours and contrast are those measured against
  the theme's `paper`, so the picture is right on a ground like that paper and nothing is claimed
  for another. The report says so: the artifact's entry has `"paper": "none"` beside the theme's
  paper colour (`"theme_paper"`), for a gate to compare with the ground it knows.
- **Type that stands on the paper** is mixed with the ground by the viewer, not by Tympan. In a
  PNG, type lighter than its theme's paper has the alpha with which a viewer gets on that paper
  what the opaque PNG has, so that it keeps its weight (the decision log on light text on a dark
  ground, #187); its plain coverage would make it thin. In an SVG the weight of type is the
  viewer's, with the paper and without. Type on a box's fill is mixed as before.
- **Everything else is unchanged**: the layout, the check, snapping, `--themes`, the digest. Laid
  over its theme's paper, the PNG is the opaque one: over the committed figures no channel differs
  by more than 3 of 255 in the light theme, which is rounding, and 12 in the dark, in the soft
  edges of type, where one alpha serves three channels. The audit holds both.
- **GIF**: `--transparent` with a `.gif` is S019. A GIF pixel is opaque or clear, so every soft
  edge would be fringed in one colour.
- It is an option of `render`, like `--width`, and not a key of a figure or a kit: where a
  picture is shown is not part of what it says, and a kit's `paper` is what its colours are
  measured against. `md render` does not take it; its pictures are for pages whose two grounds
  the theme pair already serves.

### Markdown (0.2.0)

Markdown hosts render only what they build in; a new fenced language will never be drawn. So a
figure is embedded the only way that works everywhere: as a committed image next to its source.

```console
$ tympan md render README.md     # writes the images and the markup of every figure the file names
$ tympan md check README.md      # exit 1 if any image or markup is missing or out of date
```

Both take any number of files and print one JSON report.

#### Naming a figure

The author writes one line, an HTML comment naming the source relative to the Markdown file:

```markdown
<!-- tympan: figures/orders.toml -->
```

`md render` writes the rest, up to a closing marker:

```html
<!-- tympan: figures/orders.toml -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="figures/orders.dark.svg">
  <img alt="Orders are taken in, sorted and shipped." src="figures/orders.light.svg">
</picture>

<!-- /tympan -->
```

- The images are `<stem>.light.svg` and `<stem>.dark.svg` beside the source. `alt` is the
  figure's `alt`, else its `title`; a figure with neither is refused.
- `format=png width=PX` (and `scale=N`, default 1) after the path embeds PNGs of that size,
  snapped as `render` snaps them, with `width="PX"` on the `<img>`. `scale=1,1.5,2` writes an image
  at each, `<stem>@1.5x.<theme>.png` past the first, and names them in `srcset` (#488). SVG is the default. GIFs are
  not embedded.
- `kit=DIR` after the path draws with the kit in `DIR`, relative to the Markdown file. It is
  written in the marker, not given on the command line, so that `md check` needs no flags and
  cannot disagree with `md render`.
- The blank line before the closing marker ends the HTML block, so that the text after it is
  still Markdown.

#### What is read

- A marker is a line of its own, indented at most three spaces. Fenced and indented code, inline
  code and other HTML comments are skipped, so a document can show the syntax.
- Anything that looks like a marker and cannot be used is an error (M001), never silently
  skipped: a misspelling, a marker inside a sentence or a block quote, a closing marker with no
  opening one, an opening marker with an image after it and no closing one.
- A source must be a relative path to a `.toml` file inside the repository of the Markdown file
  (the nearest directory above it that holds `.git`), else inside the file's own directory tree,
  after symbolic links are followed. Anything else is refused (M002).

#### What is written

- Only the text between a marker and its closing marker changes, with the line ending of the
  marker's line. Rendering twice writes nothing the second time.
- Text between the markers that is not image markup of this form, and an image file that carries
  no Tympan digest, are never overwritten (M003).
- A figure that fails leaves its images and markup as they were; the other figures are written.

#### Staleness

Each image carries, in a `<metadata>` element (a `tEXt` chunk in a PNG), a digest of the
figure's source, the kit's digest, the theme, the kind and size of image and Tympan's version. No timestamps. `md check`
recomputes it; an image whose digest matches but whose bytes differ from a fresh rendering, line
endings apart, is stale too. A missing or stale image or markup is X003, and its message names the
command that repairs it. `md check` also runs the checker, so a figure that no longer passes is
reported with its diagnostics, the Markdown file and the line of the marker.

The digest is FNV-1a, 128 bits: it detects change, and is no defence against a forged image.

#### The report

`tympan.md-report/v1` (`schema/md-report-v1.json`): `ok`, `counts`, and for each file its own
`diagnostics` (M001 to M003 and X003) and its `figures`, each with its `line`, `source`, the
state of its `markup` and `images`, and the figure's whole `tympan.report/v1`. Exit status is as
for one figure: 0, 1 (findings, staleness included) or 2 (an input that could not be used).

## Proof obligations

Snapping is kernel code: `snap_monotone`, `snap_near`, `snap_on_grid`, `snap_width_positive`
(T5 in the [kernel RFC](2026-12-23-kernel-and-checker.md)), scheduled for 0.2.0. Decimal printing
(`decimal_roundtrip`, T7) is a later candidate. The SVG writer and the rasteriser are tested with
byte-stable goldens and pixel assertions: for chosen rules in chosen figures, at 1x, 2x, 0.5x and
1.25x, the pixel columns across the rule are one solid colour with no partial coverage.

## Design and boundaries

- `tympan-export` takes a `Drawing` (from `tympan-model`) and returns bytes. It does no I/O.
- The `Drawing` is a display list in sub-units: rectangles with corner radii, orthogonal routes
  with a corner radius, glyph runs (font, glyph ids, positions in font units, size), symbol
  instances and paints. Each entry carries the id of the item it draws.
- For PNG, the exporter builds a snapped drawing in device pixels and paints it, one device
  pixel to 1024 sub-units. Floating point starts here, at the rasteriser.
- A snapped symbol moves as a block: its origin is on a whole pixel, its shapes are scaled
  exactly and its stroke widths are whole pixels.
- PNG bytes are promised stable on Linux x86_64 only.

## Compatibility and reversibility

Output bytes are part of what a figure's users commit. A change that alters them is called out
in the changelog. The digest recorded for staleness checks includes Tympan's version.

## Alternatives

- **Faithful antialiasing only.** Simpler, and what every competitor does. It is the reason
  their rules look soft at README sizes.
- **Snapping in the viewer** (`shape-rendering: crispEdges`). Viewer-dependent, affects curves,
  and cannot keep widths consistent.
- **Embedded fonts by default.** Smaller files, but outlines are the only form that every viewer,
  including an `<img>` under a strict content policy, draws identically.

## Evidence and rollout

SVG first (thin slice), then PNG with snapping, then theme pairs. Evidence: goldens, the pixel
assertions above, and the pixel audit that ties the drawing to the checked scene.

## Unresolved questions

- Whether the default PNG width should come from `[figure.target]` when it is declared.

## Decision log

- 2026-12-23: The heights letters share are fitted to the grid, in the default SVG for the
  figure's own size and in every snapped output for its size, as the type RFC says (#189).
  Accepted under the owner's delegation.
- 2026-12-23: A PNG states its density (`pHYs`), and light text on dark is mixed as the type RFC
  says: as light from 14 pixels of type up, with the raised coverage kept for 9 pixels and under
  (#193, #187). Accepted under the owner's delegation.

- 2026-12-23: SVG text is outlined by default; selectable text is an option. Accepted by the
  owner (D5).
- 2026-12-23: SVG and PNG first, Markdown embedding through committed images plus a staleness
  check, GIF next; pixel snapping per export size. Wanted by the owner in discussion.
- 2026-12-23: The snapping rules, the output limits, id prefixing, glyph reuse, content-digest
  staleness and theme pairs were accepted under the owner's delegation, 2026-12-23. Open to the
  owner's revision.
- 2026-12-23: `zeno` and `png` rasterise, instead of resvg and tiny-skia. resvg takes its tree
  from SVG text, which would put a parser and float formatting between the snapped drawing and
  the pixels; `zeno` computes exact coverage where tiny-skia supersamples. Both are MIT or
  Apache-2.0. Accepted under the owner's delegation, 2026-12-23.
- 2026-12-23: GIF traces the edges in their stated order over the checked still, with no new
  source keys; the `gif` crate (MIT or Apache-2.0) encodes, and the palette is Tympan's own.
  Accepted under the owner's delegation, 2026-12-23. Open to the owner's revision.
- 2026-12-23: A Markdown file names a figure with an HTML comment marker, and `md render` owns
  the image markup up to a closing marker. A sibling-file convention (`![](f.svg)` beside
  `f.toml`) was refused: nothing tells an image Tympan should keep fresh from any other, a
  forgotten image line cannot be detected, and the author writes the theme pair by hand. A figure
  inline in a comment or `<details>` was refused: `-->` in a label ends a comment, `<details>`
  shows the source on GitHub, and `tympan check` and editors want a `.toml` file. The marker is
  invisible on GitHub, names exactly one file, and leaves the source a checkable file of its own.
  Accepted under the owner's delegation, 2026-12-23 (#37).
- 2026-12-25: `--transparent` leaves the paper out of an SVG or a PNG, and is refused for a GIF.
  The figure is drawn and measured for its theme as before, and the report says that the paper
  was left out. Asked for by the first report of real use of 0.2.0. Accepted under the owner's
  delegation, 2026-12-25.
- 2026-12-25: With `--transparent`, paper that only parts things cuts out what is under it, and
  light type in a PNG has the alpha that keeps its weight on the theme's paper. Painted, the first
  showed as white rings on any other ground; with plain coverage, dark-theme type was up to 64 of
  255 from the opaque picture and visibly thinner (#320). Accepted under the owner's delegation,
  2026-12-25.
