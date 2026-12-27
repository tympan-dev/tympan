---
rfc: "2026-12-27-words-wrap"
title: "Words wrap: balanced line breaking by default at a kit measure"
status: accepted
implementation: not-started
authors:
  - gemini-carbon
  - fable
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/388
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Words wrap: balanced line breaking by default at a kit measure

## Summary and motivation

Today Tympan never breaks a line unless the author writes `\n` (`docs/guide.md`, **read**). A long
label stretches its box, column or gap until the canvas shrinks below readable type at 830 pixels
(`W014`, `W005`) or overflows a fixed size (`G004`). `crates/tympan-engine/src/wrap.rs` (**read**)
already breaks labels into even lines, but only as a repair after a check has failed.

The cost shows in both shipped and fresh figures:

- In `gallery/tympan/09-seed-library.toml` and `gallery/showcase/waterworks.toml` (**read**), every
  two-line box label and footnote carries hand-placed `\n` breaks.
- `docs/guide.md` (**read**) teaches a four-step recipe—`check --geometry`, read `column_gaps`, pin
  `column_gap`, add `\n`—just to lengthen one edge label without moving neighbouring columns.
- In a blind 17-box architecture trial (**ran**), curing `W014` at 830 pixels took seven manual
  `\n` edits across labels and notes.

**Decision.** Every text role in a kit may state a `wrap_width` in scene units. Any text without an
explicit `\n` whose shaped line is wider than `wrap_width` is broken automatically at spaces into
the fewest balanced lines that fit `wrap_width`, through `tympan_model::breaks::balanced`
(`crates/tympan-model/src/breaks.rs`, **read**). Writing `\n` in a text, or `wrap = false` on the
figure, box or edge, leaves lines as written.

Outside this decision: hyphenation, cutting a single word wider than `wrap_width`, scripts without
word spaces (`#45`), and `table` row specifications. An issue alone is not enough because this adds
`wrap` to the figure format, `wrap_width` to the kit format, and changes default track widths.

## Observable behaviour

```toml
[figure]
title = "A seed library"
alt = "Donations are cleaned, tested and stored; weak lots go to garden plots and return."
areas = """
desk  clean  test   store
.     .      plots  .
"""

[box.desk]
label = "Donation reception desk"
color = "blue"

[box.clean]
label = "Drying and cleaning room"

[box.test]
label = "Germination test bench"

[box.store]
label = "Long-term cold store"
shape = "cylinder"
color = "jade"

[box.plots]
label = "Community garden plots"
color = "orange"

[[edge]]
from = "desk"
to = "clean"
label = "logs each packet"

[[edge]]
from = "plots"
to = "desk"
label = "returns freshly grown seed"
lane = "below"
wrap = false
```

- **Kit measure.** `[text.<role>]` takes an optional `wrap_width` in scene units (above 0). The
  built-in kit calibrates `[text.box]` and `[text.note]` to the penultimate entry of `[box.plain]`'s
  `widths` scale minus side padding (coordinated with #389 and #393's 830px-native scale, e.g.
  `148` at 14-unit type / `168` at 17-unit type), `[text.edge]` at ~`120`–`136`, `[text.title]` at
  `720`, and `[text.group]` none (container headings stay on one line unless broken by `\n`). A
  `shape = "text"` box with `text = "note"` and no stated `width` wraps at `560`.
- **Fixed boxes.** Where a `[box.<id>]` states `width`, its wrap measure is the room left inside
  its border, side padding and symbol, if that room is narrower than the text role's `wrap_width`.
- **Choosing breaks.** If the single line's unfitted advance is at most the measure, or the string
  already contains `\n`, or `wrap = false` applies, nothing is broken. Otherwise `breaks::balanced`
  is asked for `1` to `4` breaks: the least count whose widest line fits the measure is taken, or
  the narrowest of the four when none fits (for example, a long compound word). Spaces inside
  `$...$` formulas (when `math = true`) and inside `` `...` `` code spans are never broken. A break
  may fall inside a bold or italic span. A fix that writes `\n` into the source closes the span
  before the break and opens it after.
- **Overrides.** `wrap = false` on `[figure]` turns automatic wrapping off for the whole figure;
  `wrap = true | false` on `[box.<id>]` (for its `label` and `note`) or `[[edge]]` (for its
  `label`, `from_label` and `to_label`) overrides `[figure]`.
- **Timelines and sequences.** A timeline's span label is placed as the issue "a bar too short for
  its words" says; this RFC adds only that a label set beside its bar wraps at
  `text.edge.wrap_width`. Sequence message words wrap at `text.edge`.
- **Diagnostics.** `wrap.rs` in `tympan-engine` stays active as a tried fix when a figure remains
  too wide for `target.width_px` (`W014`, `G011`) or a fixed gap (`G004`) even after default
  wrapping, or when `wrap = false` was set.

## Proof obligations

**No kernel change and no new theorem.** Wrapping replaces ASCII spaces with `\n` before layout
places lines into `Caption` (`crates/tympan-layout/src/block.rs`, **read**). Every line's `Run` is
shaped, fitted (`T8`, `fit`) and rounded outward as today, and the kernel checks the resulting
`Role::Label` `rect` and `slot` under `G001` to `G008`. Bounds on work hold by `breaks::MAX_SPACES`
(48) and `breaks::MAX_BYTES` (400). Pixel containment stays audited by `tests/audit/tests/pixels.rs`.

## Design and boundaries

- `tympan-model`: `TextStyle` (`kit.rs`) gains `pub wrap_width: Option<i32>`. `FigureParts`,
  `BoxDecl` and `EdgeDecl` (`figure.rs`) gain `pub wrap: Option<Located<bool>>`. `breaks.rs` gains
  `pub fn wrap_to(text: &str, math: bool, limit: i32, width: &mut dyn FnMut(&str) -> Option<i32>) ->
  String`,
  using `balanced` up to 4 breaks.
- `tympan-kit`: `read.rs` parses `wrap_width` on `[text.<role>]`; `kits/tympan/kit.toml` sets the
  built-in measures; `schema/kit-v1.json` and `docs/spec/kit.md` record the key.
- `tympan-source`: `structure.rs`, `boxes.rs` and `edges.rs` read `wrap`; `schema/figure-v1.json`
  and `docs/spec/figure.md` record it.
- `tympan-layout`, `tympan-sequence`, `tympan-chart`: call `breaks::wrap_to` before
  `Measure::shape_lines`. No stage crate depends on another.

## Compatibility and reversibility

Figures whose labels already hold `\n`, or are shorter than `wrap_width`, produce byte-identical
output. Figures with long single-line labels break onto two or three lines and become narrower
(permitted before 1.0 by P18). Setting `wrap = false` in `[figure]` restores 0.4.0 layout in one
line. Undoing the feature later means removing `wrap` and `wrap_width` before 1.0 freezes syntax.

## Alternatives

- **Measure in characters (`18` to `22` letters).** Lost: proportional glyphs vary three-to-one in
  width (`"iiii"` against `"MMMM"`), and math commands count characters that are not drawn. Scene
  units match how boxes, gaps and kits are sized.
- **Greedy first-fit breaking.** Lost: in a centred box label, `" Validation of incoming / orders"`
  looks ragged beside `"Validation of / incoming orders"`; `breaks::balanced` already exists and
  minimises maximum width, then squared slack.
- **Keep wrapping only as a post-failure fix.** Lost: `W014` fires only once the whole figure has
  shrunk below the floor, and one wide box stretches its column silently without failing.

## Evidence and rollout

1. **Model, kit and source** (`tympan-model`, `tympan-kit`, `tympan-source`): `wrap_width`, `wrap`,
   `breaks::wrap_to` unit tests (keeping `\n`, respecting `$...$`, respecting `MAX_SPACES`), and JSON
   Schemas, with `wrap_width` unset so existing goldens stay unchanged in PR 1.
2. **Stages, built-in kit and guide** (`tympan-layout`, `tympan-sequence`, `tympan-chart`,
   `kits/tympan/kit.toml`, `docs/guide.md`): wire `wrap_to`, set the kit measures, delete the
   gap-pinning recipe from `docs/guide.md`, remove hand `\n` breaks from `09-seed-library.toml` and
   `waterworks.toml`, and refresh committed renders.

**Order.** After step 1 of "Check at the size it will be shown", whose verdict at 830 the finish
line reads.

**Finish line:** `gallery/tympan/09-seed-library.toml`, `gallery/showcase/waterworks.toml`, and the
fixtures `arch-17` and `newsroom-18`, committed under `crates/tympan-engine/tests/fixtures/` by the
first pull request that needs them (neither is a held-out brief) pass `check` at 830 pixels, as
"Check at the size it will be shown" judges it, with no hand `\n` breaks and no `W014`.

## Unresolved questions

None. The measures 168 and 136 are first values: the pull request that sets them shows the gallery
at 1x and 830 pixels, and a step wider (232, the entry 272 of the scale) beside it.

## Decision log

- 2026-12-27: Drafted by `gemini-carbon` and `fable` from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
- 2026-12-27: Coordinated `wrap_width` defaults with the 830px-native kit scale in #393 and #389,
  with owner approval (`gemini-neon`).
