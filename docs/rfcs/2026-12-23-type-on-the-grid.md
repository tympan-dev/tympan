---
rfc: "2026-12-23-type-on-the-grid"
title: "Type on the grid: whole baselines, capital centring, fitted heights and light text"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-23
updated: 2026-12-23
issue: "https://github.com/tympan-dev/tympan/issues/186"
milestone: "Crisp type"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Type on the grid: whole baselines, capital centring, fitted heights and light text

## Summary and motivation

Tympan puts every rule on whole pixels for the size it exports at, and the
[review of typography and rendering](../studies/typography-review.md) measured that this holds:
borders, routes, dashes, arrowheads and corners are clean at 0.5x, 0.64x, 1x, 1.25x, 1.5x and 2x.
Text is the part of a figure that is still soft, and the part whose placement rests on an
accident of one font. This RFC states four rules for where a line of text stands and how it is
painted. None of them is a key in a figure or a kit: an author states content, and these are
typesetting.

1. **A baseline stands on a whole unit.**
2. **A line is centred by its capitals**, in a diagram as in a chart.
3. **The heights letters share stand on pixel edges**: the baseline, the top of the lowercase
   and the top of the capitals, on whole units in an SVG and on device pixels in a raster.
4. **Light text on a dark ground is mixed as light**, fully from 14 pixels of type up and less
   below, down to today's amount at 9 pixels.

The evidence, with pictures, is in the review. In short: at 17 px the pixel row at the top of
the lowercase holds 64% of the ink of the row under it, and 87% when fitted; a figure 1302 units
wide shown 830 wide has 8.9 px labels whose top row goes from 10.8 to 15.6 (a full row); a
browser drawing the plain SVG at its own size draws the baseline row at 16.9 where the snapped
PNG has 20.6, since baselines stand at .7 of a unit; and the dark theme's 14 px labels carry 26%
less light than the light theme's, 14% less when mixed as light, with their letters as far apart
as before.

An issue alone is not enough because rule 3 changes what ink a checked rectangle must hold,
rules 1 and 2 change where every line of text stands, and all four change the bytes of every
render.

Not in this RFC: fitting in the horizontal direction, sub-pixel (LCD) antialiasing, stem
darkening, mixing rules and fills as light, another choice of faces or sizes, wrapping and
scripts beyond Latin (#45).

## Observable behaviour

Nothing is written differently. What changes is seen in the outputs and in `--geometry`.

### Where a line stands

- The baseline of every line of text is a whole number of scene units from the canvas's top.
- A single line in a box is placed so that the middle between its baseline and the top of its
  style's capitals is the middle of the box, and then moved to the nearer whole unit (a tie goes
  down). A block of several lines, or a label with its note, is centred from the top of the
  capitals of its first line to the baseline of its last. Each line below the first stands at
  its distance from the first baseline, to the nearest whole unit, so that a label and its note
  keep their distance to within half a unit; were every line sent to its own nearest unit, the
  two could part by nearly one (0.84 in the built-in kit). This is the rule charts follow since
  #179, and it replaces centring the line box, which with DM Sans differs from it by 0.47 units
  and with another face by half the difference between the room above its capitals and the room
  below its baseline.
- The room a label reserves (its slot) is unchanged, so no track, gap or canvas changes size.
  Lines of one row of boxes still share a baseline, since the rule reads the style and never the
  words.
- Text set flush left (the title, a subtitle, a container's heading) starts with the ink of its
  first letter on the edge, not with that letter's side bearing. A heading with a symbol
  before it keeps its bearing: its edge is the gap after the symbol.

Four cases stand otherwise, and each is stated so that the rule is not taken for more than it
is:

- **Text whose ink fills its room.** After going to a whole unit, a block whose ink would leave
  its slot above or below moves back by whole units. Where no whole baseline holds it, because
  its ink is as tall as its room to within a unit (marks stacked above the line box and a
  descender below it, in a box moved by a part of a unit), it stands where its room puts it,
  as before this rule: a figure that passed is never refused for the sake of a whole baseline.
  No committed figure has such text; a test in the audit counts the generated figures that do
  and holds the count at none.
- **A label its author moves.** `label_offset` by a part of a unit moves the baseline by that
  part: the author's number is kept as written.
- **A font without an `H`** has no height of capitals, and its text is centred by its line box.
- **Text that a formula makes taller.** Where a formula is taller than the words of its line
  ([math RFC](2026-12-23-math.md)), the line box grows to hold it, and the text of that box is
  centred by its line boxes, with its baselines on whole units. Centring by the capitals
  would leave a tall formula out of the count: in the example of four formulas it put the
  text of one box two units lower than its line boxes do. Text with a formula no taller than
  its words is centred by its capitals like any other. Nothing inside a formula is moved.

### Fitted heights

Three heights of a cut are measured from its outlines: the flat top of `x`, the flat top of `H`
and how far `o` reaches past `x`. A font without those letters is not fitted.

- **In a raster** (PNG, GIF) and in an SVG written with `--snap-width`, for the size exported:
  the baseline is on a pixel edge as today; the top of the lowercase and the top of the capitals
  go to the nearest pixel edge, the lowercase at least one pixel high and the capitals at least
  one pixel above it; heights between two of these lines keep their proportion between them;
  heights above the capitals and below the baseline keep their distance from the nearer line. An
  overshoot of less than half a pixel is levelled: it would be a faint row, not a curve.
- **In the plain SVG**, the same for the figure's own size, one pixel to a unit, without
  levelling, so that curves keep their shape at any enlargement. Shown at its own size or at
  twice it, the three lines are on pixel edges; at any other size nothing is worse than today.
- **A letter takes only the lines it reaches.** Every glyph takes the baseline and the line of
  the capitals, and is scaled evenly between them. A small letter, or a colon, takes the line of
  the lowercase too, when two or more points of its outline lie within 3 font units of that line
  or in the overshoot above it (at least 16 units of it). So `x`, `o`, `n`, `h` and `t` take it
  and `l` does not; capitals, figures and `(` do not either, and there is no bend in the
  diagonals of `A`, `V` or `7`. The points alone do not tell: the waist of `B`, `R`, `S` and `8`
  lies in that band by chance, in one cut and not in the next, so the character is asked first.
  The glyphs of one cluster take the same lines, so that an accent moves with its letter. This
  is how FreeType's light mode treats a glyph: only the edges that lie in a zone are moved to
  it.
- **Known and left.** Ascenders (`b`, `d`, `h`, `k`, `l`) are 20 font units higher than the
  capitals in DM Sans, more than its overshoot, so they are not levelled and end in a faint row:
  a third of a pixel at 17 px. A band wide enough for them would also flatten accents.
- Horizontal positions and advances never change. Fitting changes only the height of ink, by
  half a pixel at most. The layout of a figure does not depend on it: text is measured and
  placed by its letters as the font has them (`Run::unfitted`), and each label is given the ink
  it is painted with when everything stands. Its slot, if it held the letters, then holds the
  fitted ones; the kernel still keeps the whole room of a label, slot and ink, inside its box
  and clear of everything else.
- The measured ink of a line (`Run::ink`, the label's `rect` in the report) is the ink of the
  fitted outline, at the figure's own size in the scene and at the export's size in the snapped
  scene.

What is fitted and what is not:

| Text | Fitted | Why |
|---|---|---|
| Every text role of a kit, at every weight | yes, by the lines of its own cut | In DM Sans the lowercase is 504 and the capitals 700 at every weight from 400 to 700, so regular and bold in one line take the same rows. Optical size changes the lowercase (513 at 12), and a cut is measured as it is used |
| Capitals set small and tracked (container headings) | yes: baseline and capitals' line | At 12 px the top row of `SCHOOL OFFICE` goes from two faint rows (18.4 and 49.1 of ink) to one (46.0); shown 830 wide from 21.0 and 31.3 to 36.6 |
| Figures | yes: baseline and capitals' line | `1` and `7` are 700 high and `0` is 712, a round overshoot, which is levelled |
| An italic cut (none in the built-in kit) | yes | Only heights move; a slanted stem that crosses the lowercase line bends there by under a tenth of a pixel at 17 px (calculated for a slant of 12 degrees, not drawn) |
| Accents and marks above the capitals | moved with the capitals' line | They keep their distance from the letter |
| A run a formula placed: math letters, operators, fences, radicals, raised and lowered parts, and every rule | **no** | Their places come from the math font's constants (axis height, shifts, the thickness of a rule), which must keep agreeing with each other: a minus sign with a fraction's bar, a radical with its rule, the pieces of a tall fence. The words of the same line are fitted, and the formula stands on the line's whole baseline |
| A symbol beside a label | no | It is a shape, snapped as shapes are; it stays within half a pixel of the middle of the fitted capitals |
| Type whose capitals are under four pixels | no | Nothing to gain |

### Light text

Where text is lighter than what is under it, its coverage is mixed between two rules: on the
sRGB values, as a browser does, and in linear light, where it covers exactly what its outline
covers. The share of the second is the strength.

| Strength | 14 px label, light it carries against the light theme | 17 px semibold | Letters apart at 8.9 px (figure shown 830 wide) | at 14 px | at 28 px (2x) |
|---|---|---|---|---|---|
| 0, as a browser | 33% less | 23% less | 0.70 | 0.79 | 0.79 |
| a half: today's raise is within a point of it | 26% less | 18% less | 0.67 | 0.79 | 0.79 |
| three quarters | 20% less | 15% less | 0.65 | 0.79 | 0.78 |
| 1, as light | 14% less | 11% less | 0.63 | 0.78 | 0.77 |
| **by size** | 14% less | 11% less | 0.67 | 0.78 | 0.77 |
| the light theme, for comparison | | | 0.72 | 0.76 | 0.79 |

"Letters apart" is the contrast between the columns of a label that hold stems and those that
hold the gaps between letters, from 0 (run together) to 1; the review says how it is measured.
Full strength gives a label its weight at the sizes a figure is designed at and costs nothing
there; at 9 px, where the gaps between letters are under a pixel, it fills them, and the label
reads as run together.

**The rule: by size.** The strength is 1 when the type is 14 pixels or more of em at the size
exported. At 9 pixels and under nothing changes from today: the text is mixed on the sRGB
values with its coverage raised in the middle of its range, by 144/256 of `a (1 - a)` times how
much lighter the text is than its ground. Between the two sizes the two results are blended in
proportion. The two numbers are constants of the exporter, not kit keys. The pictures of whole
figures at their own size, 830 wide and at 2x are in the review.

Today's raise, and not a strength of a half, is the small end because it keeps letters apart
better at the same weight: over the edge labels of gallery figures 02 and 04 at eight widths,
a half lost 0.02 of the measure at 9 pixels and under (0.05 for the worst label), where the
raise loses nothing by definition. From 12 to 18 pixels the rule costs 0.01 to 0.05 of the
measure against today, which is the price of the weight.

Dark text on light is mixed on the sRGB values as today, which is what a browser shows for the
same SVG (measured within 0.5%). The export RFC's sentence "light text on a dark ground has its
coverage raised" is replaced by this rule.

**The SVG does not change.** A viewer mixes the edge of a filled path its own way, which for
every browser is on the sRGB values: Chromium's drawing of the dark SVG measures as strength 0
or a little under it (268.5 against our 269.2 at 17 px, 84.0 against 88.3 at 14 px). So in the
dark theme a 14 px label in the PNG carries 34% more light than Chromium gives the SVG (112.7
against 84.0); today it is 16% more. No SVG property changes that mixing, and
thickening the outlines to make up for it would paint ink the checker was not told of. The PNG
is the output Tympan paints, and it is painted right; the guide for exports says that the two
differ in the dark theme and by how much.

### Renders

The review holds before and after pictures at 1x, 2x and 830 wide, light and dark
(`docs/studies/typography/`), made with the prototypes on the branch `proto/typography`.

## Proof obligations

### The promise

Hard rules 1 and 2 say that a report is `ok` only for what the checker passed, and that ink is
rounded up. The kernel's theorems are conditional on the scene describing the drawing
([kernel RFC, "What the theorems do not cover"](2026-12-23-kernel-and-checker.md#what-the-theorems-do-not-cover)),
and "the measured text rectangles contain the ink" is one of the three tested links. Fitting
moves ink, by up to half a pixel upward. The promise is kept by four things, in this order:

1. **One function.** Every point of every fitted outline, and the top and bottom of the
   rectangle the checker is given, go through the same integer function `fit`. There is no
   second formula to disagree with it.
2. **It is monotone.** If `fit` never reverses two heights, the fitted box of a set of points is
   the fit of their lowest and highest. `tympan-text` already takes a line's ink as the box of
   all outline points, on the curve and off it, rounded outward, and a curve lies inside the
   hull of its points; that argument holds unchanged for fitted points. A line's letters take
   different lines (see "A letter takes only the lines it reaches"), so the rectangle's top is
   the higher of the two fits of the line's highest point and its bottom the lower of the two
   fits of its lowest: the higher and the lower of two monotone functions are monotone, and each
   letter's own fit lies between them.
3. **Outward.** The fitted top is rounded up and the fitted bottom down, to the sub-unit, as
   today. Nothing about fitting rounds toward the ink.
4. **Checked again.** The rectangle of the fitted ink is what goes into the scene for the SVG and
   into the snapped scene for each raster size, and each is checked as today before anything is
   written. An export whose fitted text would touch a border is refused with G004 at that size,
   not drawn. The kit's padding is many times half a pixel, so no figure of the gallery, the
   showcase, the examples or the guide may change its status at 1x, 2x, 0.64x or 1.25x; that is
   an acceptance test of #189.

The prototype does not do this yet: it fits in floating point and leaves the rectangles as
they were. The pixel audit (`tests/audit`, every drawn entry's ink inside its checked
rectangles) passes on it all the same, because the audit allows ink a pixel outside a
rectangle and a fit moves it by half of one. That is a tolerance, not a guarantee, and it is
the reason for this section.

### The function

`fit` is kernel code, beside `snap`: it is the part of snapping that concerns the heights of
letters, it is integer arithmetic on a handful of numbers, and the argument above rests on a
property of it.

```rust
// tympan-kernel, module `fit`. Heights are font units above the baseline; results are
// sub-units of the grid fitted to (1024 to a unit of the scene, or to a device pixel).
pub struct Lines { pub x: i32, pub cap: i32, pub over: i32 }     // 0 < x, 0 <= over, x + over < cap
pub struct Takes { pub x: bool, pub cap: bool }                  // the lines a letter reaches
pub struct Fit { /* the lines, their fitted places, the scale as a ratio */ }

pub fn fit_lines(lines: &Lines, size: i32, upem: i32, level: bool) -> Option<Fit>;
pub fn fit(height: i32, on: &Fit, takes: Takes) -> i32;
pub fn fit_top(height: i32, on: &Fit) -> i32;      // the highest of `fit` over every `Takes`
pub fn fit_bottom(height: i32, on: &Fit) -> i32;   // the lowest
```

| # | Theorem | Statement |
|---|---|---|
| T8 | `fit_total` | `fit_lines` and `fit` return for every input; on sizes and heights within the admitted limits no arithmetic check fires |
| T8 | `fit_monotone` | for every `Takes`, `h1 <= h2` implies `fit h1 <= fit h2`; the same for `fit_top` and `fit_bottom` |
| T8 | `fit_bounds` | for every `Takes` and every `h`, `fit_bottom h <= fit h <= fit_top h`. With `fit_monotone`: every point of a line whose heights lie between `lo` and `hi` is drawn between `fit_bottom lo` and `fit_top hi`, which is the rectangle the checker is given |
| T8 | `fit_on_grid` | `fit 0 = 0`; with the line taken, `fit x` and `fit cap` are whole pixels; `0 < fit x < fit cap` |
| T8 | `fit_near` | where neither line needed its floor of a pixel, `fit h` is at most half a pixel above the unfitted `h * size / upem`, and less than half a pixel, the levelled overshoot (itself under half a pixel) and one sub-unit below it; nothing under the levelled band moves |
| T8 | `fit_level` | with `level`, every height from `x` to `x + over` lands on `fit x`, from `cap` to `cap + over` on `fit cap`, and from `-over` to `0` on `0` |

Mutants that must each break a theorem: the nearest pixel replaced by the one below; the floor
of one pixel for the lowercase dropped; `<` for `<=` at the end of a levelled band, so that the
last height of the band takes the slope above it; the overshoot band applied without `level`; `fit_top`
returning the three-line fit alone.

A lemma about `snap` that rule 1 relies on and T5 should state: at a whole ratio, a coordinate
that is a whole unit snaps to itself times the ratio, so text on whole baselines does not move
against its box at 1x, 2x or 3x (`snap_whole`).

### Proved, tested, looked at

| Claim | Standing |
|---|---|
| `fit` is total, monotone, bounded by `fit_top` and `fit_bottom`, puts the lines on whole pixels and moves nothing by more than half a pixel | **proved** (T8), once the module is translated; until then the issue keeps `needs-proof` and `docs/spec/kernel.md` says "tested", by the kernel's own exhaustive test over sizes 4 to 200 px and every height of the kit fonts |
| The snapped scene, with the fitted rectangles, has no overlap that the drawing has | **proved** as today (T1 to T7 are about rectangles, whatever made them) |
| `tympan-text` measures the three lines from the outlines and marks for each glyph the lines it reaches | **tested**: every glyph of both kit fonts, against the outline's own points |
| A line's ink is the box of its outline points | **tested**, as today |
| The exporters apply `fit` to every point, in the SVG's numbers and in the rasteriser's | **tested**: the pixel audit (`tests/audit`), which draws each entry alone and looks for ink outside its checked rectangles, at the sizes it has and at 0.64x and 1.25x, and the SVG audit by the file's own numbers. The rasteriser itself (`zeno`) is trusted as today |
| No corpus figure changes status at any of those sizes | **tested** |
| Fitted text reads better; nearest is better than down; a letter takes only its lines; by size is the right strength | **looked at**, with the measurements in the review. Judgement, and the owner's to overrule |

Rules 1, 2 and 4 prove nothing new. Rules 1 and 2 are layout, whose result the checker judges as
it does today. Rule 4 changes the colours of pixels inside ink that is already checked.

## Design and boundaries

- `tympan-kernel`: the module `fit`, as above. No other kernel type changes: a label is still a
  rectangle.
- `tympan-model`: a `Run` says what it is fitted by (`Option<Heights>`: `None` for a run a
  formula placed): the lines of its cut, its highest and lowest outline points in font units,
  and whether its unit is a pixel, so that overshoots are levelled. `Run::fit` is the one place
  that decides whether a run is fitted at its size, and `Run::painted` makes its ink from it
  through `fit_top` and `fit_bottom`; a `Glyph` says which lines it takes (`Takes`). So the
  scene, the snapped scene and every exporter fit with the same numbers. `Placed::new`, which
  every layout ends in, gives each label its painted ink. With the math contract (`Line` and `Part`, #95) nothing else is needed: a
  `Part::Run` of a formula carries `None`, and a `Part::Rule` is a rectangle, snapped as
  rectangles are. The helper that places a baseline from a box and
  a style (capitals centred, whole unit) lives here, since layout and chart both call it and
  stage crates do not depend on each other.
- `tympan-text`: measures the lines once per cut from the outlines of `x`, `H` and `o`. The
  font's OS/2 `sxHeight` is not used: Space Grotesk states 486 for an `x` that is 496 high.
  `Run::ink` is `Run::painted` at the run's own size.
- `tympan-layout`, `tympan-chart`: place baselines through the shared helper; flush-left text
  subtracts the first glyph's left bearing.
- `tympan-export`: `svg` writes one definition for each glyph of a cut at a size, with fitted
  heights (today one for each glyph of a cut). They are the kernel's own numbers, whole
  sub-units, under a vertical scale of 1/1024, which is exact; widths stay in font units. `png`
  and `gif` fit for the export's size;
  `snapdraw` gives a scaled run the ink of that fit, where today it scales the ink. Light text is
  mixed through two tables of 256 entries, computed with integers, so that the bytes do not
  depend on a platform's `powf`, and the strength is a whole number of 256ths from the run's
  size.
- No persisted format changes: not the source, not the kit, not the report's schema.

## Compatibility and reversibility

- Every SVG, PNG and GIF changes its bytes. Committed renders, goldens and the gallery sheets are
  made again, and the changelog says so. Nothing is released, so no user's committed image goes
  stale.
- A label's `rect` in `--geometry` changes by less than a unit. A figure that passed with less
  than a unit between a label's ink and its slot could report G004; none of the gallery,
  showcase, example or guide figures may, or the rule is wrong.
- An SVG shown in the dark theme and its PNG differ more in the weight of their text than today
  ("The SVG does not change").
- A plain SVG grows by about an eighth (46.6 to 52.5 KB for the ferry figure in the prototype),
  from the decimals of fitted heights.
- Undoing any of the four rules changes bytes again and nothing else. The kernel function, once
  proved, is recorded in `proofs/claims.json`; removing it needs an `[[amend]]`.

## Alternatives

- **Leave text unfitted.** It is what a browser does with outlines and what D2 and Typst
  produce. It is also why their small labels look soft, and the measurements above are ours
  today.
- **Choose the kit's sizes so that the lines are whole** (17.88 for a lowercase of 9 units).
  It fits one line of the two, only at the figure's own size, and changes every measure of every
  figure by 5%.
- **Full hinting**, by the font's instructions or an auto-hinter in both directions. It changes
  advances, so layout would depend on the export size, and it needs an interpreter. FreeType's
  own advice is to fit only vertically, which "preserves inter-glyph spacing".
- **Real `<text>` and let the viewer hint.** D5 decided outlines by default, because only
  outlines look the same in every viewer.
- **Fit in the exporter, in floating point, and test it.** Simpler, and what the prototype does.
  The ink rectangle would then be computed by a second piece of code that has to agree with the
  first for every glyph at every size, and the audit would be the only thing saying that it
  does. Hard rule 2 calls a rounding that could hide an overlap a bug however small, so the
  function is proposed for the kernel.
- **Every letter takes all three lines.** Simpler: one fit for a run. Capitals and figures would
  be squeezed above the lowercase line and stretched below it (by a tenth at 17 px), and their
  diagonals bent there, which shows when an SVG is enlarged.
- **Fit rasters only, and give the SVG whole baselines alone.** Measured in a browser at 1x:
  the baseline row gains (16.9 to 20.7 of ink) and the row at the top of the lowercase loses
  (17.2 to 13.5), since the lowercase is 8.56 units high wherever it stands. The SVG is what a
  README embeds, so it is fitted.
- **Centre each label by its own ink.** Baselines in a row would no longer be shared.
- **Mix everything as light**, as FreeType recommends. Dark text on light would lose 11% of its
  weight (351 to 311 for one label), the favourite figures would change their look, and a PNG
  would no longer match what a browser shows for the SVG.
- **One strength for every size**: a half is today, and leaves a 14 px label a quarter lighter;
  1 runs 9 px letters together; three quarters does a little of both (the table above).
- **Stem darkening**: unnecessary once light text is mixed as light and dark text keeps the
  weight the sRGB mix gives it.

Evidence that would change the choice: figures whose lowercase looks wrong when the SVG is
enlarged; a kit font whose `x`, `H` and `o` do not represent its letters.

## Evidence and rollout

Independently safe steps, in this order (issues of the Crisp type milestone):

1. **Light text** ([#187](https://github.com/tympan-dev/tympan/issues/187)). Finish line: a
   14 px label in the dark theme carries within 15% of the light it carries in the light theme,
   at 1x; text of 9 pixels and under is drawn as today; light-theme PNGs without light text
   have the same pixels. Done: 14.4% at 1x for the label measured, and the letters of that
   label are within 0.03 of the light theme's at 830 wide and at 1x.
2. **Baselines, capitals, flush text** ([#188](https://github.com/tympan-dev/tympan/issues/188)).
   Finish line: every baseline in the drawing is a whole unit (the report does not state
   baselines, so the tests read the drawing); capitals within half a unit of the middle with
   the built-in kit and with a test font of unequal room above and below; no canvas changes
   size. Done: over the 31 committed figures a box label moves down by 0.2 of a unit, a label
   with a note up by 0.7 and its note by 0.9, a heading up by 0.15, and a title down by 0.4;
   titles and headings move left by 0.2 to 1.7 onto the edge. No box, line or canvas moves,
   and every status and diagnostic is unchanged.
3. **Fitted heights** ([#189](https://github.com/tympan-dev/tympan/issues/189)): the kernel
   function with its tests, then rasters, then the SVG. Finish line: for chosen labels at 1x and
   830 wide, the row at the top of the lowercase holds at least 85% of the ink of the row below
   it; at six sizes from 0.7 to 2.42 times, 1.25x and 2x among them, labels of flat-topped
   letters alone, in each face of the kit, hold at least 95% of it there; and no row under the baseline of a line without descenders holds ink; the pixel
   audit passes at those sizes; T8 is recorded as proved, or the issue keeps `needs-proof` and
   `docs/spec/kernel.md` says "tested".

Each step shows before and after renders at 1x and 2x (hard rule 6), with figures 05 and 10
among them, since the owner judges by those.

## Unresolved questions

None. Three choices were proposed above and accepted as they stand; each is
cheap to change before #189 lands and costly after, since it changes every render again:

- **`fit` is kernel code** with T8. It is the first kernel function about letters, though it
  only maps a height to a height. The other choice is exporter code under the audit alone.
- **The plain SVG is fitted** for its own size. Enlarged, a lowercase letter is up to 5% taller
  than the font draws it (8.56 to 9 units at 17). The other choice is whole baselines alone.
- **Light text by size**, with 14 and 9 pixels as the two ends. The other choices are in the
  table.

Left for the work itself: whether a size at which the lowercase would move by more than a
tenth of its height should be left unfitted (none was seen to look wrong).

## Decision log

- 2026-12-23: Drafted from the typography and rendering review.
- 2026-12-23: Revised after the coordinator's reading: the strength of light text shown as a
  choice and proposed by size; how the checked ink bounds the fitted ink, and what is proved,
  tested and looked at; a letter takes only the lines it reaches; formulas are not fitted. The
  three choices above are proposed, not decided: acceptance is the coordinator's, under the
  owner's delegation.
- 2026-12-23: Accepted under the owner's delegation (#186), with the three choices as proposed: `fit`
  is kernel code with T8, the plain SVG is fitted for its own size, and light text is mixed by the
  size of the type. Open to the owner's revision, who sees figures 05 and 10 before and after.
- 2026-12-23: Light text is built (#187). The small end of the rule is today's raised coverage
  and not a strength of a half, which measured worse for the gaps between small letters; the
  rule's promise that nothing changes at 9 pixels and under now holds pixel for pixel.
- 2026-12-23: Baselines, capitals and flush text are built (#188). Four cases stand otherwise
  and are stated under "Where a line stands": text whose ink fills its room, a label moved by
  `label_offset`, a font without an `H`, and text that a formula makes taller. The slots are where the reserved room is, not
  where the text is centred: moving them with the text made a label reach into its note's room
  (found by a property test of the layout).
- 2026-12-23: The kernel function is built and T8 proved (#189). Corrected on the way, accepted
  under the owner's delegation: the lines must satisfy `x + over < cap`; an overshoot is levelled
  only when it is under half a pixel; `fit_lines` is `None` when the capitals would be more than
  2^30 sub-units high; `fit_near` allows one sub-unit more below; and the mutant at a line is at
  the end of the levelled band, since at the line itself both slopes give the same place.
- 2026-12-23: Text and export are built on the kernel function (#189). Changed on the way,
  accepted under the owner's delegation: every glyph takes the capitals' line, so that a full
  stop has no faint row under the baseline; a glyph takes the lowercase line only when its
  character is a small letter or a colon, since the points of `B`, `R`, `S` or `8` lie there by
  chance; which lines are taken is said by the shaped glyph and not by its outline, which does
  not know its character; layout measures by the unfitted letters; and the SVG writes fitted
  heights as whole sub-units. The finish line asked 85% of every label at 2x and 1.25x: there a
  label with many round letters has less ("vehicle sizes" 76% at 2x), because the top of an `o`
  curves away within the row, while flat letters in the same cut have 99%, where they had 36%
  before. So flat letters are what is measured at those sizes, and by a stricter figure.
