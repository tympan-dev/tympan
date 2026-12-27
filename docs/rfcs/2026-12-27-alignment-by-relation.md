---
rfc: "2026-12-27-alignment-by-relation"
title: "Alignment by relation, not by pixel"
status: accepted
implementation: not-started
authors:
  - fable
  - gemini-carbon
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/391
milestone: "0.7.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Alignment by relation, not by pixel

## Summary and motivation

**Decision.** A figure can say that a box lines up with another box, also across containers,
and the engine keeps that true through every later edit. The fixes of W006 (a needless bend)
and W017 (a line off a box's middle) write the relation, never an `offset` in units. Two
designs can carry it: a key on the box (`align_with`) and tracks shared between a container and
its parent. This RFC states both, prototypes both on the same figures, and accepts the smaller
one that meets the finish line.

**Problem.** Each container sizes its own grid (`GridDemand`, one for each grid, in
`crates/tympan-layout/src/grid.rs`, **read**). Boxes in different containers share no column or
row line. A straight line between them is got by a hand-measured `offset`: a coordinate, which
the next edit of a label makes wrong.

**Evidence.**

- **Read.** `gallery/showcase/observatory.toml`, the figure at the head of the README, has
  five `offset`s (`[36, 11]`, `[0, 104]`, `[12, 0]`, `[168, 0]`, `[-171, 0]`) and four
  `min_height`s. The guide says "You never give coordinates".
- **Ran.** That file without its `offset` and `min_height` lines: `ok`, 2 warnings. Four edges
  that were one leg have three (`people>requests`, `scheduler>scope`, `camera>frames`,
  `catalogue>people`). Two are warned of, and the cure offered is a number: "Set offset =
  [0, -84] on box 'people': tried, ok", "Set offset = [168, 0] on box 'frames'". Two are silent.
- **Ran.** The shipped file with "Scheduler" renamed "Night-sky target scheduler": `ok`, and
  `--before` says "rerouted camera>frames: takes another path: 3 leg(s), before 1", and the
  same of `catalogue>people`. The offsets no longer fit.
- **Ran.** The smallest case: `ok, 0 error(s), 0 warning(s)`. The line is straight only because
  it leaves "Full frames" 45 units right of its middle (middle at x 283, line at 328):

  ```toml hive.toml
  [figure]
  areas = """
  yard
  shed
  """
  [box]
  yard = { label = "Bee yard", heading = "nw", areas = "hives frames" }
  shed = { label = "Honey shed", heading = "nw", areas = "jars spinner" }
  hives = { label = "Hives" }
  frames = { label = "Full frames" }
  jars = { label = "Jars on the shelf" }
  spinner = { label = "Spinner" }
  [[edge]]
  from = "frames"
  to = "spinner"
  ```

- **Read, by the moderator of the review.** In the observatory figure `archive` spans three
  outer columns and has three inner ones: shared tracks could place two of its boxes. `desk`
  has two inner columns in one outer column: shared tracks cannot put `reducer` under
  `scheduler`. Shared tracks cure at most two of the five offsets.

**Outside.** Choosing cells (the arranger's RFC). Peers of equal size and containers of equal
top and height ("Sizes and shapes that fit their words"). `offset` stays, as the last resort.

## Observable behaviour

**Design A, a key on the box** (proposed; not read by 0.4.0):

```toml
[box.spinner]
label = "Spinner"
align_with = { x = "frames" }     # its middle stands under the middle of 'frames'
```

- `{ x = "id" }`: the two boxes have the same middle across. `{ y = "id" }`: the same middle
  down. Both may be stated, naming different boxes.
- Relations are resolved in topological order from the named target outward. The box moves inside
  its cell if there is room; if its enclosing container is not stretched on that axis and has room
  in its own parent cell, the container moves there first; only what remains grows the tracks before
  or after the box in its grid. The named box does not move for it.
- Not together with `offset`, nor with `align` on that axis: an S error that names the line to
  delete. A cycle, or two relations that cannot both hold, is an S error that names them. A
  relation that pushes a box out of its container is the G002 it would be, with "set here:
  align_with on 'spinner'".

**Design B, shared tracks** (proposed):

```toml
[box.shed]
label = "Honey shed"
areas = "jars spinner"
tracks = "shared"                 # its two columns are the two columns it spans outside
```

- A container that spans `k` columns of its parent and has `k` inner columns takes the
  parent's column lines; likewise rows; `"columns"` or `"rows"` shares one axis. Another count
  is an S error. Its padding and heading are added to the first and last shared track.

**In both designs.**

- W006 and W017 offer the relation: "Set align_with = { y = \"requests\" } on box 'people':
  tried, ok". A new W code reports an `offset` on a box whose line would be straight with a
  relation, with the rewrite as a tried fix.
- With nothing stated, `settle` does across containers what it does inside one grid today: a
  box with room in its cell moves into line with the box it is joined to. This is free
  alignment: it changes no track size.

## Proof obligations

No kernel rule changes. `size_tracks` (T4) is called with larger demands, which its theorem
covers. The placed figure is checked as any other, so a relation that cannot hold is a finding,
not a wrong `ok`. Tested, not proved: a stated relation holds in the placed scene to the sub-unit.

## Design and boundaries

- **`tympan-model`**: `BoxDecl` gains the relation (A) or the container's flag (B); the figure
  schema gains the key. **`tympan-source`** reads and refuses as above; `diff.rs` already compares
  the keys of a box, whatever they are.
- **`tympan-layout`**: `settle.rs` owns free alignment and today moves a box "only up and down
  within its cell" in one grid; it learns the other axis and the other grid. Design A adds a
  pass after track sizing that raises `Demand` and sizes again, at most once for each relation.
  Design B changes `grid.rs`: a shared grid has no tracks of its own and hands its demands up.
- **`tympan-engine`**: `needless_bends` and `off_centre` in `taste.rs` (W006, W017) and the
  replaceable-`offset` warning build a compound `Vec<Edit>` for each candidate: `fixes::assign`
  writes `align_with` and `fixes::unassign` removes any `offset` or conflicting `align` on that box,
  tried together as now.

## Compatibility and reversibility

A figure that states nothing new may still change: free alignment moves boxes that had room.
Every gallery figure is rendered before and after (hard rule 6), and none that was `ok` may stop
being `ok`. `offset` keeps its meaning. Later, removing the key is a format change (P18).

## Alternatives

- **Only design B.** The model authors know from CSS. It lost as the only design on the
  reading above: it cannot say "under that box" where the counts differ.
- **Only free alignment, no key.** No new syntax. It cannot grow a track, so it fails where the
  cell is too small, and nothing in the source says the alignment is meant.

## Evidence and rollout

1. **Prototype, not merged.** Both designs behind a test-only switch on four figures: the
   observatory, `gallery/tympan/05-school-timetable.toml` (its `to_port = "n:+48"`),
   `gallery/tympan/06-greenhouse.toml` and `hive.toml`. Recorded for each design: statements
   needed, stepped edges left, bends added by the long label, gallery figures whose bytes
   change, lines changed in `grid.rs` and `settle.rs`. The record goes into this RFC's log.
2. **Free alignment across containers**: `settle.rs`; before and after for the gallery.
3. **The chosen key**: model, source, layout, schema, the guide's table of overrides.
4. **The fixes write relations** (`taste.rs`), with the new W code for a replaceable `offset`.
5. **The gallery's offsets go** wherever a relation replaces them. Fixtures: `hive.toml` with
   the relation; the observatory figure without `offset` and `min_height`, also with the long label.

**Order.** After "Sizes and shapes" and "Ports per side". The prototype may run earlier.

**Finish line**: the observatory figure with no `offset` and no `min_height` has
no stepped edge, and renaming "Scheduler" adds no bend.

## Unresolved questions

None before the prototype. `align_with` is the name. If the prototype shows that one design meets
the finish line, the other is dropped; both land only if neither does alone. Free alignment may
change pictures of figures that state nothing, with before and after renders.

## Decision log

- 2026-12-27: drafted from the critique of 0.4.0; step 1's prototype comes first.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
