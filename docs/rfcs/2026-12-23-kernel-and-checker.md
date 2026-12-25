---
rfc: "2026-12-23-kernel-and-checker"
title: "The kernel: integer geometry, the checker and its theorems"
status: accepted
implementation: in-progress
authors:
  - claude
created: 2026-12-23
updated: 2026-12-23
issue: https://github.com/tympan-dev/tympan/issues/2
milestone: "0.4.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: The kernel: integer geometry, the checker and its theorems

## Summary and motivation

`tympan-kernel` holds the decisions an agent relies on when a report says `ok`: whether a scene
is admitted, whether it passes, how tracks are sized, and where coordinates land on a pixel
grid. It is integer-only, `no_std`, dependency-free Rust, written in the subset Charon and
Aeneas translate, and the shipped code (not a mirror of it) is what the Lean theorems are about.

The kernel sees only **axis-aligned rectangles with roles**. It never sees text, curves, colour
or fonts. Everything curved or antialiased is represented to it by a rectangle that contains it.
That keeps the proofs to interval arithmetic and makes every rounding go in the safe direction.

## Observable behaviour

A user never calls the kernel. They observe it through the report: `ok: true` exactly when the
kernel returned no finding and nothing else failed, and geometry diagnostics that carry the
kernel's exact measurements.

## Proof obligations

### Numbers

- One scene unit is **1024 sub-units**. Coordinates are `i32` sub-units. (D1.)
- A canvas side is at most 65,536 scene units. An admitted coordinate has magnitude at most
  `COORD_LIMIT = 2^27` sub-units, twice the canvas limit, so an item can be measured a full
  canvas outside before it is refused rather than wrapped.
- Sums of two admitted coordinates fit `i32`. Products are computed in `i64`:
  `2^27 * 2^27 = 2^54`. Export ratios have terms of at most `2^16`, so `coord * ratio` is below
  `2^43`.
- The kernel uses no floating point (TAU-N003), no `as` casts, no indexing, no `unwrap`.
  Arithmetic is checked; the totality theorems show the checks never fire on admitted input.

A sub-unit count is an exact decimal of at most ten places (`1/1024 = 0.0009765625`) and an
exact IEEE double, so reports and SVG can print scene units without rounding.

### Types

```rust
pub struct Rect { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 }   // x0 <= x1, y0 <= y1; [x0, x1) x [y0, y1)

pub enum Role {
    Box,        // a node or a container: `rect` is all of it, `slot` the inside of its border
    Label,      // a text block: `rect` is its ink bounds, `slot` its reserved room
    Segment,    // one straight, stroked piece of a route, including stroke width
    Mark,       // an arrowhead, a start dot, anything else an edge paints
}

pub struct Item {
    pub role: Role,
    pub rect: Rect,
    pub slot: Rect,              // Label: the reserved room. Box: inside the border, within `rect`. Else `rect`
    pub parent: Option<usize>,   // the enclosing Box; smaller than own index
    pub edge: Option<usize>,     // owning edge: required for Segment and Mark, optional for Label
}

pub struct Edge {
    pub from: usize, pub to: usize,       // endpoint boxes; equal for a self-loop
    pub first: usize, pub count: usize,   // its segments, in order; at least one
    pub trunk: Option<u32>,               // edges that asked to share a line
}

pub struct Allow { pub rule: Rule, pub a: usize, pub b: Option<usize> }   // a declared exception

pub struct Scene {
    pub canvas: Rect,
    pub clearance: i32,    // least distance between unrelated boxes, >= 0
    pub items: Vec<Item>,
    pub edges: Vec<Edge>,
    pub allows: Vec<Allow>,
}

pub struct Finding { pub rule: Rule, pub a: usize, pub b: Option<usize>, pub dx: i32, pub dy: i32 }

pub fn admit(scene: Scene) -> Result<Admitted, Refusal>;   // bounds and caps, well-formed rects, valid indexes, parent < child
pub fn check(scene: &Admitted) -> Vec<Finding>;            // empty means ok; order is by (rule, a, b)
```

Rectangles are half-open, so two boxes that share a border do not overlap. Rounding outside the
kernel always goes outward for ink and inward for room: a text advance is rounded up, a slot is
rounded down. Rounding can therefore cause a false alarm of less than one sub-unit and never a
false `ok`.

Track sizing has its own types, in `tracks`:

```rust
pub struct Track { pub content: i32, pub fixed: Option<i32> }   // None: fit the content
pub struct Placed { pub start: i32, pub end: i32 }
pub enum TrackError {
    Misfit { track: usize, content: i32, fixed: i32 },          // fixed < content
    NegativeContent { track: usize }, NegativeFixed { track: usize },
    NegativeGap { gap: usize },                                 // gap i follows track i
    GapCount,                                                   // not one gap per neighbouring pair
    TooLarge,                                                   // origin or an offset beyond COORD_LIMIT
}

pub fn size_tracks(origin: i32, tracks: &[Track], gaps: &[i32]) -> Result<Vec<Placed>, TrackError>;
```

Negative content, fixed sizes and gaps are refused by name rather than clamped: a negative
value is a fault in the caller, and accepting one could make tracks overlap. The origin is
checked first, then the gap count, then the tracks and gaps in order along the axis.

### Checker semantics

Write `anc(i)` for the set of ancestors of item `i` through `parent`, and say two items are
*related* when one is an ancestor of the other. For every item and pair not covered by an
`Allow`:

| Rule | Code | Violated when |
|---|---|---|
| `OutsideCanvas` | G001 | an item's `rect` (and a label's `slot`) is not inside `canvas` |
| `OutsideParent` | G002 | a box, or a label owned by a box, is not inside its parent's `slot`, the inside of the parent's border |
| `BoxOverlap` | G003 | two unrelated boxes are closer than `clearance` on both axes (overlap is the case distance < 0) |
| `LabelOverflow` | G004 | a label's ink `rect` is not inside its `slot` |
| `LabelCollision` | G005 | two labels' slots intersect, or a label slot intersects a box that is not its owner or an ancestor of its owner |
| `EdgeThroughBox` | G006 | a segment or mark comes within `INK_GAP` of a box that is not an ancestor of either endpoint of its edge (the endpoints themselves count: a route stops at the border and may touch it there), or a segment runs along the border of a box that is an ancestor of one |
| `EdgeOverlap` | G007 | a segment or mark of one edge comes within `INK_GAP` of a segment or mark of another, unless the two are segments that cross. Edges of the same `trunk` are exempt where they run as one line from a port they share (below) |
| `EdgeOverLabel` | G008 | a segment or mark comes within `INK_GAP` of a label slot, its own edge's label included |
| `RouteBroken` | G009 | an edge is not one simple chain from its `from` box border to its `to` box border, or a mark meets no segment of its edge |

`dx` and `dy` are the exact amounts, in sub-units, by which the rule is violated (the size of the
intersection, or the missing clearance, or the overflow per axis). They are what the diagnostics
print and what a fix needs.

The rules for boxes and labels are made precise as follows.

- The **room** of an item is the smallest rectangle containing its `rect` and its `slot`; they
  differ only for a label. G001, G002 and G005 judge the room, so where the table says a label's
  slot, its ink counts too if it leaves the slot. Otherwise a G004 exception would also hide
  whatever the stray ink runs into. G002 applies to boxes and labels that have a parent.
- A box is **foreign** to a label when it is not one of the label's ancestors. A container's
  label must therefore stay clear of the container's children, and a label without a parent of
  every box, those its edge joins included: a label inside a container names it as parent.
  Labels of one owner must also stay clear of each other.
- `dx` and `dy`: for G001, G002 and G004, how far the thing sticks out on the worse side of each
  axis (zero on an axis where it does not); for G003, `clearance - gap` per axis, where the gap
  is the signed distance between the nearer sides (saturating at `i32::MAX`); for G005, the
  width and height of the common rectangle; zero for A001.
- A rectangle with no area intersects nothing (it contains no ink), but it can still be outside
  the canvas, its parent or its slot, and as a box it keeps the clearance.
- `a` and `b`: G002 names child then parent; G003 and two labels in G005, lower index first; a
  label and a box in G005, label first. A001 has the index of the exception in `a`. An `Allow`
  naming a pair matches in either order.
- Findings are sorted by `(rule, a, b)`, rules in the order of the table, A001 last.

#### The segment convention

The scene states no stroke width and no direction, so the kernel reads both from the rectangles,
and the router must write them this way.

- A route is axis-aligned. A segment of stroke width `w` whose centre line is at `c` covers
  `[c - w/2, c - w/2 + w)` across the line (`w/2` rounded down). Every segment of an edge has the
  same width.
- Along the line, a segment reaches to the far side of the segment it turns into, so the two
  share a `w` by `w` **corner square** (at a corner, half a stroke beyond the turning point). At
  the two ends of the route it stops exactly on the box border, without extension. An arrowhead
  is painted over that last stretch: the segment's `rect` runs under it to the border, even where
  the drawn stroke stops at the head's base.
- A segment runs **across** when its `rect` is wider than high and **down** when higher than
  wide; its width is the shorter side. A square or a rectangle without area has no direction,
  joins nothing and touches nothing. So every segment must be longer than its stroke: the only
  segment of a route by centre line longer than `w`, a first or last segment longer than `w/2`.
  A segment between two turns needs a centre line of at least `w`, or its neighbours meet.
- Two consecutive segments **join** when one runs across and one down, both have one width, and
  their intersection is the square of that width, at an end of each. Collinear pieces do not
  join: a straight stretch is one segment.

#### Route rules, precisely

- An end of a segment is **on a box** when the whole of that short side lies within a side of the
  box and on it, from outside. When the box is an ancestor of the edge's other endpoint, the end
  may also lie on that side from inside. A corner point, or a side only partly shared, does not
  count.
- The first segment needs an end on `from` other than the one that joins the second, and the last
  an end on `to` other than the one that joins its predecessor. A single segment needs `from` at
  one end and `to` at the other. A self-loop is an ordinary edge with both at one box, so it has
  at least three segments.
- Segments of one edge that are not consecutive must not intersect: a route neither crosses
  itself nor doubles back over itself. A mark must intersect some segment of its edge.
- Two segments **cross** when one runs across, the other down, and each goes on past the other,
  on both sides, by at least its own width. Anything less reads as a junction and is G007, as are
  parallel strokes that meet at all. A mark never crosses: a mark on another edge's line or mark
  is G007. The trunk exemption covers only the run from a shared end (below).
- **Trunks** (amended on 2026-12-24 under the owner's delegation, for #278). A leg of an edge is
  one of its segments, counted from the shared end: from `from` for a shared `from`, from `to`
  for a shared `to`. Two edges of one `trunk` have in common the legs that are the same
  rectangle, one for one; let `p` be their number. Excused are the pairs of legs up to and
  including number `p`, the legs that part; at `p = 0` only if one of the two first legs holds
  the other, which is what one port means. Where one parting leg holds the other, the shorter
  one turns off, and its next leg against the longer one is excused too. A mark that is a corner
  is judged by the legs it meets. A mark that is a head (on the first or last leg of its edge,
  at that box) may lie on the other edge only where both arrive by one port, on the run they
  share from it, or where the other edge has the same head at the port both leave by. Nothing
  else is excused, so routes that part and meet again are G007.
- G008 judges a label's room, as G005 does.
- **The ink gap.** Ink that only touches reads as joined, and so does ink a fraction of a unit
  apart. Two rectangles with area are **near** when they are less than `INK_GAP`, one scene unit
  (1,024 sub-units), apart on both axes. G006 to G008 report near pairs. It is a kernel constant
  and not a kit value: it is the floor of legibility, a kit that set it to zero would reopen the
  hole, and the scene needs no new field. On a snapped scene one unit is one device pixel.
- **What is joined may touch.** An edge's first segment may touch its `from`, its last segment
  its `to`, and a mark of the edge either of them; none may reach inside. Every other pair of a
  route and a box keeps the gap.
- **Enclosing borders.** A route may be inside a box that holds one of its ends and may cross its
  border, but a segment may not come within `INK_GAP` of that border running the same way. The
  border is what the box's `rect` has and its `slot` has not. A segment at least as wide as it is
  high is held clear of the top and bottom sides, one at least as high as it is wide of the left
  and right. A box without a border has no side to run along. Marks are not judged: a bend's two
  legs are, and an arrowhead lies along a leg that is.
- The gap holds at bends and arrowheads because each is a mark, and a mark never crosses.
- `a`, `b`: G006 the segment or mark, then the box. G007 the lower item index first. G008 the
  segment or mark, then the label. `dx` and `dy` are, on each axis alone, the least move that
  parts the two by what the rule asks: `INK_GAP` less the gap between the nearer sides (nothing
  for a joined pair). For an enclosing box the other rectangle is the side of the border.
- G009 names a broken joint by its two segments; segments of one edge that meet, lower first; a
  first or last segment that does not reach, then the box (once, when a self-loop misses at both
  ends); a mark alone, with no `b`. `dx` and `dy` are the common rectangle for segments that
  meet and zero otherwise.

#### Crossings

Crossings are counted by a separate total function `crossings(&Admitted) -> Vec<(usize, usize)>`
and reported as a warning (W001), because a crossing is a matter of taste (D4). Each entry is a
pair of **edge** indexes, lower first, and the list is sorted. A pair of edges appears once for
each pair of their segments that cross, trunk or not; `Allow` does not apply.

Admission also ties edges and segments together: every segment lies in the run of the edge it
names, and every item in a run is a segment of that edge. A stray segment cannot escape the
route rules.

A scene is admitted with at most `ITEM_LIMIT = 4,096` items and `ALLOW_LIMIT = 65,536`
exceptions. Every edge has a segment of its own, so there are no more edges than items. With
both caps the findings of one `check` fit a `Vec` on every target, so `check` is total with no
assumption about the allocator.

An `Allow` that matches no violation is itself a finding (`UnusedAllow`, A001). An exception
must name what it excuses and stay true, the way `#[expect]` does.

Curves are judged by a conservative outline. A route's rounded bend leaves its two segments on
the inner side of the turn, so each bend is a `Mark` of its edge: the rectangle from the far side
of the corner square to where the curve meets the two straight legs. The segments stay as they
are, sharp corner included, so the scene holds a little more than the drawing paints. A rounded box is judged by its
bounding rectangle, a symbol by its declared bounds. A leaf box's symbol is inside the box and
has no item; a container's symbol, which routes and the container's children could otherwise
cover, is a `Label` item under the container, its bounds widened by half its widest stroke as both
ink and slot.

### Theorems

Names are the intended Lean names under `Tympan.Kernel`. Each claim gets mutants that must break
it (for example `<` swapped for `<=` on touching boxes, a pair loop that stops one short,
clearance dropped, an `Allow` matched on the rule alone).

| # | Theorem | Statement | Milestone |
|---|---|---|---|
| T0 | `admit_total`, `check_total`, and one per public function | Every public function returns for every input; on admitted scenes no arithmetic check fires | 0.1.0 for `check`, rest 0.2.0 |
| T1 | `check_sound_boxes` | If `check s = []` then every item is inside the canvas, every child inside its parent's border, and every pair of unrelated boxes is at least `clearance` apart, except pairs named by an `Allow` | 0.1.0 |
| T2 | `check_sound_labels` | If `check s = []` then every label's ink is inside its slot, and no slot meets another slot or a foreign box, except as allowed | 0.1.0 |
| T3 | `check_sound_routes` | If `check s = []` then every edge is a connected chain from its `from` box border to its `to` box border, and ink keeps its distance, as stated below, except as allowed | 0.2.0 |
| T1c | `check_exact` | Conversely, every finding names a real violation with the exact `dx`, `dy`. No false alarms inside the kernel | 0.2.0 |
| T4 | `tracks_fit`, `tracks_tile` | `size_tracks` returns offsets that are ordered and disjoint, each track at least its content size, or exactly its fixed size, consecutive tracks separated by exactly their gap, and the total equal to the sum. A fixed size smaller than content is an error, never a silent clip | 0.2.0 |
| T5 | `snap_monotone`, `snap_near`, `snap_on_grid`, `snap_width_positive` | At export ratio `P/W`, snapping preserves order and equality of coordinates (joined endpoints stay joined, disjoint rectangles stay disjoint), moves a coordinate by at most half a device pixel, returns whole device pixels, and gives every rule a width of at least one pixel | 0.2.0 |
| T6 | `print_size_exact` | `em * mm * 720 >= min_pt * width * 254` decides the declared minimum type size exactly | 0.2.0 |
| T7 | `decimal_roundtrip` | Printing sub-units as scene units and parsing them back is the identity | Later |

Not theorems: determinism (a tier property enforced by lint: no floats, no `HashMap`, no clock)
and edit stability (layout functions do not take label text for anchors; that is a signature,
not a proof).

**T3, intended statement.** Say two rectangles are *parted* when one of them has no area or at
least `INK_GAP` lies between them on some axis. If `check` returns nothing for an admitted scene,
then, or an `Allow` names the rule and the pair:

1. each edge is one chain: consecutive segments join, others share no point, the first reaches
   `from` and the last `to`, and every mark meets a segment of its edge;
2. a segment or mark is parted from every box that holds neither end of its edge, except that the
   first segment, the last and a mark may touch, without entering, the box they join;
3. a segment is parted from each side of the border of a box that holds an end of its edge, for
   the sides that run the way the segment does;
4. a segment or mark is parted from every label's room;
5. two segments or marks of different edges are parted, unless they are two segments that cross or
   they are where two edges of one trunk run as one line (*Trunks*, above).

Proved as `check_sound_joined`, `_apart`, `_start`, `_end` and `_marks` (1),
`check_sound_through_box` (2), `check_sound_along_border` (3), `check_sound_over_label` (4) and
`check_sound_edges` (5), in place of one `check_sound_routes`, so that a change to one rule moves
one theorem. The [statement of record](../spec/kernel.md) says what each means.

### What the theorems do not cover

They are conditional on the scene describing the drawing. Three things connect the two and are
tested, not proved: the measured text rectangles contain the ink, symbols paint inside their
declared bounds, and the exporter draws each item inside its checked rectangle. The
[architecture RFC](2026-12-23-architecture.md) lists the tests.

## Design and boundaries

- Crate `tympan-kernel`, tier `kernel`. Modules: `geom` (Rect, predicates), `scene` (types,
  `admit`), `check`, `route`, `tracks`, `snap`, `print`. One file each, so the work can be split.
- Proofs live in `proofs/`, set up by `cargo tauten init --proofs tympan-kernel`, with
  `proofs/claims.toml` naming one claim per public function, `Audit.lean` restricting axioms to
  Lean's three standard ones, and a mutant per claim. The pinned toolchain is the one tauten
  ships (`lean-4.35.0-aeneas-c5eb4a2-charon-8cae8fd` at the time of writing).
- Kernel code follows the translation subset: `while` loops over `get`, owned `Vec`, enums and
  `match`, at most one early-returning loop per function, no closures, iterator chains or trait
  objects.
- The pairwise rules are quadratic in the number of items. A scene is admitted with at most
  4,096 items, which bounds the work at about 16 million rectangle tests.
- TLA+ is not used. A batch compiler has no interleavings to model.

## Compatibility and reversibility

The sub-unit (1024) and the coordinate limit are baked into every stored coordinate, golden file
and theorem; changing them later is expensive. The rule list can grow. Removing a rule or
weakening a theorem needs an RFC amendment and a recorded `[[amend]]` in the claims.

## Alternatives

- **1/64 sub-units** (FreeType's 26.6). Enough for half-pixels but coarse for text advances at
  small sizes; 1/1024 costs nothing with the canvas cap.
  Superseded by the owner's decision D1.
- **Exact rationals.** Unbounded growth and harder proofs for no visible gain.
- **A Lean specification mirrored in Rust and tied by vectors** (deburr's approach). Weaker:
  the theorem is about the mirror. The owner asked for proofs of the shipped Rust.
- **Proving the router.** Search code changes often and its correctness is exactly what the
  checker decides afterwards. Check the route; do not prove the search.

## Evidence and rollout

1. `geom`, `scene`, `check` for boxes and labels, with property tests against a brute-force
   oracle. The proof scaffold and T0 to T2 run alongside, off the path to the first render.
2. `tracks` and `snap`, tested first, proved in 0.2.0.
3. Route rules and T3 once the router's segment model has survived the gallery.

## Unresolved questions

- Whether `clearance` should be per pair of styles rather than per scene. Per scene until a
  figure needs otherwise.
- Whether snapping needs a preservation theorem for labels (text is translated, not scaled, by
  snapping). Until then the snapped scene is simply checked again.

## Decision log

- 2026-12-23: Integer kernel geometry at 1/1024 of a scene unit with a canvas cap; text widths
  rounded up before checking; curves checked by a conservative outline; prove the checker first.
  Accepted by the owner (D1, and the "prove the checker first" direction).
- 2026-12-23: Geometry problems are errors and taste issues are warnings, with exceptions
  declared in the source. Accepted by the owner (D4).
- 2026-12-23: The coordinate limit, the item cap, the rectangle-only scene, the rule list and
  codes, `UnusedAllow` as an error, crossings as a warning, the theorem list and its schedule
  were accepted under the owner's delegation, 2026-12-23. Open to the owner's revision.
- 2026-12-23, amended before any code consumed the types: indexes are `usize` and absence is
  `Option`, not a sentinel; edges carry a `trunk` that G007 respects; admission ties segments to
  their edge. The gallery briefs (#15) showed that shared trunks are needed. Accepted under the
  owner's delegation.
- 2026-12-23, with the box and label rules (#8): fixed `dx`/`dy`, item order, ownership and
  zero-area cases; made G001, G002 and G005 judge a label's ink as well as its slot; and made
  `check` refuse edges until the route rules exist (#18). Each is at least as strict as before.
  Accepted under the owner's delegation.
- 2026-12-23: `size_tracks` takes `Option` for a fixed size and `usize` indexes, as the other
  kernel types do; negative content, fixed sizes and gaps are each a named error; every returned
  offset is within `COORD_LIMIT`. Accepted under the owner's delegation.
- 2026-12-23, with the route rules (#18): stated the segment convention (direction and width
  read from the rectangles, no new field); G007 is any meeting of two edges that is not a
  crossing, marks included, where a crossing goes a stroke past on every side; G009 also covers
  a route that meets itself and a mark that hangs in the air; G008 judges a label's room; an
  ancestor endpoint may be reached from inside; `crossings` returns `usize` edge indexes. Each
  is at least as strict as the table it replaces. Accepted under the owner's delegation.
- 2026-12-23: a scene is admitted with at most 65,536 exceptions (`Refusal::TooManyAllows`).
  Without a cap, `check_total` holds only under an assumption about allocation, because one
  unused exception is one finding. Accepted under the owner's delegation.
- 2026-12-23, ink that touches ([#76](https://github.com/tympan-dev/tympan/issues/76)): G006 to
  G008 ask `INK_GAP` between what is not joined, where they asked only that nothing be shared,
  and `dx`, `dy` became the move that clears. Accepted under the owner's delegation.
- 2026-12-23, borders ([#82](https://github.com/tympan-dev/tympan/issues/82)): a box's `slot` is
  the inside of its border and G002 holds children there; a leg may cross an enclosing border
  and not run along it (G006). Padding is not counted. Accepted under the owner's delegation.
- 2026-12-23, strokes ([#91](https://github.com/tympan-dev/tympan/issues/91)): the scene holds
  the straight pieces of charts, judged by G001, G002 and G013 and proved with the box rules.
  An exception swaps its two indexes only where both are items. The rule is stated in the
  [charts RFC](2026-12-23-charts.md#proof-obligations). Accepted under the owner's delegation.
- 2026-12-23, T3 ([#32](https://github.com/tympan-dev/tympan/issues/32)): proved as eight
  theorems, one per statement and one per part of "one chain", with the statement above
  unchanged. Accepted under the owner's delegation.
- 2026-12-23, T5 ([#33](https://github.com/tympan-dev/tympan/issues/33)): proved, with
  `snap_whole` added (at a whole number of pixels to the unit a whole unit snaps to itself times
  that number). "Disjoint rectangles stay disjoint" is stated for rectangles with a line between
  them (`snap_keeps_apart`); a gap under a pixel may close to nothing. Accepted under the owner's
  delegation.
- 2026-12-25, T6 ([#33](https://github.com/tympan-dev/tympan/issues/33)): proved for every `i32`
  input, not only admitted lengths, with the products in `i128`: a target's lengths are not held
  to the coordinate limit, and their product with 720 does not fit `i64`. Accepted under the
  owner's delegation.
- 2026-12-25, T4 and the rest of T0 ([#33](https://github.com/tympan-dev/tympan/issues/33)):
  proved, with `tracks_placed` added (the tracks are placed whenever they can be), so that
  `tracks_fit` and `tracks_tile` cannot be met by refusing. With it T0 to T6 are proved and T7
  remains. Accepted under the owner's delegation.
