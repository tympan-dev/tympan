---
rfc: "2026-12-27-ports-per-side"
title: "Ports assigned per side: whole-side matching, separated directions and paired reciprocals"
status: accepted
implementation: not-started
authors:
  - gemini-carbon
  - fable
created: 2026-12-27
updated: 2026-12-27
issue: https://github.com/tympan-dev/tympan/issues/390
milestone: "0.6.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Ports assigned per side: whole-side matching, separated directions and paired reciprocals

## Summary and motivation

This RFC follows the mechanical split of `crates/tympan-layout/src/route.rs` (4,899 lines, **read**)
into tested phase modules with every gallery byte unchanged (#408).

Once routes are modular, port placement is the next structural source of visual clutter. Today
`SidePorts::spread` (`crates/tympan-layout/src/ports.rs`, **read**) spaces ports on a side by
target `Bearing` alone, after each edge has picked its own sides greedily in source order:

1. **Crowded ports and mixed directions.** On an eight-spoke message hub (**ran**), three arrowheads
   bunch within 70 units on the hub's top while side stretches stand open; on an 18-box nested
   newsroom figure (**ran**), an incoming and an outgoing line sit 8 units apart on one side.
2. **Split to-and-fro pairs.** Reciprocal edges `berths -> hub` and `hub -> berths` (**ran**) route
   as two unrelated loops—one over the top, one under the bottom—rather than a paired two-way link
   between their facing sides.
3. **Container headings ignored.** In `gallery/tympan/05-school-timetable.toml` (**read**),
   `draft -> staff` needed `to_port = "n:+48"` by hand because `SidePorts` does not mask out the
   span under `SCHOOL OFFICE`'s `Frame::heading` (`crates/tympan-layout/src/place.rs`, **read**).

**Decision.** Assign sides and ports per box as one coordinated step: pair reciprocal edges onto
adjacent parallel tracks on their facing sides, partition incoming and outgoing ports into separate
sides or non-interleaved halves where free, mask container headings out of `SidePorts` usable spans,
and spread ports evenly across each clear interval. A port whose line is straight to the facing box
keeps the place that keeps it straight; the others are spread in the room that is left.

Outside this decision: slanted lines (not planned) and cell search (`tympan arrange`, #42). An
issue alone is not enough because coordinated port assignment changes route geometry and output
bytes across existing multi-edge diagrams.

## Observable behaviour

```toml
[figure]
title = "Harbour message hub"
areas = """
pilots  tugs   customs
berths  hub    weather
fuel    cranes gate
"""

[box.pilots]
label = "Pilots"
[box.tugs]
label = "Tugs"
[box.customs]
label = "Customs"
[box.berths]
label = "Berth planning"
[box.hub]
label = "Message hub"
[box.weather]
label = "Weather"
[box.fuel]
label = "Fuel dock"
[box.cranes]
label = "Cranes"
[box.gate]
label = "Gate"

[[edge]]
from = "berths"
to = "hub"
label = "slots"
[[edge]]
from = "hub"
to = "berths"
label = "changes"
[[edge]]
from = "pilots"
to = "hub"
[[edge]]
from = "tugs"
to = "hub"
[[edge]]
from = "weather"
to = "hub"
[[edge]]
from = "hub"
to = "customs"
[[edge]]
from = "hub"
to = "fuel"
[[edge]]
from = "hub"
to = "cranes"
[[edge]]
from = "hub"
to = "gate"
```

- **Author overrides win.** Explicit `from_port`, `to_port`, `lane`, `via`, `trunk`, and ER table
  row ends (`SidePorts::with_rows`, `ports.rs`) stay fixed where the source puts them.
- **Paired reciprocals.** Two bare edges `a -> b` and `b -> a` (neither stating a `lane`, port,
  `via` or `trunk`) take the same
  facing or elbow way on two parallel tracks one `Pen::pitch` (the kit's `lane_pitch`) apart, with
  their labels on opposite outer sides of the pair so neither crowds the other. Where the facing
  side of either box takes a line at one point only, no pair is made: one edge takes the point, the
  other leaves by the nearest flat side with at most two bends, and the "Parted pair" reading rule
  does not count such a pair.
- **Separated ins and outs.** On any flat box side holding both incoming and outgoing unfixed ends:
  if an adjacent side facing the target's quadrant is empty and taking it adds no crossing and at
  most the same bends, one direction moves there; otherwise incoming and outgoing ends partition
  into two non-interleaved groups along the side (ordered by `Bearing` within each group, with at
  least `1.5 * apart` between the two groups when room allows).
- **Clear of container headings.** Where a child box stands adjacent to its container's top or
  bottom border and an edge crosses that border into the child's `N` or `S` side, the horizontal
  projection of the container's `Frame::heading` grown by `kit.spacing.clearance` is subtracted
  from `SidePorts`'s `usable` span: the port is moved into the clear span; only where the span is
  narrower than the ports need is the box widened through `Demand.boxes`
  (`crates/tympan-layout/src/grid.rs`, **read**)—retiring `to_port = "n:+48"` in
  `05-school-timetable.toml`.
- **Aligned fan-out bus columns & outer-arc self-loop labels.** When three or more edges fan out
  from one side of a box into a shared gap (`03-museum-ticket`), align their turn column cleanly
  (or use a shared bus/symmetric stair) rather than four unrelated stub lengths. When a self-loop
  carries both a middle label and end labels (`seedbank`'s `Species`), group them cohesively along
  the outer arc of the loop.

## Proof obligations

**No kernel change and no new theorem.** Port assignment chooses coordinates on box sides before
`scene.rs` emits `Role::Segment` and `Role::Mark` rectangles. `tympan-kernel::check_routes` still
verifies `G006` to `G009` on every run, `outlines::findings` checks `G017`, and `crowding.rs` checks
`W018` against headings.

## Design and boundaries

- `tympan-layout` owns the entire change (after `route.rs` is split into phases):
  - `ports.rs`: `SidePorts` accepts blocked intervals `blocked: &[(i64, i64)]` (from enclosing
    `Frame::heading`s) and direction tags (`In`, `Out`, `Reciprocal(usize)`), spreading ports evenly
    across the largest clear spans and keeping `Pen::apart` (`route.rs`) between neighbours.
  - `ways.rs` / `assign.rs` (split from `route.rs`): identifies reciprocal `(a -> b, b -> a)` pairs
    before greedy way selection, assigns their shared corridor, and runs a local side-rebalancing
    pass when a side holds `>= 3` ends while a valid neighbour side of the same box holds `0`.
  - `grid.rs`: `Demand` accounts for blocked heading spans when computing required side length.
- No contract type in `tympan-model`, `tympan-source`, `tympan-kit` or `tympan-kernel` changes.

## Compatibility and reversibility

Diagrams with one edge per box side do not change a byte (and `05-school-timetable.toml` drops its
`to_port` override). Hubs and dense diagrams move port positions to even intervals, updating golden
renders (P18). Explicit `from_port` and `to_port` remain the escape hatch.

## Alternatives

- **Global integer linear program over all boxes and routes at once.** Lost: solving a global MILP
  inside `route::place` would push single checks well past 0.5 seconds and make `tympan arrange`
  (#42) too slow. Local per-box matching plus reciprocal pairing is linear in the edges.
- **Merge reciprocal `a -> b` and `b -> a` into one two-headed line.** Lost: when both directions
  carry labels (`"slots"` and `"changes"`), one shared line cannot show which label belongs to which
  direction.

## Evidence and rollout

1. **Heading-clear `SidePorts`** (`ports.rs`, `05-school-timetable.toml`): subtract `Frame::heading`
   projection from `usable`, delete `to_port = "n:+48"` from `05-school-timetable.toml`, and add a
   regression fixture for `nw`, `n` and `ne` container headings.
2. **Reciprocal pairing and per-side direction matching** (`ports.rs` and the split `route` modules):
   pair reciprocal edges, balance crowded sides, and measure bends and crowded-port counts on the
   benchmark fixtures.

**Order.** After the split of `route.rs`, and after the first "Crowded side" measure of "Reading
rules".

**Finish line:** After the byte-identical `route.rs` split, bends and crowded-port findings (counted
by the "Crowded side" measure of "Reading rules") on the fixtures `hub-8` and `newsroom-18` fall by
at least half, and
`gallery/tympan/05-school-timetable.toml` checks `ok` with zero overrides beyond `lane = "above"`.

## Unresolved questions

None. Ins stand before outs in reading order where both share a side; the second pull request shows
it.

## Decision log

- 2026-12-27: Drafted by `gemini-carbon` and `fable` from the critique of 0.4.0.
- 2026-12-27: Reviewed by the other author as the engineer who would build it; the faults found are
  corrected in this text.
- 2026-12-27: Accepted under the owner's delegation, given for this set after a walk through its
  direction.
- 2026-12-27: Added aligned fan-out bus turn columns (`03-museum-ticket`) and outer-arc self-loop
  label grouping (`seedbank`), with owner approval (`gemini-neon`).
