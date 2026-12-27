---
rfc: "2026-12-27-check-at-the-shown-size"
title: "Check at the size it will be shown, in every theme"
status: accepted
implementation: complete
authors:
  - fable
  - gemini-carbon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/384
milestone: "0.5.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Check at the size it will be shown, in every theme

## Summary and motivation

**Decision.** `check` judges the figure as it will be published, not only as it was placed:

1. It snaps the figure to the pixels of the width it is shown at and runs there every check
   that `render` runs: `target.width_px`, or `--width`, or 830 when neither is stated.
2. All text counts as type that can be too small, container headings and table keys included.
3. A figure narrower than the page is not enlarged, unless `--upscale` asks.
4. Geometry and snapping are judged for every theme of the kit, so that `md render` cannot fail
   in a theme `check` did not look at.

**Problem.** `ok` from `check` does not promise that `render` will write a file.

**Evidence.**

- **Ran.** This figure states its page and passes `check`; `render` at that same width fails:

  ```toml carpark.toml
  [figure]
  title = "Paying at the car park"
  target = { width_px = 300 }

  [sequence]
  lifelines = ["driver", "gate", "bank"]
  steps = '''
  driver -> gate: ticket
  gate -> bank: charge two crowns
  alt the bank says yes
    bank --> gate: paid
    gate --> driver: barrier up
  else it says no
    bank --> gate: refused
    gate --> driver: pay at the desk
  end
  '''
  ```

  ```console
  $ tympan check carpark.toml --format text
  carpark.toml: ok, 0 error(s), 0 warning(s), canvas 448 x 555
  $ tympan render carpark.toml -o carpark.png --width 300 --format text
  carpark.toml: failed, 1 error(s), 0 warning(s), canvas 448 x 555
  error X002 snapping-finding at carpark.toml:10:1
    At 300 x 372 pixels, snapping to whole pixels makes a G013 finding: the words of
    alt.the-bank-says-yes meets a line of the sequence. It passes 337 pixels wide.
  ```

- **Ran, by the moderator of the review.** Over some sixty passing figures at seven widths from
  400 to 1200, X002 appeared for eleven, only at 700 or less. A real hole, rare at 830.
- **Read.** `Want::ReportOnly` takes no part of `raster::snap`; `meets::heads` (a head on its own
  line), `meets::symbols`, `meets::corners` and `raster::merged` are called only from
  `raster::attempt` (`crates/tympan-engine/src/raster.rs`).
- **Read.** W005 measures `taste::smallest(figure, placed, false)`, which leaves headings and
  keys out, against `PAGE = 1000` (`crates/tympan-engine/src/taste.rs`). W014 and G011 pass
  `true`. So a figure without a `target` may have headings under 8 pixels at 830 and no finding.
- **Read.** `gallery/tympan/03-museum-ticket.toml` has a canvas 506 wide and is published 830
  wide: its box type is 1.6 times that of its neighbours on the page.

**Outside.** Wrapping, which is what lets a figure meet its width, is its own RFC. Moving the
snapped checks into the kernel is the kernel RFC. No rule here is about how a figure reads.

## Observable behaviour

- `tympan check FIGURE --width PX [--scale N]` is accepted (today, **ran**: exit 2, "'--width'
  is not an option of 'check'"). Without it the width is `target.width_px`; without that, 830.
  A figure whose canvas is narrower is judged at its own width, as it is drawn (point 3).
- The X002 that `render` gives is given by `check`, with the same words, subjects and the width
  at which the figure passes. The exit status is then 1. For `carpark.toml` above, `check`
  alone says what `render` said.
- Small type: one rule for every text, W014, at 830 where no width is stated, with the kit's
  `min_px` as the floor. W005 is retired: its code stays in the catalogue, unused (hard rule 7).
- `render -o x.png` with no `--width` draws at one pixel to a unit, as today. `--width PX` wider
  than the canvas draws the canvas at its own size and is reported: "the figure is 506 wide; it
  was not enlarged to 830: add --upscale". For `format=png` markers,
  `tympan_engine::markdown::block` takes the drawn pixel width before `scale`
  (`png.width.min(natural_width)`, unless `upscale=true` is in the marker) and writes
  `width="<drawn>"` on `<img>` in both `md render` and `md check`; SVG markers keep no `<img>`
  `width` attribute because `<svg width="...">` already carries the natural width.
- Themes: the report's verdict covers every theme of the kit. A finding that holds in one theme
  only names it ("in the dark theme"), as W002 does now. `--theme` still chooses which theme is
  drawn and whose contrast line is printed first.

## Proof obligations

No kernel function changes, so no theorem is owed. The snapped scene is already checked by the
proved `check` inside `raster::attempt`; this RFC only calls that path from another place. The
unproved parts stay as they are and are named: `meets::heads`, `meets::symbols`,
`meets::corners` and `raster::merged`. Their move into the kernel, with theorems, belongs to the
RFC "The kernel takes the settled collision rules". Rounding stays outward (hard rule 2): the
judged width is rounded as `render` rounds it, by the same function.

## Design and boundaries

- **Engine.** `pipeline.rs` gains a judged size for `Want::ReportOnly`: the same call to
  `raster::snap` that `Want::Png` makes, with the drawing thrown away. `Options` carries the
  requested size (see the implementation note below). `taste::small_type` is removed; `taste::screen` and
  `pipeline::narrow` call `legible::small` (`W014`, `kit.min_px`, all `TypeKind`s) using `width_px`,
  `--width`, or default `830` clamped to `natural_width`. Under P18, an `[[allow]]` naming `W005`
  gets a tried fix rewriting it to `W014` (or removing it when `W014` does not fire);
  `tauten-persisted.lock` is updated for `Report.judged`.
- **Themes.** A theme changes colours (`docs/spec/kit.md`) and, under `2026-12-27-the-look.md`, dark
  SVG outline ink bounds (`Run::ink`) while keeping box positions stable. `pipeline.rs` runs
  `judged` and `raster::snap` for every theme in `kit.themes` (reusing `kit_of` per theme), tagging
  any finding unique to another theme with `'in the <theme> theme'`. What differs is what the
  exporters
  draw (a dark PNG's text is up to a third heavier, says the guide), so the snapped check, the
  pixel audit and the contrast run once for each theme, and layout once.
- **Engine.** `Want::Png`, `Want::Gif`, `Want::SnappedSvg` and `Bare` carry `upscale: bool`, and
  `raster::snap` (`crates/tympan-engine/src/raster.rs:46`) clamps `width` to
  `asked.min(natural_width(placed))` before multiplying by `scale` when `!upscale` (plain
  `Want::Svg` is already natural width). Clamping emits no `Diagnostic` (so `--deny-warnings` stays
  0); `Artifact` records `clamped_from: Option<Units>` and `human.rs` prints the note.
- **CLI.** `args.rs` accepts `--width` and `--scale` for `check` (its test that asserts the
  refusal is turned round) and `--upscale` for `render` and `md render`.
- **Report.** `tympan.report/v1` gains `judged`: a list of `{width_px, scale, theme, ok}`. It
  only gains keys (P18).

## Compatibility and reversibility

- A figure that passed `check` and would have failed `render` at its stated width now fails
  `check`. That moves a failure earlier; it adds none.
- A figure with no `target` is judged at 830, not at 1000 and not only by its labels. Some
  gallery figures will warn (`gallery/showcase/bakery.toml` has headings of 7.7 pixels at 830,
  run by the moderator). They get a `target`, a narrower canvas, or the warning.
- `render --width` on a narrow figure writes a smaller file than before. Scripts that relied on
  enlargement add `--upscale`. PNG bytes of such renders change; SVG bytes do not.

## Alternatives

- **Leave `check` alone and tell agents to run `render`.** It lost: the vision is that passing
  validation is enough, and `md render` in a second theme is a second place to fail.
- **Snap at every width from 400 to 1600 in `check`.** Sound for any page. It lost on cost and
  because a figure is published at one width, which `--width` or `target` names.

## Evidence and rollout

1. **Small type counts every text, page 830.** `taste.rs`; fixtures; the gallery's reports
   refreshed. Lands alone.
2. **`check` snaps.** `pipeline.rs`, `args.rs`, `command.rs`; `carpark.toml` as a fixture; a
   test over the gallery and fixtures that `check` and `render` agree at 600, 830 and 1200.
3. **No enlargement.** `tympan-export`, `markdown.rs`; the gallery rendered again; before and
   after at 1x and 2x (hard rule 6).
4. **Every theme.** The audit that scenes are equal across themes; the snapped check per theme.
   Each step updates the guide, the specs, the catalogue and the CHANGELOG. Fixtures: the
   figure above; one 506 wide rendered at 830; a 12-unit heading on a canvas 1290 wide.

**Implementation, step 2.** One width per run: `Options.want` carries `Want::Check` with the
optional width, scale and plan request. `Want::ReportOnly` and `Want::Plan` use the page and
scale 1. A fractional page is rounded like a PNG's natural width (nearest, ties up, at least one)
before scaling. `judged` is a list for themes, with `width_px` before scaling and `ok` for the
snap itself. It is omitted when no snap was attempted. For now, a width larger than the canvas
still enlarges it, as for `render`; step 3 changes both together. Step 4 extends the check from
the selected theme to every theme.

**Implementation, step 3.** Fit the page once in `Want::grid` with `PngOptions::fit` before
snapping, so the report, chart warnings, tried edits and export use the same grid. The optional
`clamped_from` is a whole pixel count (`u32`, like `--width`), not fixed-point `Units`, which
would overflow for large page widths. `check` and `md check` accept `--upscale` too, to reproduce
the rendering request. The marker's explicit `upscale=true` or `upscale=false` wins. Capped PNG
requests have a distinct stamp so an old, enlarged file cannot count as current.

**Implementation, step 4.** A theme's `Placed` contains the resolved colours, not references
back to roles. The same geometry does not guarantee the same result: `light-only.toml` can be
placed in light, but its colour role is missing in dark. So instead of assuming that one
placement serves the kit, reuse each placement needed for contrast for that theme's geometry
check and snap. Keep only the selected snapped drawing. This is one layout per theme, not one
for the whole kit. `tests/audit/tests/themes.rs` compares the actual kernel scenes before and
after snapping, not the report summaries. An image made for several themes has only one row
per theme in `judged` and `contrast`. A single-theme render checks the others too.

**Order.** Step 1 first of all the set: other finish lines read its verdict.

**Finish line**: no figure of the gallery or the benchmark passes `check` and
fails `render` at its width; figure 03 is drawn 506 wide.

## Unresolved questions

None. A figure without a `target` is judged at 830. Small type without a `target` stays a warning
until wrapping is the default. Layout runs for each theme only where a kit's themes differ in text
ink.

## Decision log

- 2026-12-27: drafted from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
