---
rfc: "2026-12-27-sizes-and-shapes"
title: "Sizes and shapes that fit their words"
status: accepted
implementation: not-started
authors:
  - gemini-carbon
  - fable
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/389
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Sizes and shapes that fit their words

## Summary and motivation

Four default sizing and shape rules in 0.4.0 make clean sources draw awkward pictures:

1. **Boxes stretch across wide columns.** In `crates/tympan-layout/src/place.rs` (**read**), a box
   without `align` stretches horizontally to fill its column. A box labelled `"OK"` in a column
   below `"The department of long-term storage and retrieval"` draws 455 units wide with `0`
   warnings (**ran**), while peers in one row take unrelated widths (`80, 118, 178, 190`, **ran**).
2. **Sibling containers stagger.** Containers in one grid row keep their own heights and centre
   vertically (`place.rs`, **read**), leaving four containers in a row with four different tops and
   bottoms (**ran** on 17-box and 18-box architecture figures).
3. **Polygons and ovals balloon.** `BoxShape::stretches` (`crates/tympan-model/src/outline.rs`,
   **read**) returns `true` for `Diamond`, `Hexagon` and `Oval`, and `cloud::size` (`cloud.rs`,
   **read**) grows height to `4/5` of text width. In `gallery/tympan/11-kayak-out.toml` (**read**),
   `"Tide up?"` stretches to the width of `"Can you swim?"` (over `3:1` wide-to-high), and in
   decision trees (**ran**) diamonds reach `370 x 175` for one line of words.
4. **`person` and `document` clash with the kit.** `BoxShape::Person` (`outline.rs`, **read**)
   draws a 28-unit circle floating 4 units over a wide rectangular chest (`"Warden"` in
   `11-kayak-out.toml`, **read**, **taste**), and `BoxShape::Document` (`outline.rs`, **read**)
   has sharp top corners (`radius = 0` in `kits/tympan/kit.toml`) among rounded boxes.

**Decision.** Plain boxes keep their own width, snapped up to a short kit scale, and centre in
their cell; containers sharing a grid row share top and height; `diamond`, `hexagon`, `oval` and
`cloud` never stretch and fit tightly round wrapped words; `person` is redrawn as a rounded card
with an integrated bust mark, and `document` rounds its two upper corners.

Outside this decision: bottom ports on `document` and self-loops on `pill`/`oval` (#401 and #402), and cross-container alignment (#391). An issue alone is not enough because this changes
default `align` semantics, adds `widths` to `[box.<style>]` in kits, and changes every diagram's
geometry.

## Observable behaviour

```toml
[figure]
areas = """
in   dept   out
log  ok     alarm
"""

[box.in]
label = "In"
[box.dept]
label = "Long-term storage\nand retrieval"
[box.out]
label = "Out"
[box.log]
label = "Log"
[box.ok]
label = "OK"
[box.alarm]
label = "Alarm"
color = "red"
```

- **Short scale of box widths.** `[box.<style>]` in a kit takes an optional ascending list
  `widths` in even scene units (calibrated with the 830px-native scale of #393 on the specimen,
  e.g. `[80, 108, 140, 180, 232]` at 14-unit box type or `[96, 128, 160, 208, 272]` at 17-unit
  box type). A box without `width` takes the least entry of `widths` at least its own width (words,
  symbol and side padding) (or `even_up` above the last entry), respecting `min_width`. With no
  `align`, a leaf box centres horizontally at its own width instead of stretching; `align =
  "stretch"` (or `["stretch", ...]`) still fills the column. Above, `"OK"` draws at the first
  scale step (`<= 96` units), centred under `dept`.
- **Leaf box height rhythm.** Leaf boxes keep their own natural height (no longer stretched across
  a row to match an unrelated tall neighbour with a note, as `Rider app` in `08-bike-hub` was);
  containers in one grid row still share equal top and bottom.
- **Cylinder optical centering.** `[box.cylinder]` vertical padding is calibrated so labels sit
  optically centred in the open cylinder body below the top ellipse (`observatory`'s `Star
  catalogue` and `Raw frames`).
- **Containers in a row.** A container without `height` or vertical `align` defaults to vertical
  `stretch` within its row span, so containers side by side in one row share top and bottom edges.
  The spare height goes below the inner grid; its first row stays under the heading. A width asked
  by a route's demand (`Demand.boxes`) is taken as asked and is not raised to the scale.
  Leaf boxes keep `settle.rs` level-line alignment with what they join.
- **Shapes sized to words.** `BoxShape::stretches` returns `false` for `Diamond`, `Hexagon`, `Oval`
  and `Cloud` (only `Rectangle`, `Cylinder`, `Document` and `Queue` may stretch when `align =
  "stretch"` asks). `Diamond` keeps its own size (`BoxShape::size`, 2 to 1). It no longer stretches,
  and the equal heights of one column are not applied where they would make a diamond wider than 2.2
  to 1. Further, `cloud::size` caps height growth at `2 * h + 16` units so wide labels do not
  balloon height.
- **`document` and `person`.** `[box.document]` sets `radius = 8` in `kits/tympan/kit.toml`, and
  `BoxShape::Document` rounds its upper-left and upper-right corners by `radius` (clamped to a
  quarter of width and height). `BoxShape::Person` draws a rounded rectangle (`radius = 8`,
  `headroom = 0`) with a centred 20-unit head-and-shoulders outline emblem in its upper band above
  the caption (`padding = [38, 20, 14, 20]`), keeping card proportions at every label width.

## Proof obligations

**No kernel change and no new theorem.** Every box remains a `Role::Box` `Rect` with its caption
`Role::Label` inside `slot`. For `Diamond`, `BoxShape::holds` (`outline.rs`) continues to enforce
`w * tall + h * wide <= wide * tall` in exact integers so no caption corner touches the slanted
outline. `corners::crossed` (`K009`) and `tests/audit/tests/pixels.rs` verify that rounded
`document` corners and the `person` emblem paint strictly inside `rect` and clear of text.

## Design and boundaries

- `tympan-model`: `BoxStyle` (`kit.rs`) gains `pub widths: Vec<i32>`. `outline.rs` updates
  `BoxShape::stretches`,  `BoxShape::headroom` (`Person` becomes `0`),
  `BoxShape::span` and `BoxShape::paint` (`Document` takes `radius: i32`; `Person` paints card +
  bust emblem). `cloud.rs` tightens `for_words` in `cloud::size`.
- `tympan-kit`: `read.rs` reads `widths` (even positive integers, sorted, or K005);
  `kits/tympan/kit.toml` sets `widths` on `[box.plain]` and `radius = 8` on `[box.document]`;
  `schema/kit-v1.json` updates.
- `tympan-layout`: `place.rs` applies `style.widths` when `decl.width` is `None`, changes the
  default horizontal alignment of non-container boxes from `Align::Stretch` to `Align::Center`,
  and defaults containers without vertical `align` to `Align::Stretch`.

## Compatibility and reversibility

Output bytes and `--geometry` rectangles change for almost every diagram (permitted before 1.0 by
P18, amending the `source-and-kit` RFC's default `stretch` sentence and P17's `#264` diamond
widening rule). An author who wants a column-filling box writes `align = "stretch"`; a kit that
sets `widths = []` disables quantized widths.

## Alternatives

- **Keep column `stretch` and warn when words fill under a fifth of a box.** Lost: it turns a bad
  default into manual `align = "center"` boilerplate on nearly every two-row diagram.
- **Keep `person` as a body silhouette with a larger head.** Lost: any two-line note widens the
  body while the head cannot grow without towering over the row (`headroom`). An emblem inside a
  card scales cleanly at every text length, like `[symbol.*]`.
- **Unquantized natural widths.** Lost: neighbouring boxes with 5, 7 and 8 letters differ by a few
  pixels and look mis-measured rather than designed.

## Evidence and rollout

1. **Shapes** (`tympan-model`, `kits/tympan/kit.toml`): non-stretching `Diamond`/`Hexagon`/`Oval`,
   tighter `Cloud` sizing, rounded `Document` top corners, redrawn `Person`, and
   `outline.rs` containment sweep tests.
2. **Box widths and container alignment** (`tympan-kit`, `tympan-layout`, `docs/guide.md`):
   `widths` scale in `kit.toml`, centred default box alignment, row-shared container heights, and
   regenerated gallery and showcase renders at 1x and 2x.

**Order.** Before "Alignment by relation": both change the default of containers in `place.rs`.

**Finish line:** `"OK"` in the two-row fixture above is at most 96 units wide; diamonds in
`11-kayak-out.toml` and tree fixtures are at most 2.2 to 1; sibling container tops are equal in the
fixtures `arch-17` and `newsroom-18`, committed under `crates/tympan-engine/tests/fixtures/` by the
first pull request that needs them (neither is a held-out brief).

## Unresolved questions

None. The scale applies to `plain`, `cylinder` and `document`, so that peers of different kinds in
one row are equal; a kit may leave it out.

## Decision log

- 2026-12-27: Drafted by `gemini-carbon` and `fable` from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
- 2026-12-27: Coordinated with the 830px-native scale in `2026-12-27-the-look`, added natural
  leaf-box height rhythm (fixing `08-bike-hub` stretching) and cylinder body optical centring,
  with owner approval (`gemini-neon`).
