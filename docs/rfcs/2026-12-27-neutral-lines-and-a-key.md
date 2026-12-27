---
rfc: "2026-12-27-neutral-lines-and-a-key"
title: "Neutral lines, stated edge colour, uniform forks and a figure key"
status: accepted
implementation: not-started
authors:
  - gemini-carbon
  - fable
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/387
milestone: "0.5.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Neutral lines, stated edge colour, uniform forks and a figure key

## Summary and motivation

In 0.4.0, `edge_color` (`crates/tympan-layout/src/route.rs`, **read**) gives every edge without
`color` the hue of the box it enters. Three faults follow:

1. **Unasked emphasis.** In `gallery/tympan/10-ferry-terminal.toml` (**read**), 20 edges paint in
   five hues that carry no edge meaning. In a pipeline where only `"Roast"` is `orange`, both lines
   entering `"Roast"` turn orange while the rest stay grey (**ran**).
2. **Broken tree forks.** `fork::find` (`crates/tympan-layout/src/fork.rs`, **read**)
   refuses to share a stem when labelled branches differ in colour unless `from` is a `diamond`.
   In `gallery/showcase/birds.toml` (**read**), the hexagon decisions needed 18 hand-set `trunk`
   and `from_port` lines; without them (**ran**), three of four decisions fail to fork cleanly, and
   with `trunk` the horizontal bar turns from grey to blue mid-run!
3. **Unexplained colour.** Once colour is reserved for meaning (`gallery/showcase/roofgarden.toml`,
   **read**), the reader needs a small legend (`#332`), checked so it never drifts from the drawing.

**Decision.** Edges default to the theme's `neutral` (`slate`) unless `[[edge]]` states `color` or
`[figure]` states `edge_color`; `fork::find` gives every shape what the `diamond` has today, forks
every eligible one-to-many (spanning tree parents included), paints the whole distributor bar in one
colour, and puts branch labels on the drops; `[[key]]` adds a checked legend whose unused entries
fail validation.

Outside this decision: hue-count reading warnings (#392) and chart series legends (not planned). An issue alone is not enough because this reverses the default edge-colour rule, changes
fork routing, and adds `edge_color` and `[[key]]` to the source format.

## Observable behaviour

```toml
[figure]
title = "Roasting a batch"
alt = "Beans are sorted, roasted and tasted; dark batches adjust the profile."
areas = """
sort  roast    taste  pack
.     profile  .      .
"""

[box.sort]
label = "Sort"
[box.roast]
label = "Roast"
color = "orange"
[box.profile]
label = "Profile"
border = "dashed"
[box.taste]
label = "Taste?"
shape = "hexagon"
[box.pack]
label = "Pack"
color = "jade"

[[edge]]
from = "sort"
to = "roast"
[[edge]]
from = "roast"
to = "taste"
[[edge]]
from = "taste"
to = "pack"
label = "good"
[[edge]]
from = "taste"
to = "profile"
label = "too dark"
color = "red"
style = "dashed"
[[edge]]
from = "profile"
to = "roast"
style = "dashed"

[[key]]
color = "orange"
label = "heated stage"
[[key]]
color = "red"
style = "dashed"
label = "rework"
[[key]]
border = "dashed"
label = "updated on rework"
```

- **Neutral edges by default.** Without `color` on `[[edge]]`, the line and its label use
  `kit.neutral` (`slate`). `[figure]` accepts `edge_color = "neutral"` (default), `"target"`
  (0.4.0's rule: the `to` box's colour) or `"source"` (the `from` box's colour). A table row's `->`
  reference follows `[figure]`'s `edge_color`.
- **Uniform forks.** `fork::find` (`fork.rs`): edges from one box to targets beyond one side
  starting in one row (or column) fork whenever they share style and heads. The `Diamond` special
  case becomes the rule for every shape: labelled edges in different colours fork too, the stem and
  the bar are painted in `kit.neutral`, and each drop has its own colour and label. Where a spanning
  parent covers its children (`beside == true`,
  `route.rs`) and has two or more children in that row, it still forks from its middle rather
  than dropping off-centre vertical lines. When edges share an explicit `trunk` with different
  `color`s, the shared stem and the *entire* horizontal (or vertical) distributor bar up to each
  child's turn paint in `kit.neutral.line`; each branch's own hue and label stand on its drop leg.
- **The figure key (`[[key]]`).** An ordered array of tables on diagrams of boxes. Each `[[key]]`
  requires `label` and at least one of `color` (a colour role or `[colors]` name), `style`
  (`"solid"`, `"dashed"`, `"dotted"`, `"thick"`), `border` (`"dashed"`, `"dotted"`, `"thick"`) or
  `shape` (any `BoxShape` except `"text"`). `style` draws a short line sample; the others draw a
  small box swatch, placed in a quiet horizontal row below the grid, flush left with the margin. The
  row breaks into as many rows as keep it within the grid's width; the key never widens the canvas.
- **Checked against what is drawn.** A `[[key]]` entry that matches no drawn box (for `border`,
  `shape`, or `color` without `style`) and no drawn edge (for `style`, or `color` with `style`) is
  refused with a new A code (`unused-key`, exit 1), with removing the `[[key]]` table offered as a
  tried fix—the same discipline `A001` holds for `[[allow]]`. `tympan fix` lists this removal under
  `applied` like any other; it is not exempt.

## Proof obligations

**No kernel change and no new theorem.** Colours are unknown to `tympan-kernel`. Fork stems and
distributor legs remain axis-aligned `Role::Segment` items sharing a `trunk` id under `G006` to
`G009`. Each swatch and label of `[[key]]` is added to `Scene` (`Role::Box`, `Role::Segment` or
`Role::Label`) inside `canvas`, so `G001` to `G008`, `W002` contrast and `tests/audit` judge them.

## Design and boundaries

- `tympan-model`: `FigureParts` (`figure.rs`) gains `pub edge_color: Option<Located<EdgeColor>>`
  (`Neutral`, `Target`, `Source`) and `pub key: Vec<KeyDecl>`. `OpKind::Route` (`drawing.rs`)
  widens `Stem` so neutral painting covers the distributor bar up to the last branch turn.
- `tympan-source`: parses `edge_color` in `structure.rs` and `[[key]]` tables (S003/S013 on empty
  criteria or `[[key]]` beside `[chart.*]`/`[sequence]`); updates `schema/figure-v1.json`.
- `tympan-layout`: `edge_color` (`route.rs`) defaults to `kit.neutral`; `fork.rs` drops `decides`
  and forks labelled edges of different colours from every shape, forks spanning tree parents, and
  `labels.rs` places fork labels on drop legs; `place.rs`
  and `draw.rs` lay out the `[[key]]` band below the grid.
- `tympan-engine`: checks every `KeyDecl` against placed boxes and edges, emits the new A code with
  its removal fix (`fixes.rs`), and emits `box`/`line`/`text` steps for `[[key]]` in `plan.rs`.

## Compatibility and reversibility

Every diagram without explicit edge `color` changes its lines from target hues to `slate` (P18).
Adding `edge_color = "target"` to `[figure]` restores 0.4.0 colouring in one line. Figures without
`[[key]]` pay no space.

## Alternatives

- **Keep `edge_color = "target"` and warn when more than four hues appear.** Lost: even in a
  two-hue figure, colouring an incoming line orange because it enters `"Roast"` implies the *flow*
  is special when only the *box* is.
- **Generate the key automatically from color role names.** Lost: the kit knows `"orange"`, not
  `"heated stage"`; an unstated key would write meaningless colour words.

## Evidence and rollout

1. **Neutral edges and uniform forks** (`tympan-model`, `tympan-source`, `tympan-layout`):
   `edge_color`, neutral default, `fork.rs` and distributor-bar colouring, drop-leg labels,
   removing the 18 `trunk`/`from_port` lines from `gallery/showcase/birds.toml`, and updating
   gallery renders where colour on a back/error edge should now be stated explicitly.
2. **`[[key]]` and unused-key check** (`tympan-model`, `tympan-source`, `tympan-layout`,
   `tympan-engine`, `docs/guide.md`): `[[key]]` layout, the new A code + tried fix, `--plan` steps,
   and showcase updates (`roofgarden.toml`).

**Order.** None of the other RFCs must land first. The key was asked for by users (#332) and may
land in the same release.

**Finish line:** `gallery/showcase/birds.toml` without its 18 hand-set lines draws as well as the
shipped figure, every coloured line in the gallery has its reason in the source, and a `[[key]]`
row naming nothing drawn is refused with exit status 1.

## Unresolved questions

None. A table row's `->` line follows the figure's `edge_color`, as every edge does.

## Decision log

- 2026-12-27: Drafted by `gemini-carbon` and `fable` from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
