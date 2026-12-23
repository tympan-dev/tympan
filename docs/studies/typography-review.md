# Typography and rendering: a review

2026-12-23, on `main` at ade86f2 and again at 70a8825; the order of work was checked against
55e291b, after math in labels, `[colors]` and the chart bands had landed. The question: Tympan exists for crisp
figures, so where is a figure not yet as crisp, as well set and as well aligned as it could be,
and what do TeX, TikZ, Typst, D2 and the rasterisers teach about it?

The answer in one paragraph. **The drawing of lines is already right and should not change**:
every rule, dash, arrowhead and corner lands on whole pixels at every size tried. **Text is the
soft part.** It is painted as unfitted outlines, so the tops of its letters fall between pixel
rows; light text on dark is thinner than dark on light; and a few things that a compositor would
set are still typed (quotes, the place of a baseline). Seven issues and one RFC follow from it,
in the milestone [Crisp type](https://github.com/tympan-dev/tympan/milestone/8). None adds a key
to a figure.

What is measured is marked **measured**; what is taste is marked **judgement**.

## How it was done

- Every figure of `gallery/tympan/`, `gallery/showcase/` and `examples/` was drawn as SVG and as
  PNG at its own size, at twice it and 830 pixels wide, light and dark; two as GIF; one at seven
  widths from 0.5x to 2x. Crops were enlarged without smoothing until pixels showed.
- The plain SVG was drawn by a browser (headless Chromium) at 1x and 2x and compared with the PNG.
- Positions came from `tympan check --geometry`; font facts from the font files (fontTools).
- Four small measures: the ink of each pixel row of a label (how sharp its lines are); the sum
  of a label's coverage taken as light (how heavy it is); the longest run of a colour across a
  line (how wide a rule is); and how far apart letters stay, which is the contrast between the
  columns of a label that hold stems and those that hold the gaps, each pixel placed between
  ground and text colour by its lightness and averaged down the rows of the lowercase (the 90th
  and 10th percentiles of the columns, their difference over the higher: 1 is clean gaps, 0 a
  bar).
- The top three changes were prototyped on the branch `proto/typography`, behind environment
  switches, to see them. They are not to land as they are.

## What is already excellent, and must not change

- **Rules.** Borders are one colour across their width at every size. Routes, the pieces of a
  dash, dots, arrowheads and bends are on whole pixels at 1x, 1.5x and 2x; a dash is carried
  round a bend as one piece. Nothing to file. (measured)

  ![dashed and dotted lines at 1x, enlarged five times](typography/lines-1x.png)

- **Shared baselines.** A line stands by its style, not by its words, so `x`, `Hjg` and a label
  with an accent share one baseline across a row. (measured, by construction)
- **Centring.** Over 55 plain boxes the capitals sit 0.47 units above the middle (0.31 to 0.73),
  and left and right ink gaps differ by 0.08 units on average. An edge label is centred on its
  leg within half a unit (one measured). Symbols sit on the middle of the capitals (by eye).
- **PNG and browser agree.** Dark text on light in our PNG has the weight a browser gives the
  SVG, within 0.5%. (measured)
- **GIF colour.** The first frame differs from the PNG in 2.4% of pixels, by at most 13 of 255
  in a channel, with no dithering. (measured)
- **The system of the kit.** Three steps of type, a border of 1 and a route of 2, a route's
  corner equal to a box's, small tracked capitals for containers, kerning and case-sensitive
  forms on: it reads as designed and not as generated. (judgement)
- **Air.** The gap between an edge label and its line (9.8 units from baseline to line) is
  generous beside TikZ's third of an em. It is what gives figures 05 and 10 their calm. Leave
  it. (judgement, and the owner's)

## Findings, by what a reader would see

### 1. The tops of letters fall between pixel rows

Text is drawn as outlines with no fitting (`png.rs`: "Glyphs are not hinted"). The baseline is
snapped; the top of the lowercase and of the capitals land where the size puts them: 8.56 and
11.9 pixels at 17, 7.18 and 9.8 at 14. (measured)

| Label | Size | Ink of the row at the top of the lowercase, of the row under it | Fitted |
|---|---|---|---|
| "Kiosk", 1x | 17 px | 14.5 of 22.8 (64%) | 19.8 (87%) |
| "tickets", figure shown 830 wide | 8.9 px | 10.8 | 15.6, a full row |

Now, and with the three lines of each cut put on pixel edges, at 830 wide (enlarged three times):

![now and fitted at 830 wide](typography/fit-830-light.png)

At the figure's own size the gain is smaller and still visible; at 2x smaller again:

![now and fitted at 1x](typography/fit-1x-light.png)
![now and fitted at 2x](typography/fit-2x-light.png)

The same can be done for the plain SVG at the figure's own size. A browser at 1x then draws the
row at the top of the lowercase with 19.5 of ink, not 17.2, and the baseline row with 19.9, not
16.9:

![a browser on the plain and on the fitted SVG, 1x](typography/svg-browser-1x.png)
![the same at 2x](typography/svg-browser-2x.png)

This is what FreeType calls light hinting: fit in the vertical only, and leave spacing alone.
Two choices were tried both ways. Rounding the lowercase to the nearest pixel read better than
rounding it down to spare the ascenders. And a letter should take only the lines it reaches:
capitals and figures have nothing on the line of the lowercase, so they are fitted to the
baseline and the capitals' line alone, which keeps their diagonals straight. Small tracked
capitals gain as much as lowercase does (measured: the top of `SCHOOL OFFICE` at 12 px goes
from two faint rows, 18.4 and 49.1 of ink, to one of 46.0). Now and fitted, shown 830 wide and
at its own size, enlarged six times:

![small capitals now and fitted](typography/capitals.png)

Whole baselines alone do not do this for the SVG: in a browser at 1x they sharpen the baseline
row (16.9 to 20.7) and soften the row at the top of the lowercase (17.2 to 13.5), since the
lowercase is 8.56 units high wherever it stands. (measured)

Fitting moves ink by up to half a pixel, so the rectangle the checker judges has to be the
fitted one. The RFC says how: one integer function for the outline and for the rectangle,
proved never to reverse two heights, rounded outward and checked again. The prototype does not
do that yet; the pixel audit passes on it only because the audit allows a pixel. A formula's
glyphs are not fitted: their places come from the math font's constants. Issue #189, RFC #186.

### 2. Light text on dark is thin, and how much to mend it depends on its size

The same label carries less light in the dark theme. Text can be mixed with its ground on the
sRGB values, as a browser does, or as light, where it covers exactly what its outline covers;
the strength is the share of the second. Today's exporter raises the coverage of light text by
a constant that comes to a strength of a half. (measured)

| Strength | "hours", 14 px medium: light carried | "Staff list", 17 px semibold | Letters apart at 8.9 px (shown 830 wide) | at 14 px | at 28 px (2x) |
|---|---|---|---|---|---|
| The light theme, for comparison | 131.2 | 351.2 | 0.72 | 0.76 | 0.79 |
| 0: as a browser mixes (Chromium on the dark SVG: 84.0 and 268.5) | 88.3, 33% less | 269.2, 23% less | 0.70 | 0.79 | 0.79 |
| a half: today | 97.6, 26% less | 288.9, 18% less | 0.67 | 0.79 | 0.79 |
| three quarters | 105.6, 20% less | 299.5, 15% less | 0.65 | 0.79 | 0.78 |
| 1: as light | 112.7, 14% less | 311.1, 11% less | 0.63 | 0.78 | 0.77 |
| **by size**: 1 from 14 px up, a half at 9 px and under | 112.7 | 311.1 | 0.67 | 0.78 | 0.77 |

Whole strips of the ferry figure, not enlarged. In each, from the top: strength 0, today, by
size, 1. Shown 830 wide, where the edge labels are 8.9 px:

![strengths at 830 wide](typography/light-830.png)

At its own size:

![strengths at 1x](typography/light-1x.png)

At 2x:

![strengths at 2x](typography/light-2x.png)

At the sizes a figure is designed at, full strength gives a label its weight and its letters
stay as far apart. At 9 px the gaps between letters are under a pixel, full strength fills
them, and "vehicle sizes" reads as run together: there today's amount is the better one. So
the proposal is the last row. (judgement, on the measurements above; how heavy light text
should look beside dark text is partly taste, since light on dark spreads in the eye)

The SVG cannot follow: a browser mixes the edge of a path on the sRGB values, and nothing in
the file changes that. In the dark theme a 14 px label of the PNG will carry 34% more light
than Chromium gives the SVG (112.7 against 84.0), where today it is 16% more. Issue #187.

### 3. Typewriter marks

`Ship's log`, `Gardener's phone`, `yesterday's loaves`: the apostrophe is the straight ASCII
mark, in two gallery figures and a showcase figure. An agent will always type it. TeX and Typst
set the right mark without being asked. (measured that it is there; judgement that it matters,
but every compositor would agree)

![straight and curly marks, 2x](typography/quotes.png)

Issue #190, with the rule that fi and fl are not joined in a tracked role.

### 4. Where a line stands is right by luck, and off the grid

Labels are centred by their line box. With DM Sans that equals centring by the capitals within
half a unit, because the font has 292 units above its capitals and 310 below its baseline.
Another face in a kit would sit visibly high or low. Charts since #179 centre by the capitals;
that is the right rule for boxes too, and it is Typst's default and what CSS added
`text-box-trim` for. Baselines stand at fractions of a unit, which is what softens the baseline
of the plain SVG in a browser. And flush-left text starts at its side bearing, so a title's B
stands 1.2 units right of the boxes below it. (measured; small at 1x)

![the title against the container's edge](typography/title-edge.png)

Issue #188.

### 5. A reduced figure, and nobody says so

16 of 29 figures are wider than 830 units, so a README shows them reduced. At 830 the ferry
figure's edge labels are 8.9 px and its container headings 7.6 px, and the route is as thin as
the border (measured: 1 px both below 0.75x; 3 to 1 at 1.25x; 3 to 2 at 1.5x). The report says
`ok` and nothing else. An agent cannot see this. Issue #191: say the sizes, warn under a floor,
let a figure state its page width in pixels.

### 6. A 1 that stands apart

DM Sans has no tabular figures; the chart stage makes cells as wide as a 0 (679 units) and a 1
is 341, so an axis reads "1 1 5" and "1 2 0". Since #195 a number of four digits takes a comma,
which hides it at the thousands. (measured; an invented chart at 2x)

![axis numbers](typography/ticks.png)

Issue #192, which also moves the making of such figures to the text stage, for tables (#88).

### 7. A PNG does not say how dense it is

No `pHYs` chunk, so a 2x PNG is placed at twice its size by tools that read it. Not visible in
Markdown. Issue #193.

## Looked at and dropped

- **Dashes, dots, arrowheads, bends, nested radii**: clean; see above.
- **GIF colours**: within 13 of 255.
- **The minus sign in charts**: fixed by #179 while this was written.
- **Optical size by export size**: it would change advances, so a figure would be laid out
  differently at each size. The kit's fixed choice (opsz 14 for labels, 12 for notes) is right.
- **Fitting sideways, sub-pixel (LCD) antialiasing, stem darkening**: the first changes spacing,
  the second assumes a panel the image may never be shown on, the third is not needed once light
  text is mixed as light.
- **Other faces.** DM Sans and Space Grotesk pair well and the owner likes the look. DM Sans's
  gaps (no tabular figures, no Greek or Cyrillic) are met by #192 and #45.
- **A tighter label gap, round dots for dotted lines**: taste, and the present taste is liked.
- **Line weights below 0.75x**: keeping 2 to 1 there would set 2 px routes beside 9 px type.
  Reporting it (#191) is better than changing it.

## The giants: what they let an author control

The last column is the verdict: **automatic** (Tympan does it, no key), **kit** (stated once, in
the kit), **figure** (the author states it), **no**. An author is an agent, a figure states
content and arrangement, and a kit states the look, so automatic and right beats another knob.

### Type

| Control | Who offers it, as what | Tympan today | Verdict |
|---|---|---|---|
| Face, size, weight | Typst `text(font, size, weight)`; D2 `--font-regular` and three more, `font-size` 8 to 100, `bold`; Graphviz `fontname`, `fontsize`; Mermaid `fontFamily`, `fontSize` | Kit `[text.*]` roles; a figure names a role | **kit**, have |
| Optical size | OpenType `opsz` axis; CSS `font-optical-sizing`; TeX's design sizes | Kit `optical_size` | **kit**, have; not by export size |
| Tracking | Typst `tracking`; CSS `letter-spacing`; microtype letterspacing; OpenType `cpsp` | Kit `tracking` | **kit**, have; **automatic**: no optional ligatures when tracked (#190) |
| Kerning, ligatures, features | Typst `kerning`, `ligatures`, `features`, `stylistic-set`; HarfBuzz default features | Kit `features`; HarfBuzz's defaults are on | **kit**, have |
| Capitals | OpenType `case`; D2 `text-transform`; Typst `upper` | Kit `uppercase` with `case` | **kit**, have |
| Figures of one width | Typst `number-width: "tabular"`; CSS `font-variant-numeric: tabular-nums`; OpenType `tnum` | Made by the chart stage for one axis | **automatic** where numbers stack (#192) |
| Quotes and dashes | TeX's ligatures; Typst `smartquote`, on by default; none in D2, Graphviz, Mermaid | None | **automatic** (#190) |
| Leading | TeX `\baselineskip`; Typst `par(leading)`; CSS `line-height` | Kit `line_height` | **kit**, have |
| Line breaking | Knuth and Plass; Typst `par(justify, linebreaks)`; TikZ `text width`, `align`; Mermaid wraps | `\n` only | **automatic** balanced breaking to a width, never justified (#45) |
| Margin kerning, expansion | microtype protrusion and expansion; Typst `overhang`; CSS `hanging-punctuation` | None | **automatic** for flush-left ink (#188); expansion **no** (nothing is justified) |
| Fallback and scripts | Typst `fallback`, `lang`, `script` | T001, an error | later (#45) |
| Math | TeX; the OpenType MATH table; Typst native | Planned | #95 |
| Smallest type | Apple's guidelines name 11 pt on a phone and 10 pt on a desktop | `[figure.target]` for print, G011 | **figure** states the page, **kit** the floor (#191) |

### Alignment

| Control | Who offers it, as what | Tympan today | Verdict |
|---|---|---|---|
| The edges of a text box | Typst `top-edge: "cap-height"`, `bottom-edge: "baseline"` (defaults); CSS `text-box-trim`, `text-box-edge: cap alphabetic`; TikZ `text height`, `text depth`; TeX `\strut` | Line box in diagrams, capitals in charts | **automatic**: capitals to baseline everywhere (#188) |
| A baseline grid | TeX's `\baselineskip` | Baselines at fractions of a unit | **automatic**: whole units (#188) |
| Anchors and offsets | TikZ anchors (`north`, `base`, `mid`); Typst `place(alignment, dx, dy)`; Graphviz `labelloc`, `labeljust` | `align`, `offset`, `heading`, `label_at`, `label_offset` | **figure**, have |
| Distance of a label | TikZ `inner sep` (.3333em), `outer sep`; Graphviz `labeldistance` | Kit `label_gap`, `label_margin`, `padding` | **kit**, have |
| Measuring before placing | Typst `measure`; TeX boxes | The whole pipeline; `--geometry` reports it | have |

### Pixels

| Control | Who offers it, as what | Tympan today | Verdict |
|---|---|---|---|
| Fitting letters to pixels | FreeType `FT_LOAD_TARGET_LIGHT` (vertical only); Skia `SkFontHinting` | None | **automatic**, vertical only (#189) |
| Sub-pixel positions | Skia `setSubpixel`, `setBaselineSnap` | Fractional across, whole baseline | have; keep |
| Mixing and gamma | FreeType: "linear alpha blending and gamma correction", stem darkening; tiny-skia `Paint.colorspace` | sRGB mix, light text raised by a constant | **automatic**: light text as light (#187) |
| LCD antialiasing, emboldening | Skia `kSubpixelAntiAlias`, `setEmbolden` | None | **no** |
| Crisp edges | SVG `shape-rendering: crispEdges`; resvg `shape_rendering` | Snapping for the export size, checked again | have, and better |
| Stroke width, cap, join, dash | Typst `stroke(thickness, cap, join, dash, miter-limit)`; TikZ `line width`, `line cap`, `line join`, `dash pattern`, `dash phase`; SVG `stroke-*`; D2 `stroke-width` 0 to 15, `stroke-dash`; Graphviz `penwidth` | Kit `stroke`, `dash`; caps and joins fixed | **kit**, have; caps and joins **no** |
| Dashes that end well | TikZ `dash expand off` | Own dashing: a bend is one piece | have |
| Arrow tips | TikZ `arrows.meta` (`length`, `width`, `inset`, `round`); Graphviz `arrowsize`, `arrowhead`; D2 arrowhead shapes | Kit `head_length`, `head_width`; twelve heads by name | **kit** and **figure**, have |
| Corners | D2 `border-radius`; TikZ `rounded corners`; Typst `rect(radius)` | Kit `radius`, `corner` | **kit**, have |
| Density of a raster | PNG `pHYs`; D2 `--scale`; Graphviz `dpi` | `--scale`, not written into the file | **automatic** (#193) |
| Colour space | PNG `sRGB`, `iCCP`, `cICP` | `sRGB` chunk | have; Display P3 is #46 |
| Margins | D2 `--pad`; Graphviz `pad`, `margin` | Kit `[spacing]`, `padding` | **kit**, have |

So of everything the giants expose, Tympan lacks no control that should be a key. What it lacks
are things it should do by itself.

### Sources

- TeX: Knuth and Plass, *Breaking paragraphs into lines*, <https://doi.org/10.1002/spe.4380111102>;
  font parameters in <https://mirrors.ctan.org/systems/knuth/dist/tex/tex.web>; microtype,
  <https://ctan.org/pkg/microtype>, and Hàn Thế Thành's thesis,
  <https://tug.org/TUGboat/tb21-4/tb69thanh.pdf>.
- TikZ: <https://tikz.dev/tikz-shapes>, <https://tikz.dev/tikz-arrows>, <https://tikz.dev/tikz-actions>.
- Typst: <https://typst.app/docs/reference/text/text/>, <https://typst.app/docs/reference/text/smartquote/>,
  <https://typst.app/docs/reference/model/par/>, <https://typst.app/docs/reference/visualize/stroke/>,
  <https://typst.app/docs/reference/layout/measure/>, <https://typst.app/docs/reference/layout/place/>.
- D2: <https://d2lang.com/tour/style/>, <https://d2lang.com/tour/fonts/>, <https://d2lang.com/tour/man/>.
- Graphviz: <https://graphviz.org/doc/info/attrs.html>. Mermaid: <https://mermaid.js.org/config/theming.html>
  and its schema, <https://github.com/mermaid-js/mermaid/blob/develop/packages/core/schema/config.schema.yaml>.
- FreeType: <https://freetype.org/freetype2/docs/hinting/text-rendering-general.html>,
  <https://freetype.org/freetype2/docs/reference/ft2-glyph_retrieval.html>.
- Skia: <https://api.skia.org/classSkFont.html>. resvg and tiny-skia: <https://github.com/linebender/resvg>,
  <https://github.com/linebender/tiny-skia>. HarfBuzz: <https://harfbuzz.github.io/shaping-opentype-features.html>.
- OpenType: <https://learn.microsoft.com/en-us/typography/opentype/spec/os2>,
  <https://learn.microsoft.com/en-us/typography/opentype/spec/features_pt>,
  <https://learn.microsoft.com/en-us/typography/opentype/spec/features_ae>,
  <https://learn.microsoft.com/en-us/typography/opentype/spec/dvaraxistag_opsz>,
  <https://learn.microsoft.com/en-us/typography/opentype/spec/base>,
  <https://learn.microsoft.com/en-us/typography/opentype/spec/math>.
- CSS and SVG: <https://www.w3.org/TR/css-inline-3/>, <https://www.w3.org/TR/css-fonts-4/>,
  <https://www.w3.org/TR/css-text-3/>, <https://www.w3.org/TR/SVG2/painting.html>. PNG: <https://www.w3.org/TR/png-3/>.
- Practice: <https://practicaltypography.com/straight-and-curly-quotes.html>,
  <https://blog.datawrapper.de/fonts-for-data-visualization/>,
  <https://developer.apple.com/design/human-interface-guidelines/typography>.

## The fonts, for the record

| | DM Sans (labels, notes) | Space Grotesk (titles, headings) |
|---|---|---|
| Axes | `opsz` 9 to 40, `wght` 100 to 1000 | `wght` 300 to 700 |
| Ascender, descender, capitals (of 1000) | 992, 310, 700 | 984, 292, 700 |
| Flat top of the lowercase | 504 at opsz 14, 513 at opsz 12, at every weight | 493 to 496 by weight (OS/2 says 486) |
| Round overshoot | 12 | 14 |
| Figures | proportional only; a 0 is 679, a 1 is 341 | `tnum`, `lnum`, `onum`, `zero` |
| Ligatures | `liga`: fi, fl | `liga` |
| Lacks | Greek but π, Cyrillic, Vietnamese, thin and figure spaces, primes, a check mark | Greek but Δ, Ω and π, Cyrillic, a check mark |

## Work, in order

| Order | Issue | What | Size | Crates and files | Collides with |
|---|---|---|---|---|---|
| 1 | #190 | Quotes, apostrophes, ellipses | S | `tympan-text` (`lib.rs`, where a label is prepared for shaping); the six sources that hold an apostrophe draw differently | Nothing in flight. Inside a formula nothing is replaced. #192 after it |
| 2 | #187 | Light text by size | S | `tympan-export` (`png.rs`, the mixing of one pixel) | Nothing in flight. #189 touches the same file, after it |
| 3 | #193 | PNG density | S | `tympan-export` (`png.rs`, the writing of chunks) | Nothing in flight |
| 4 | #192 | Figures of one width | M | `tympan-chart` (`digits.rs`, `place.rs`), `tympan-text`, `tympan-model` (`text.rs`) | Chart work on `place.rs`, one at a time; after #190 |
| 5 | #188 | Whole baselines, capitals, flush ink | M | `tympan-layout` (`block.rs`, `labels.rs`), `tympan-chart` (`place.rs`), a shared helper in `tympan-model` | After the label work (PR #181, end labels #157, #124: `labels.rs`, `place.rs`). Not sized shapes, which touch `tympan-model/src/outline.rs` and the kit only |
| 6 | #189 | Fitted heights | L | `tympan-kernel` (new module `fit`, and `proofs/`), `tympan-model` (`text.rs`), `tympan-text`, `tympan-export` (`png.rs`, `svg.rs`, `snapdraw.rs`), `tests/audit` | After #188 and #187. One kernel change at a time: the stroke work (`scene.rs`, `stroke.rs`, `snap.rs`) and this one both remake `proofs/claims.json` |
| 7 | #191 | Type size at the size shown, a page width in pixels | M | `tympan-engine` (`pipeline.rs`, the report), `tympan-source`, the kernel's `print.rs`, the kit for the floor | Needs an amendment to the source RFC. A kernel change: one at a time with #189 |

All of them build on the contract that math in labels put on `main` (#194: a `Line` of `Part`s),
which changed most of the files above; none has to wait for it any more.
`[colors]` and sized shapes touch nothing else here.

**The release.** The 0.1.0 milestone is closed and unreleased, and nothing here should hold a
release. #190, #192 and #193 are small, need no RFC and could go into whichever release is cut
next; each changes committed renders (#190 six figures, #192 the charts' axes, #193 every PNG
by one chunk), so they are best landed together, with one remaking of the gallery. #187, #188
and #189 change every render: land them between two releases, not across one, and remake the
gallery once at the end.

The RFC (#186, [Type on the grid](../rfcs/2026-12-23-type-on-the-grid.md)) covers #187, #188 and
#189. It was accepted on 2026-12-23 with the three choices it proposes.

## Not checked

- No other rasteriser was run beside ours and Chromium's: resvg, Inkscape and FreeType itself
  were not installed. The comparison with FreeType's light hinting is by its documentation.
- macOS and Windows browsers, and high-density phone screens, were not looked at.
- The D2 and Typst baselines in `gallery/baseline/` were compared by eye only.
- The prototype fits in floating point and does not correct the snapped scene's ink. The export
  and engine tests pass with it except for golden bytes and stale committed renders, and the
  audit (`tests/audit`, 13 tests) passes; the audit allows a pixel, so that is not proof that
  fitted ink stays inside its checked rectangle, which is why the RFC states how it must.
- No figure with a formula was fitted: math in labels landed on `main` (#194) while this was
  written, and the prototypes are on the `main` before it. The rule for formulas is by
  reasoning about its contract, not by a render.
- An italic cut was not drawn: the built-in kit has none.
- The strength of light text was judged on one screen, by one reader, with one dark theme.
