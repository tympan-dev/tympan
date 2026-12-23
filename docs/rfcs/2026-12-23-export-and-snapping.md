---
rfc: "2026-12-23-export-and-snapping"
title: "Export: SVG, PNG and pixel snapping"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-23
updated: 2026-12-23
issue: https://github.com/tympan-dev/tympan/issues/5
milestone: "0.1.0"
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
  light text on a dark ground has its coverage raised so that it looks as heavy as dark on light.
  Glyphs are not hinted.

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
- **Text is moved, never distorted.** A text block's baseline and left edge are snapped as a
  whole; glyphs keep their measured positions relative to each other. Glyph edges are
  antialiased, as they should be.
- **Nothing moves more than half a device pixel.**

These are kernel theorems (T5). The default `.svg` is unsnapped, since it has no single size;
`--snap-width` writes an SVG snapped for one stated width.

Two text blocks' baselines are rounded one by one, so ink can meet where it did not. The snapped
scene sees that: it is G005 and so X002, as is a gap between two lines that snapping closes. A
size where a side has no pixels or an arrowhead is a tick is X002 too. Every X002 names a width that
was tried and passes: the next one up, else the next one down, a multiple of the scale. No
minimum text size is set here.

### Light and dark

`--theme` selects a kit theme. `tympan render --themes light,dark -o f.svg` writes `f.light.svg`
and `f.dark.svg`, for use with `<picture>` and `prefers-color-scheme`.

### Markdown (0.2.0)

Markdown hosts render only what they build in; a new fenced language will never be drawn. So a
figure is embedded the only way that works everywhere: as a committed image next to its source.

```console
$ tympan md render README.md     # renders every figure the file references and writes the images
$ tympan md check README.md      # exit 1 if any image is missing or older than its source and kit
```

Staleness is decided by content, not time: the image records a digest of its source, kit and
options, and `md check` compares it.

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
- Whether the report's `artifacts` names a GIF: its `format` is `svg` or `png` today.

## Decision log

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
