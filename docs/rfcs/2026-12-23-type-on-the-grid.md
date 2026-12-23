---
rfc: "2026-12-23-type-on-the-grid"
title: "Type on the grid: whole baselines, capital centring, fitted heights and light text"
status: draft
implementation: not-started
authors:
  - claude
created: 2026-12-23
updated: 2026-12-23
issue: "https://github.com/tympan-dev/tympan/issues/186"
milestone: "Crisp type"
supersedes: []
superseded_by: []
blocked_on:
  - "Whether the fitting function is kernel code with theorems, or exporter code that is tested"
  - "Whether the plain SVG carries fitted outlines"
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
4. **Light text on a dark ground is mixed as light.**

The evidence, with pictures, is in the review. In short: at 17 px the pixel row at the top of
the lowercase holds 64% of the ink of the row under it, and 87% when fitted; a figure 1302 units
wide shown 830 wide has 8.9 px labels whose top row goes from 10.8 to 15.6 (a full row); a
browser drawing the plain SVG at its own size draws the baseline row at 16.9 where the snapped
PNG has 20.6, since baselines stand at .7 of a unit; and the dark theme's 14 px labels carry 26%
less light than the light theme's, 14% less when mixed as light.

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
  capitals of its first line to the baseline of its last. This is the rule charts follow since
  #179, and it replaces centring the line box, which with DM Sans differs from it by 0.47 units
  and with another face by half the difference between the room above its capitals and the room
  below its baseline.
- The room a label reserves (its slot) is unchanged, so no track, gap or canvas changes size.
  Lines of one row of boxes still share a baseline, since the rule reads the style and never the
  words.
- Text set flush left (the title, a subtitle, a container's heading) starts with the ink of its
  first letter on the edge, not with that letter's side bearing.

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
- Horizontal positions and advances never change. Fitting changes only the height of ink, by
  less than a pixel, so the layout of a figure does not depend on it.
- The measured ink of a line (`Run::ink`, the label's `rect` in the report) is the ink of the
  fitted outline, at the figure's own size in the scene and at the export's size in the snapped
  scene.

### Light text

Where text is lighter than what is under it, its coverage is mixed in linear light, so that it
covers what its outline covers. Dark text on light is mixed on the sRGB values as today, which
is what a browser shows for the same SVG (measured within 0.5%). The export RFC's sentence
"light text on a dark ground has its coverage raised" is replaced by this one.

### Renders

The review holds before and after pictures at 1x, 2x and 830 wide, light and dark
(`docs/studies/typography/`), made with the prototypes on the branch `proto/typography`.

## Proof obligations

Rule 3 moves ink. The kernel's theorems are conditional on the scene describing the drawing
([kernel RFC, "What the theorems do not cover"](2026-12-23-kernel-and-checker.md#what-the-theorems-do-not-cover)),
and "the measured text rectangles contain the ink" is one of the three tested links. If the
exporter fitted outlines in floating point and the scene took its rectangle from another
formula, a disagreement between the two would be a false `ok`. So this RFC proposes that the
fit is one integer function in the kernel, beside `snap`, used both for every outline point and
for the rectangle.

```rust
// tympan-kernel, module `fit`. Heights are font units above the baseline; results are
// sub-units of the grid fitted to (1024 to a unit of the scene, or to a device pixel).
pub struct Lines { pub x: i32, pub cap: i32, pub over: i32 }     // 0 < x < cap, 0 <= over
pub struct Fit { /* the lines, their fitted places, the scale as a ratio */ }

pub fn fit_lines(lines: &Lines, size: i32, upem: i32, level: bool) -> Option<Fit>;
pub fn fit(height: i32, by: &Fit) -> i32;
```

| # | Theorem | Statement |
|---|---|---|
| T8 | `fit_total` | `fit_lines` and `fit` return for every input; on sizes and heights within the admitted limits no arithmetic check fires |
| T8 | `fit_monotone` | `h1 <= h2` implies `fit h1 <= fit h2`. So the fitted box of a set of points is the fit of their lowest and highest, and the ink rectangle is exact |
| T8 | `fit_on_grid` | `fit 0 = 0`; `fit x` and `fit cap` are whole pixels; `0 < fit x < fit cap` |
| T8 | `fit_near` | `fit h` differs from the unfitted `h * size / upem` by at most half a pixel, plus the levelled overshoot, itself under half a pixel; without levelling by at most half a pixel |
| T8 | `fit_level` | with `level`, every height from `x` to `x + over` lands on `fit x`, from `cap` to `cap + over` on `fit cap`, and from `-over` to `0` on `0` |

Mutants that must each break a theorem: the nearest pixel replaced by the one below; the floor
of one pixel for the lowercase dropped; `<` for `<=` at a line, so that a height on the line
takes the slope of the wrong side; the overshoot band applied without `level`.

A lemma about `snap` that rule 1 relies on and T5 should state: at a whole ratio, a coordinate
that is a whole unit snaps to itself times the ratio, so text on whole baselines does not move
against its box at 1x, 2x or 3x (`snap_whole`).

What stays tested, not proved:

- that `tympan-text` measures the three lines from the outlines, and that `Run::ink` is the
  fitted ink (a test rasterises each letter of the kit fonts and compares);
- that the exporters apply `fit` to every point of every outline (the pixel audit: every drawn
  item's ink inside its checked rectangle, at 1x, 2x, 0.64x and 1.25x);
- the pixel assertions of "Evidence and rollout".

Rules 1, 2 and 4 prove nothing new. Rule 1 and 2 are layout, whose result the checker judges as
it does today. Rule 4 changes colours of pixels inside ink that is already checked.

## Design and boundaries

- `tympan-kernel`: the module `fit`, as above. No other kernel type changes: a label is still a
  rectangle.
- `tympan-model`: `Run` gains the lines of its cut (`Option<Lines>`), so that layout, export and
  the snapped scene fit with the same numbers. The helper that places a baseline from a box and
  a style (capitals centred, whole unit) lives here, since layout and chart both call it and
  stage crates do not depend on each other.
- `tympan-text`: measures the lines once per cut from the outlines of `x`, `H` and `o`. The
  font's OS/2 `sxHeight` is not used: Space Grotesk states 486 for an `x` that is 496 high.
  `Run::ink` is computed through `fit` at the run's own size.
- `tympan-layout`, `tympan-chart`: place baselines through the shared helper; flush-left text
  subtracts the first glyph's left bearing.
- `tympan-export`: `svg` writes one definition for each glyph of a cut at a size, with fitted
  heights (today one for each glyph of a cut); `png` and `gif` fit for the export's size;
  `snapdraw` gives a scaled run the ink of that fit. Light text is mixed through two tables of
  256 entries, computed with integers, so that the bytes do not depend on a platform's `powf`.
- No persisted format changes: not the source, not the kit, not the report's schema.

## Compatibility and reversibility

- Every SVG, PNG and GIF changes its bytes. Committed renders, goldens and the gallery sheets are
  made again, and the changelog says so. Nothing is released, so no user's committed image goes
  stale.
- A label's `rect` in `--geometry` changes by less than a unit. A figure that passed with less
  than a unit between a label's ink and its slot could report G004; none of the gallery,
  showcase, example or guide figures may, or the rule is wrong.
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
  first for every glyph at every size. This is the first open question.
- **Centre each label by its own ink.** Baselines in a row would no longer be shared.
- **Mix everything as light**, as FreeType recommends. Dark text on light would lose 11% of its
  weight (351 to 311 for one label), the favourite figures would change their look, and a PNG
  would no longer match what a browser shows for the SVG. **Keep the constant** and raise it:
  it has no value that is right at both 14 px and 26 px, since what it stands in for is a curve.
- **Stem darkening**: unnecessary once light text is mixed as light and dark text keeps the
  weight the sRGB mix gives it.

Evidence that would change the choice: figures whose lowercase looks wrong when the SVG is
enlarged; a kit font whose `x`, `H` and `o` do not represent its letters.

## Evidence and rollout

Independently safe steps, in this order (issues of the Crisp type milestone):

1. **Light text** ([#187](https://github.com/tympan-dev/tympan/issues/187)). Finish line: the
   linear-light coverage of a chosen label in the dark theme is within 15% of the light theme's,
   at 1x and at 830 wide; light-theme PNGs without light text are byte-identical.
2. **Baselines, capitals, flush text** ([#188](https://github.com/tympan-dev/tympan/issues/188)).
   Finish line: every baseline in `--geometry` is a whole unit; capitals within half a unit of
   the middle with the built-in kit and with a test kit of unequal ascent and descent; no canvas
   changes size.
3. **Fitted heights** ([#189](https://github.com/tympan-dev/tympan/issues/189)): the kernel
   function with its tests, then rasters, then the SVG. Finish line: for chosen labels at 1x, 2x,
   830 wide and 1.25x, the row at the top of the lowercase holds at least 85% of the ink of the
   row below it and no row under the baseline of a line without descenders holds ink; the pixel
   audit passes at those sizes; T8 is recorded as proved, or the issue keeps `needs-proof` and
   `docs/spec/kernel.md` says "tested".

Each step shows before and after renders at 1x and 2x (hard rule 6), with figures 05 and 10
among them, since the owner judges by those.

## Unresolved questions

- **Kernel or exporter.** Is `fit` kernel code with T8, as proposed, or exporter code tested by
  the pixel audit? The kernel's rule so far is that it sees only rectangles and never text. `fit`
  keeps to that (it maps a height to a height) but it is the first kernel function about
  letters. The cost is one more module to translate and prove; the gain is that the ink
  rectangle and the drawing cannot disagree.
- **The plain SVG.** Should the SVG carry outlines fitted for its own size? It is the output a
  README embeds, and at 1x and 2x it is visibly sharper. Enlarged, its lowercase is up to 5%
  taller than the font draws it (8.56 to 9 units at 17) and the zone above it that much lower.
  The alternative is to fit rasters only and give the SVG whole baselines alone.
- Whether a cut whose lowercase would round to more than a tenth away from its true height
  should be left unfitted at that size.

## Decision log

- 2026-12-23: Drafted from the typography and rendering review. Not accepted: the two questions
  above are costly to reverse and are left for the session that picks the work up, or the owner.
