# Tympan and Frisket: a critique of the look

31 December 2026. Tympan 0.12.1, Frisket 1.2.1, the built binaries. Contact sheet: [`index.html`](index.html)
(the same as one picture: [`contact-sheet.png`](contact-sheet.png)). Pictures and tables: [`evidence/`](evidence/).
Mocks and their kits: [`mocks/`](mocks/). All content is invented: a tool library that tries an earlier reminder.

## Summary and verdict

**The look of a Tympan figure is right. Keep it and refine it. Do not change direction.**
**The look of a page and of a slide is not yet the same system, and that is where the gain is.**

1. **Figures are at the bar.** A Tympan figure is cleaner than D2 and than Typst with Lilaq at their defaults,
   on the same content ([`evidence/references-same-content.png`](evidence/references-same-content.png)). Its
   PNG is fitted to whole pixels at 1x, 2x and 3x with no soft edge at all, and its lettering is as sharp as
   Chromium's or sharper ([`evidence/crispness.md`](evidence/crispness.md)). Inter is the right typeface for
   it: I drew the same figure in seven others and none is better at 12 to 14 pixels
   ([`evidence/typefaces-diagram-1x.png`](evidence/typefaces-diagram-1x.png)). The palette is close to the
   best that the rules allow ([`evidence/palette.md`](evidence/palette.md)). Text sits in its box within 0.2
   of a pixel of centre ([`evidence/spacing-and-sizes.md`](evidence/spacing-and-sizes.md)).
2. **A page and a slide are a second, weaker design.** Frisket draws a Tympan figure with its own drawing
   code, and loses the dash, the round bend and the gap at a crossing
   ([`evidence/frisket-figure-in-page-250dpi.png`](evidence/frisket-figure-in-page-250dpi.png)). It holds its
   own copy of the colours and judges contrast by a different rule. It scales a figure like a photograph, so
   a label is 7.7 pt beside 10.5 pt text on a page, and 4.5 pt on a slide
   ([`evidence/slide-from-afar.png`](evidence/slide-from-afar.png)). Body lines hold 89 to 93 characters.
   Inline math prints over the next word
   ([`evidence/frisket-inline-math-overprint.png`](evidence/frisket-inline-math-overprint.png)).
3. **The SVG is not as crisp as the PNG.** Connector lines are 1.5 units wide and centred on whole units, so
   in a browser they are soft at 1x and at 2x. A stroke of 1 unit centred on a half unit, or of 2 units
   centred on a whole unit, is crisp at 1x, 2x and 3x from one file. I measured both.
4. **The chrome is a little heavy at 1x.** At 1x a box border and a connector are both 2 pixels, which is
   heavier than the stem of the bold label inside the box (1.78 pixels). Lines between things weigh as much
   as the things.
5. **Small faults of detail** in charts: ticks at 2.5, 5.0, 7.5 for whole weeks; figures of one width in
   running words ("12 - hour"); a band that is a grey slab.

**Recommended: direction A, "Register"**: today's look with whole-pixel hairlines, a greyer neutral, type set
for the medium it lands in, and one renderer and one kit for figure, page and slide. Direction B
("Broadsheet", serif and warm paper) is the one to take if a signature for documents is wanted; it should be
a second kit, not the default. Direction C ("Plate") is not recommended.

What I could not verify is listed at the end. The largest: no human judged the mocks, and I made them.

## Terms

- **Unit**: Tympan's scene unit. One unit is one pixel when a figure is shown at its own width (1x).
- **1x, 2x**: device pixels for each unit. A laptop with a "Retina" screen is 2x. Many Windows laptops are 1.25x or 1.5x.
- **Crisp**: a straight stroke that covers whole pixels only. **Soft**: its edge falls inside a pixel, which is drawn part grey.
- **Stem**: the upright stroke of a letter such as l or n.
- **x-height**: the height of a lower-case x, as a share of the type size. A larger one reads larger at the same size.
- **Measure**: the width of a column of text. **Leading**: the distance between baselines.
- **Tabular figures**: digits all of one width, for columns. **Proportional figures**: digits of their own widths, for running text.
- **APCA Lc**: a measure of text contrast that follows perception; 60 is the least for small body text, 90 is strong.
  **WCAG ratio**: the older measure; 4.5 to 1 for text, 3 to 1 for lines.
- **OKLab distance**: how different two colours look, times 100 here. Under about 10, small marks are hard to tell apart.
- **Protan, deutan, tritan**: three kinds of colour blindness. The first two are the common red-green kinds.
- **Kit**: the file that holds a look: fonts, sizes, colours, strokes, spacing.
- **Chrome**: ink that frames content: borders, containers, rules, fills.

## How I worked

I rendered with the built binaries, not the committed pictures: my own dense, sparse and long-label figures
([`work/figs/`](work/figs/)), a diagram and a chart on the invented content, a two-page memo and a four-slide
deck in Frisket ([`mocks/content/`](mocks/content/)). I read pixels with scripts ([`work/`](work/)), and drew
SVG in headless Chromium 1255 at device scales 1, 1.25, 1.5, 2 and 3. Colours come from `tympan check --plan`,
which states every drawn colour. The directions' figures are drawn **by Tympan itself** with three kits I
wrote ([`mocks/kits/`](mocks/kits/)); their pages and slides are HTML set in Chromium.

## 1. Typography

**The typeface for figures: keep Inter.** Table: [`evidence/typeface-metrics.md`](evidence/typeface-metrics.md).
Pictures: [`evidence/typefaces-diagram-1x.png`](evidence/typefaces-diagram-1x.png),
[`evidence/typefaces-chart-1x.png`](evidence/typefaces-chart-1x.png).

| Family | x-height | Stem at 12 px regular | Stem at 14 px semibold | Lacks | Has that Inter lacks |
|---|---|---|---|---|---|
| **Inter** (today) | 0.546 | 1.06 px | 1.78 px | small capitals, old-style figures, a width axis | |
| IBM Plex Sans | 0.516 | 0.96 | 1.79 | ● ■ ▲, weights above 700, `tnum` (its digits are tabular already) | a width axis (75 to 100), a serif, a mono and a math face of one design |
| Source Sans 3 | 0.478 | 0.98 | 1.61 | | small capitals, old-style figures; 14% narrower at one size |
| Atkinson Hyperlegible Next | 0.496 | 1.01 | 1.72 | Greek, Cyrillic, arrows | the clearest letter shapes |
| Geist | 0.530 | 1.01 | 1.79 | Greek, ● ■ ▲ | |
| Roboto Flex | 0.514 | 1.09 | 1.78 | `tnum`, case forms, ● ■ ▲ | a grade axis and a width axis (25 to 151) |
| Public Sans | 0.517 | 1.10 | 1.71 | Greek, Cyrillic, arrows | |

Why Inter wins here. Its stem is one whole pixel at 12 pixels regular, so small labels stay dark. It has the
largest x-height, so 12 pixels reads as 12. It holds every sign a figure needs. Source Sans 3 is the more
graceful face, but at 14/12 it is small and pale (see the picture); matched in x-height it must be set at
16/13 and every box grows. Atkinson and Public Sans lack arrows and Greek. Roboto Flex is the only one with a
**grade** axis (weight that changes without changing width), which is the right cure for light-on-dark text
that looks too bold; if the dark theme's weight ever becomes a real problem, that is the face to test.

**For pages, a sans at this measure is the fault, not the sans itself.** Frisket sets Inter 10.5 pt on 15.75
across 451 pt. Full lines hold 89, 91 and 93 characters; continuous reading wants 45 to 75. Specimen:
[`evidence/typefaces-page-text-and-math.png`](evidence/typefaces-page-text-and-math.png), nine settings of
one paragraph. Narrowed to 350 pt (about 66 characters), Inter reads well and matches the figures. For long
reading, Source Serif 4 at 11 pt is the best of the serifs I set: it has an optical-size axis (8 to 60), true
small capitals, old-style and tabular figures. Newsreader has a small x-height (0.426) and no Greek. Literata
is dark and tight at this size. IBM Plex Serif has no small capitals and only fixed weights. STIX Two Text is
the one that pairs with a math face of its own. Frisket already ships Source Serif 4 in its `editorial` kit:
that choice is right.

**Scale.** Figures: 20, 14, 12, 12, 11 units in weights 600, 600, 400, 500, 600. That is sound. Frisket page,
measured in the PDF: title 23 pt, heading 16, body 10.5, caption 8.75, meta 7.75 to 8.25, code 9. Slide (405 pt
high): title 24, bullets 14, footer 10.5. Those are sound too. What breaks the scale is the figure inside:

| Where a figure lands | Box label (14 units) | Note, edge label (12) | Beside it |
|---|---|---|---|
| Its own PNG at 1x | 14 px | 12 px | |
| Frisket A4 page | 7.7 pt | 6.6 pt | 10.5 pt body |
| Frisket 16:9 split slide | 5.2 pt | 4.45 pt | 14 pt bullets |

On the slide a chart label is 1/91 of the slide's height. From the back of a room it is gone:
[`evidence/slide-from-afar.png`](evidence/slide-from-afar.png). Frisket's README says that Inter 14 "equals
10.5 pt body prose". That holds only for a figure that is not scaled, which on this page means one at most
601 units wide. The diagram here is 824.

**Line breaking in boxes.** Labels are centred and wrap at 136 units, about 19 letters. A long label becomes
four or five short centred bold lines in a box as tall as it is wide
([`work/figs/out/long.light.png`](work/figs/out/long.light.png)). A designer would widen the box and set
three or more lines flush left.

**Small type.** Chart text is set with tabular figures everywhere, so a running label reads "12 - hour" and
"7.9 %" ([`evidence/zoom-late-2x-band-label.png`](evidence/zoom-late-2x-band-label.png); the feature is set
for all chart text in `crates/tympan-chart/src/place/frame.rs:87`). Tabular figures belong on axes and in
table cells only. Container headings are tracked capitals at 11 units; Inter has no small capitals, and the
capitals are fine. Quotes and the ellipsis are set properly.

**Tables.** Frisket's table aligns numbers on the right in figures of one width. Good. Its head has both a
tint and a dark rule; one is enough.

**Code.** JetBrains Mono at 9 pt in a tinted chip. Good.

**Mathematics.** Frisket's inline math is set in the mono face and its width is wrong, so the next word
prints over it. Display math in Frisket's own gallery essay shows raw TeX. In the specimen above, Noto Sans
Math beside Inter is acceptable; Fira Math beside Source Sans and IBM Plex Math beside Plex match better. I
did not test Tympan's own math beyond reading its guide.

## 2. Colour

**The principle today**, as the kit states it: a hue means a category; a thing with no colour is slate; fills
are the hue mixed 12% into the paper in OKLab; borders step back in strength; label text is near neutral;
every pair is checked with APCA. Tables: [`evidence/colour-tables.md`](evidence/colour-tables.md). Swatches
under each kind of vision: [`evidence/colour-swatches-cvd.png`](evidence/colour-swatches-cvd.png).

What the numbers say:

- **Text contrast is strong and even.** Label on fill: Lc 88 to 92 light, 87 to 88 dark. Notes: Lc 83 to 91.
- **Lines pass, two of them barely.** Jade and orange on white are 3.02 and 3.05 to 1.
- **The order of chart colours is well chosen.** The first four series (blue, red, cyan, orange) stay at
  least 13 apart under both red-green kinds of colour blindness; the first six stay at least 8 apart. Only
  with seven or eight does a pair fall to 5.
- **Against known palettes the kit does well.** Least distance among eight colours under the worst kind of
  colour blindness: Tympan 5.0, Okabe-Ito 7.6 (but its yellow is 1.3 to 1 on white), IBM Carbon 4.1,
  Observable 2.0, Tableau 0.7. An optimiser under Tympan's own rules (3 to 1 on white) reached 8.9, with
  olive and brown that nobody would choose. So there is room, but not much that is also handsome.
  (That search counts slate as a ninth colour; on its measure today's set scores 4.7.)
- **Slate is too blue.** Cyan and slate are 9.9 apart for normal vision, under the kit's own limit of 10,
  and 5.1 for deutan. Slate is the neutral; it should not look like a hue. Making it greyer
  (`oklch(0.50 0.018 265)`) lifts cyan to slate to 12.1 and the worst protan pair from 4.9 to 5.8, and changes
  nothing else. This is in direction A's kit.
- **Fills do not tell hues apart, by design.** Two fills differ by 1.2 to 6. The border carries the hue.
  That is why a thin border matters: at 1 pixel a coloured dashed line reads as grey at reading distance
  (seen in direction C). A line whose colour has a meaning should be at least 1.5 units wide.
- **Greyscale.** The line colours span lightness 0.51 to 0.68, but they are not spread: 26 of the 36 pairs
  are under 10 apart in tone, and the nearest are under 1. A greyscale print cannot tell series apart by
  tone. It does not need to: series are named at their ends,
  layers are named inside and parted by white lines, boxes carry words
  ([`evidence/greyscale-print.png`](evidence/greyscale-print.png)). Meaning survives. Grouping by colour does not.
- **Dark theme.** Sound. Red and iris lines are the weakest (Lc 38 and 42) beside green and cyan (Lc 69), so
  a red line looks dimmer than a green one.

**Is there a better principle?** No. "Ink first, a hue is a category, emphasis is weight" is the principle of
the best editorial work, and Tympan follows it and warns past four hues (W040). The one addition worth
testing is to step lightness between neighbouring hues, which is what lifts Okabe-Ito to 7.6.

**The real colour fault is that there are two systems.** Frisket has its own table of role colours
(`crates/frisket-kit/src/lib.rs`, `tympan_light_roles`) and checks it with WCAG, while Tympan derives tones
from a base and checks with APCA. The same role differs on one page: blue's tint is `#EAF2FF` in a callout
and `#E6F0FF` in a box, its border `#97BDFB` against `#4984E2`, its text `#163B7A` against `#232E3F`. I did
not measure heat-map ramps.

## 3. Crispness

Tables: [`evidence/crispness.md`](evidence/crispness.md).

| Output | Finding |
|---|---|
| PNG at 1x, 2x, 3x | Every stroke on whole pixels, no part pixel. A 1.5-unit stroke is 2 px at 1x, 3 px at 2x, 5 px at 3x. |
| PNG lettering | Ink within 1 to 6% of Chromium's; a larger share of fully inked pixels (0.56 against 0.42 at 1x). |
| PNG at 1.5x | Refused. There is no fitted output for 1.25x and 1.5x screens. |
| SVG in a browser | Connectors (1.5 wide, centred on whole units) are soft at 1x and 2x: two part pixels each. Box borders are crisp at 2x, soft on the inside at 1x. |
| SVG with `--snap-width` | Crisp at 1x, 2x and 3x, but strokes are 2.0 units, a third heavier, and letters keep their 1x fitting when enlarged. |
| SVG with `--selectable-text` | Not tested. |
| Any format at 1.25x, 1.5x | Soft. Nothing fixes this but a raster made for that scale. |
| A figure shown narrower than it was made | A 2x PNG at 85% width has 3 part pixels across a line; the SVG has 1. A PNG is pixel perfect only at the size it was made for. |
| PDF from Frisket | Vector, sharp at any zoom, but drawn by a second renderer (see finding 2). Letters are outlines: not selectable. |
| DOCX, PPTX, Frisket HTML | A 3x PNG (2472 px for 824 units), resampled by the app to the placed size. |
| GIF | 255 colours; the last frame differs from the PNG by at most 9 of 255. Good. |
| Dark theme | The PNG's lettering is 18% heavier than the SVG's at 1x, 3% at 2x. |
| Frisket HTML | Carries no fonts. Without Inter installed it falls back ([`evidence/frisket-html-without-fonts.png`](evidence/frisket-html-without-fonts.png)). |

**The best approach**, in order of worth:

1. **Make stroke widths whole: 1 and 2 units, not 1.5 and 2.5, and centre a stroke of odd width on a half
   unit.** Then one SVG is crisp at 1x, 2x and 3x with no snapped variant, and the weight is the same in SVG
   and PNG. The two parts do different work. With direction A's kit alone (widths of 1), the PNG has its true
   weight and the SVG is crisp at 2x, but at 1x the SVG's connector is still two half pixels (0.64, 0.65),
   because Tympan centres it on a whole unit. A hand-written SVG with the line on a half unit is crisp at 1x,
   2x and 3x. Both tables are in `evidence/crispness.md`. The half unit has a cost: routes are on whole
   units today, so the drawn line sits half a unit off its route, or routes move to half units.
2. **Draw a raster for the size it will be shown.** The host knows the width. Offer 1.5x. In Markdown and
   HTML, write the 1x, 1.5x and 2x files into `srcset`.
3. **Keep what is there**: vertical fitting of letters for PNG, unfitted outlines for SVG, coverage computed
   exactly (no oversampling is needed), greyscale antialiasing. Do not add subpixel (coloured) antialiasing:
   it fringes when an image is scaled, and Chromium's own text beside Tympan's shows the fringes
   ([`evidence/text-1x-2x-tympan-vs-chromium.png`](evidence/text-1x-2x-tympan-vs-chromium.png)).
4. For the dark theme, a font with a grade axis would replace the weight correction.

## 4. Shape, line and space

- **Proportions.** A one-line box is 42 high for 14-unit type (three times), and 1.8 to 3.4 times as wide as
  high, on a scale of widths in steps of about 1.28. Good.
- **Centring.** Capital top to box top and baseline to box bottom differ by 0.19 units for one line and 0.81
  for two. This is right. Leave it.
- **Radii.** 8 for a box, 12 for a container, inner radius is outer less the stroke. Sound. Bends are true
  arcs. A smoother corner curve would differ by under a quarter pixel at this size: not worth doing.
- **Stroke hierarchy.** At 1x: container 1 px, box 2 px, connector 2 px, bold stem 1.78 px. Connectors should
  not weigh as much as boxes. Direction A sets container 1, box 1, connector 1, emphasis 2, and is the same at 2x.
- **Arrowheads.** 7.5 by 6 units, a 44 degree point. In a figure shown at 0.69 scale it is 5 by 4 pixels, a
  speck. Direction A uses 8 by 6 on a 1-unit line.
- **No shadows.** Right.
- **Spacing.** The kit uses 10, 12, 14, 18, 20, 28 and 30. Seven steps with no common base. A scale on 4
  (8, 12, 16, 24, 32) would give rhythm. The gain is small.
- **The figure's own margin and title.** A figure carries a 20-unit margin and its title. In a page its
  first edge then sits inset from the text, and the title appears a third time between the heading and the
  caption. The host should set the title and the figure should come with no margin.

**What makes a figure look made by an expert, and which of it can be a rule:**

| Habit | As a rule |
|---|---|
| Lines between things are lighter than the things | connector weight at most the box border, at most the label's stem |
| Every stroke on the pixel grid | stroke width times scale is whole, edges on whole pixels, at 1x and 2x |
| One size of type for one role, never under the floor | least size by medium: 8 px on screen, 7 pt on a page, 1/45 of a slide's height |
| Labels of two lines at most, flush left past that | count lines; a box between 1.6 and 4 times as wide as high |
| Numbers in columns align; numbers in words do not gape | tabular figures in axes and cells only |
| Ticks at values a person would say | whole data gets whole ticks |
| Colour only where it means something | at most four hues (W040 exists); a coloured line at least 1.5 units |
| Edges of figure and text share an axis | the figure's first ink at the text's edge, to the unit |
| Nothing said twice | one string not in title, heading and caption together |
| Space on a scale | every gap a multiple of 4 |
| The eye lands on one thing first | exactly one `primary` in a figure of more than five boxes |

## 5. Capabilities

Tympan draws boxes and lines, sequences, timelines, ER tables, trees, and charts of seven kinds: line, bar,
area, scatter, heat map, calendar, waffle. Ranked by value for workplace content, what the best designers draw
that it cannot:

1. **Before and after.** Slope charts, dumbbells and dot plots. Most workplace findings are "this, then that",
   and the memo here is one. High value, small work.
2. **Tables that show.** A bar, a spark line or a tinted cell inside a table row. The most used exhibit at
   work is a table. High value.
3. **Annotation.** Numbered markers tied to the text, brackets, a highlighted path with the rest dimmed, a
   leader from words to a point. Also over a picture such as a screenshot. High value, most of all for slides.
4. **Waterfall** (how a total is built) and **histogram or strip** (how values spread). Medium to high.
5. **A second channel beside colour**: hatching and dot patterns, for print and for "planned" or "uncertain". Medium.
6. **A larger set of line icons**, about eighty, drawn as the five symbols are. Medium. Overused, it makes figures worse.
7. **Page furniture**: margin notes, footnotes, a pulled number, two columns. Medium.
8. Quadrant, funnel, Sankey, maps. Lower; each is costly.

**These would make the result worse**: pie and ring charts beyond two parts, gauges, 3D, gradients, drop
shadows and glows, two y axes, word clouds, a hand-drawn default, decorative illustration.

## 6. The bar

I drew the same content four ways and judged it by one list. I made three of the four, so this is not blind.
Scores are 1 to 5.

| | Hierarchy | Ink spent on content | Labelling | Colour discipline | Crispness | Type |
|---|---|---|---|---|---|---|
| D2 0.12 at its defaults (diagram) | 2 | 2 | 2 | 2 | 3 | 2 |
| Typst with Lilaq at its defaults (chart) | 2 | 2 | 2 | 3 | 4 | 3 |
| **Tympan today** (both) | 4 | 3 | 5 | 4 | 5 as PNG, 3 as SVG | 4 |
| Chart drawn by hand on newsroom principles ([`mocks/register/late-ideal.light.png`](mocks/register/late-ideal.light.png)) | 5 | 5 | 5 | 5 | 5 | 4 |
| **Frisket page today** against the page mocks | 3 | 3 | 3 | 3 | 4 | 3 |
| **Frisket slide today** against the slide mocks | 2 | 2 | 2 | 3 | 4 | 2 |

- D2 gives a canvas 2,189 units wide for seven boxes, colours every line blue and labels on white patches.
  Its letter spacing in my picture is broken by this headless Chromium, not by D2: judge layout and chrome only.
  The repository's own D2 baselines (`gallery/baseline/`) agree with the rest.
- Lilaq at its defaults is a laboratory plot: a tick at every unit, a full grid, a boxed key.
- Tympan's chart is far nearer to the best newsroom practice than either: units at the top tick only, names at
  the ends of lines, few grid lines. What still parts it from the best is in finding 5 and the hand-made chart.
- **Not rendered**: Mermaid, Excalidraw, Observable Plot, Figma templates, and the newspapers. I judged them
  from knowledge of their published principles, and copied no artwork.

## 7. Directions

All on the same content, light and dark, beside today: [`index.html`](index.html). Figures are Tympan's own
output with each kit, so they show what kit values alone can do. The chart in each slide mock is also Tympan's
output: the same data written as a second figure at the slide's size (`mocks/content/late-slide.toml`), which
is what "type set for the medium" means, done by hand.

### A. Register (recommended)

Today, refined. *Register* is the printer's word for every impression landing exactly on the last.

- **Principles.** Whole-pixel strokes. Lines lighter than things. One renderer, one kit, one palette. Type set
  for the medium, never scaled as a picture. The host sets the title.
- **Type.** Inter, JetBrains Mono. Pages at a measure of 66 characters, or Source Serif 4 by kit.
- **Colour.** Today's eight hues. Slate made grey. One accent in a page or slide.
- **Mocks.** [`mocks/register/`](mocks/register/): `reminder.*.png`, `late.*.png`, `page.*.png`, `slide.*.png`,
  and `late-ideal.*.png`, the chart by hand that shows the renderer work. Kit: [`mocks/kits/register/kit.toml`](mocks/kits/register/kit.toml).

### B. Broadsheet

Editorial. Ink and rules, like a printed report.

- **Principles.** The figure is a sentence in the document. Rules, not cards. Warm paper. One accent.
- **Type.** Source Serif 4 for titles and text, Source Sans 3 for labels with true small capitals, Source Code Pro.
- **Colour.** Muted hues on `#FBF9F4`, a brick-red accent.
- **Cost, measured.** The muted hues I chose collapse under colour blindness: the least distance is 0.4
  (today 4.9). The palette would need real design. The warm paper looks like a tinted panel on a white page,
  so every embed needs `--transparent`. Labels must be 15 and 13 units, so boxes grow.
- **Mocks.** [`mocks/broadsheet/`](mocks/broadsheet/). Kit: [`mocks/kits/broadsheet/kit.toml`](mocks/kits/broadsheet/kit.toml).

### C. Plate

Technical. An engineering handbook.

- **Principles.** One superfamily. Square corners. Hairlines. Annotations in a mono face.
- **Type.** IBM Plex Sans and IBM Plex Mono (and IBM Plex Math, the only open math face that matches its sans).
- **Cost, measured.** Mono labels widen the diagram from 824 to 902 units, past the 830 page. Mono at 11
  pixels is the softest text of the three. A 1-pixel coloured dashed line reads grey.
- **Mocks.** [`mocks/plate/`](mocks/plate/). Kit: [`mocks/kits/plate/kit.toml`](mocks/kits/plate/kit.toml).

### Why A

A keeps what is measurably good and what the owner loves. It mends each fault found. Its figures sit unnoticed
in a README, a Google Doc or a slide, which is where an agent's work lands. B is handsome and I would ship it
as a kit for documents, after its palette is designed. C costs width and sharpness and gives little back; take
two ideas from it: patterns as a second channel, and a math face of the family.

### Changes, ordered by visible gain for the effort

**Kit values** (a day; all in `mocks/kits/register/kit.toml`):

1. Strokes of 1 and 2 units: box 1.5 to 1, connector 1.5 to 1, emphasis 2.5 to 2. Arrowhead 8 by 6 units. The PNG gets its true weight at 1x (1 px, not 2), and the SVG becomes crisp at 2x. Crisp SVG at 1x needs item 11 as well.
2. Slate to `oklch(0.50 0.018 265)`.
3. Box wrap width 136 to 168; edge labels in weight 400.
4. Frisket: body measure of 66 characters with figures and tables at full width; no rule under headings; captions flush left; a callout as a rule and a lead-in, not a card.
5. Radius 8 to 6 and 12 to 8 (taste; it follows the thinner line).

**Renderer work**:

6. **Type set for the medium.** A figure placed in a page or slide is laid out again at the host's width with sizes tied to the host's body size, never under 7 pt on a page or 1/45 of a slide's height. The host sets the title; the figure comes with no margin. *The largest single gain.*
7. **One renderer and one kit.** Frisket draws Tympan's finished scene, not its own copy; colours and the contrast rule come from the one kit.
8. Mend inline and display math in Frisket. Carry fonts in its HTML. Give documents a dark theme: today `theme = "dark"` on a memo is accepted with no warning and the page is drawn white.
9. Charts: whole ticks for whole data; tabular figures on axes and in cells only; a band as a tint of the accent with a rule at its start; a series' name in the series' text colour; an optional source line.
10. Labels: flush left from three lines; the measure grows with the words, aiming at two lines.
11. SVG: a stroke of odd width centred on a half unit (measured: crisp at 1x, 2x and 3x). A 1.5x PNG. `srcset` in Markdown.
12. A line with a meaning in its colour is drawn at 2 units.

**New capability**: in the order of section 5.

## 8. What is measurable

**Can be a check or a cost** (each with the number I used):

| Judgement | Measure | Check or solver cost |
|---|---|---|
| Crisp strokes | width times scale whole, edges whole, at 1x and 2x | check, on the kit |
| Type large enough | least size by medium (W014 judges a figure at its own size, not where it lands) | check |
| Line length | 45 to 75 characters in body text | check |
| Label shape | at most 3 lines; box 1.6 to 4 times as wide as high; centred text of 3 lines or more | cost |
| Stroke hierarchy | connector at most border; border at most 1.2 times the label's stem | check, on the kit |
| Hues told apart | least OKLab distance among the colours a figure uses, under three kinds of colour blindness, at least 8 (W008 does this for charts) | check |
| Colour seen at all | a coloured stroke at least 1.5 units | check |
| The same role, the same colour | one kit; a role's tones equal in figure and page | check |
| Whole ticks | tick values whole where every datum is whole | check |
| Figures | `tnum` only in axes and cells | check |
| Shared edges | first ink of a figure at the text edge, to the unit | check |
| Said once | no string in title, heading and caption together | check |
| Chrome | share of ink in borders, containers and rules against text and marks | cost, not a gate |
| Rhythm | gaps multiples of 4 | check, on the kit |
| Text contrast | APCA by size and weight | exists |

**Stays taste**: Inter against Source Sans; serif or sans for a page; warm or cool paper; the radius; the set
of hues once it passes the distances; the shape of an arrowhead; how much air a page has.

**What would show me wrong:**

- *Thinner strokes.* Show the owner and three readers ten figures, today against A, unlabelled, at 1x and at
  2x, light and dark. If A is not preferred in seven of ten, keep 1.5. I expect the risk in the dark theme at
  1x, where a 1-pixel border at Lc 38 to 42 may be too faint; then the dark border must be lighter.
- *Most readers at 2x.* If nearly all viewing is on 2x screens, finding 4 matters less (there the strokes are
  a true 1.5) and only finding 3 remains.
- *The measure.* If readers of these memos prefer the 90-character page, or recall it as well, keep it.
- *Type in slides.* Project today's slide and the mock in a real room. If the chart's labels can be read from
  the back, I am wrong about the largest gain. At 4.5 pt I do not think so.
- *The neutral.* If the bluer slate is part of what the owner loves, keep it and move cyan instead.
- *Inter.* A reading test at 12 pixels on a 1x screen between Inter and Source Sans 3 at 13 would settle it.

## What I could not verify

- **No human judged anything**, and the comparisons are not blind: I made the mocks.
- **One browser only**: headless Chromium 1255 on Linux. Not Safari or Firefox, not macOS or Windows text
  rendering, not a real 1.25x, 1.5x or 2x screen.
- **Nothing was printed.** Greyscale is a conversion of the pixels.
- **DOCX and PPTX were not opened** in Word, PowerPoint, Google Docs or Slides. I read the size of the pictures inside.
- **Pages and slides of the directions are HTML**, not Frisket output; Chromium broke their lines.
- **Direction B's and C's palettes are untuned**; B fails the colour-blindness measure as drawn.
- **Direction A's thin strokes** were not tested by readers in the dark theme.
- **Not measured**: heat-map colour ramps, Tympan's math, sequences and timelines under the three kits, kerning
  and hanging punctuation in Frisket's PDF, Frisket's Knuth-Plass breaking (my page was ragged right with no hyphen).
- **One GIF** was examined. Tympan's `--selectable-text` SVG was not tested.
- **D2's lettering** in my reference picture is spoiled by the headless browser.
- **Mermaid, Excalidraw, Observable Plot, Figma and the newspapers** were not rendered.
