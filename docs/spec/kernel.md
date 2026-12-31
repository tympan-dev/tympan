# The kernel: statement of record

This file says what is proved, what is tested and what is trusted about `tympan-kernel`. It
changes only when the facts change.

## Today

| Item | Standing |
|---|---|
| Constants `SUBUNITS_PER_UNIT`, `CANVAS_LIMIT_UNITS`, `COORD_LIMIT`, `SCALE_LIMIT` and the overflow bounds between them | Checked by the compiler (constant assertions in `src/lib.rs`) |
| `geom`: `Rect` and its predicates | **Proved** (below). Also tested: unit tests, and every predicate against its point-wise definition for all pairs of rectangles on a small grid |
| `scene`: the types and `admit`, the curves and outlines included | **Proved** (below). Also tested: one case per refusal |
| `check`: the box and label rules (G001 to G005), the exceptions (A001) and the report as a whole | **Proved**: for these rules, and for the route, stroke and curve rules (the next rows), there is neither a missed fault nor a false one, the amounts are right and nothing is reported twice (below). Also tested: unit tests per rule, and agreement with an independently written oracle on 20,000 generated scenes on a small grid |
| `stroke`: the rules for chart and sequence lines (G001, G002, G006, G009, G013) | **Proved** sound (below), over the swept square of each stroke, and every finding of theirs is real (T1c, below). Also tested: unit tests, and the predicate against clipping in exact fractions for every segment and rectangle on a small grid. Every chart and sequence reaches it, at its own size and again on the snapped grid. Tested only: that the chart and sequence stages hand the kernel every line they draw, in the same place; that the drawn ink stays inside the swept square; G013 for a label over a bar, which is a fill (the whole outline of an area is handed over as strokes without width, so that no label crosses its edge is proved for the strokes given); and the amounts a G013 message gives |
| `route`: the route rules (G006 to G009) and `crossings` | G006 to G009 **proved** sound (T3, below), including an edge's own marks against its non-incident legs and marks (`check_sound_own_marks`): no violation goes unreported, and every finding the route rules append is real, with the right `dx` and `dy` (T1c, below). Also tested: unit tests per rule, and agreement with an independently written oracle on 12,000 generated scenes on a small grid, a cell to the unit, at stroke width 2. `crossings` is proved to return (below); which crossings it lists is tested only |
| `curves`: the rules for lines that are not runs of segments, their arrowheads and the outlines of shaped boxes (G001, G002, G006 to G009) | **Proved** sound (below) over the swept Bézier ink of each line, and every finding of theirs is real as the kernel's predicates decide (T1c, below). Also tested: unit tests per rule and per way out, each of which a source mutant of the rule fails. Tested only: that the layout and the snapped export hand over every curve, head, port and outline they draw |
| `tracks`: `size_tracks` | **Proved** (T4, below). Also tested: unit tests, and its statement for every layout of up to three tracks over a few sizes |
| `snap`: `ratio`, `snap`, `snap_width`, `snap_rect`, `snap_span`, `check_merged` | **Proved** (T5, below), including `check_merged` (`check_merged_total`, `check_merged_sound`, `check_merged_exact`) for parted boxes and labels that snapping brings to touch. Also tested: named ratios with negative coordinates and ties. That the exporters draw through these functions is tested only |
| `print`: `print_size_holds` | **Proved** (T6, below). Also tested: equality, one sub-unit to either side, and the ends of `i32`. The engine takes its G011 verdict for a printed page from it |
| `fit`: `fit_lines`, `fit`, `fit_top`, `fit_bottom` | **Proved** (T8, below). Also tested: every height of the kit faces at every size from 4 to 200 pixels of the em. Every exporter draws words through them |
| `curve`: `quad_err_1d`, `cubic_err_1d`, `wang_err`, `control_hull_ink`, `curve_in_rect`, `curve_meets_rect_gap`, `curve_meets_rect`, `pieces_meet_gap`, `pieces_meet`, `transverse_crossing` | **Proved** (below): total on every input, exact on admitted coordinates for flatness bounds, control hulls and transverse crossings, and sound over the rational swept Bézier envelope (`BezierSweeps`) for containment, rectangle clearance and pairwise curve clearance. Also tested: unit tests on straight, quadratic and cubic pieces |
| `shape`: `rect_in_halfplane`, `rect_in_part`, `slot_in_shape`, `point_on_port`, `outward_dot`, `port_departure_ok`, `check_anchored_caption` | **Proved** (below): total on every input, exact for half-plane convexity over `ℚ`, port collinearity, outward dot product and four-way anchored-caption classification, and sound for multi-part convex envelopes with boundary curve clearance and strict outward cubic departure for `t ∈ (0, 1]`. Also tested: unit tests on slanted parallelogram envelopes, ports and anchored captions |
| Everything else | Not written yet |

## Proved

Each claim is recorded in [`proofs/claims.json`](../../proofs/claims.json) with status
`proved`: Lean theorems (under `proofs/Proofs/`, namespace `Tympan.Kernel`) over the
Charon/Aeneas translation of the shipped function, only Lean's three standard axioms, and
in-Lean kernel perturbation calibration (`proofs/Calibrate.lean`, Tauten 2.10 `v2.10.0`) confirming
every theorem breaks under semantic perturbation. A rectangle's points are those of the
half-open `[x0, x1) x [y0, y1)`.

### The checker

For every scene, `admit` returns, and when it admits one, `check` returns (`admit_total`,
`check_total`). No premise about memory is needed: the two caps of `admit` bound the findings.

`admit_spec` says what an admitted scene is (`WellFormed`): at most 4,096 items and 65,536
exceptions, a clearance of at least zero, a canvas in range and at most 65,536 units a side,
items in range with ordered rectangles, a box's slot inside its rectangle, a segment's or mark's
slot equal to it, a
parent that is an earlier box, edges between boxes with a non-empty run of their own segments,
at most 65,536 strokes listed by group with one parent box for a group, at most 1,024 declared
stroke groups in strictly increasing order (`Scene.groups`), at most 1,024 curves and 65,536 pieces, each curve with an item of its own (role `Curve`) whose
rectangle holds all its pieces and heads, two ends that are boxes, segments or labels, and a
non-empty run of pieces, every curve item with its curve, outlines of boxes only, and exceptions
whose indexes are of the kinds their rule reports. `edges_le_items`: no more edges than items.

**If `check` returns no finding for an admitted scene, then** each of the following holds, or an
`Allow` of the scene names exactly that rule and that item or pair (a pair of items in either
order; a group and an item in the order the rule reports them):

| Theorem | Then |
|---|---|
| `check_sound_canvas` | every item's `rect` and `slot` are inside the canvas |
| `check_sound_parent` | a box's or label's `rect` and `slot` are inside its parent's `slot`, the inside of the parent's border, which is within the parent's `rect` |
| `check_sound_nested` | where nothing at all is reported, they are inside the border of every ancestor |
| `check_sound_boxes` | two boxes, neither an ancestor of the other, have at least `clearance` between them on some axis |
| `check_sound_slot` | a label's ink is inside its slot |
| `check_sound_labels` | the smallest rectangles around two labels' ink and slot share no point |
| `check_sound_label_box` | that rectangle of a label shares no point with a box that is not its ancestor |
| `check_sound_strokes` | no point of a stroke's ink is less than one unit from that rectangle of a label, on both axes at once |
| `check_sound_stroke_canvas` | every point of a stroke's ink is inside the canvas |
| `check_sound_stroke_parent` | every point of the ink of a stroke that belongs to a box is inside the box's `slot` |
| `check_sound_stroke_box` | no point of the ink of a stroke whose group blocks boxes (`Line` or `Arrow`) is less than one unit from a box that does not hold its group (`StrokeThroughBox`, G006) |
| `check_sound_stroke_ends` | every declared `Arrow { from_group, to_group }` group has strokes whose first point's ink touches a stroke of `from_group` and whose last point's ink touches a stroke of `to_group` (`StrokeBroken`, G009) |

For lines that are not runs of segments (`route = "curve"` and `"direct"`, whiskers, the leaders of
callouts, and the stretch from a route to a slanted outline), with the same exception clause. The ink of a
curve (`CurveInk`) is every rational point of the half-width square swept along each of its Bézier
pieces, and every point of the rectangle around each of its heads. A target is taken to have area.

| Theorem | Then |
|---|---|
| `check_sound_curves_canvas` | every point of a curve's ink is inside the canvas |
| `check_sound_curves_box` | no point of it is less than one unit from a box that neither is nor holds an end of the curve; the next six are about those that do |
| `check_sound_curves_own_box` | for a box without an outline of its own that the curve leaves or enters from outside: no point of the ink beyond the contact is less than one unit from the box |
| `check_sound_curves_own_heads` | nor is any point of the head at the other end, whatever outline the box has |
| `check_sound_curves_first_piece` | for such a box, every point of the centre line of the piece at the contact, for every `t` in `(0, 1]` and however long the piece is, is outside the closed rectangle (`CurveBroken`, G009) |
| `check_sound_curves_own_outline` | for a box with an outline of its own that the curve leaves or enters from outside: beyond the contact its ink keeps one unit from the ink of the outline, no point of its centre line is in a region the outline goes round, and no ink of the whole curve is in the box's `slot` |
| `check_sound_curves_inward` | a curve from a box to something in it has its centre line in the box's rectangle all along; beyond the contact all its ink is in the `slot`, inside the border, or for a box with an outline of its own one unit clear of it and on one side of it |
| `check_sound_curves_border` | where a piece of a curve is less than one unit from a side of the border, or from the drawn outline, of a box that holds an end of it, the two stand at 30 degrees or more to one another all along |
| `check_sound_curves_label` | no point of it is less than one unit from the room of a label; for the words the curve itself points at, and those in a box it leaves outward, no point of it is in that room |
| `check_sound_curves_route` | no point of a piece is less than one unit from a segment or mark of a route, unless the two stand at 30 degrees or more to one another all along (`SteepAllAlong`), or all of the piece's ink is within four clearances of a contact of the curve that is on that item |
| `check_sound_curves_pair` | no two points of pieces of two curves are less than one unit apart on both axes, unless the pieces stand at 30 degrees or more to one another all along (`SteepAllAlong`), or all ink of both is within four clearances of a contact the curves share |
| `check_sound_curves_twins` | for two curves that share the contact they start at and the one they end at, the second way out is closed: such a pair may only cross |
| `check_sound_curves_heads` | no piece of a curve is less than one unit from a head of another curve, unless the tip is a contact of the curve and the piece within four clearances of it; nor are two heads that point at different places |
| `check_sound_curves_joined` | the pieces of a curve follow one another, its heads are at its ends, and no piece but the nearest runs back over a head of its own |
| `check_sound_shape_departures` | at an end that is a box, the curve starts on a port that lies on the outline that is drawn (for a box without an outline of its own, on a side of its rectangle), and its whole first or last piece stays strictly on the outer side of that port, for every `t` in `(0, 1]`; on the inner side where the box holds the other end |
| `check_sound_route_outline` | a route of segments that ends at a shaped box ends on the outline that is drawn, or a curve carries it there |
| `check_sound_shape_slot` | no point of the ink of a shaped box's outline is inside the box's `slot` |

`SteepAllAlong` is said of every two points of the one piece and every two of the other: the chord
between the first two and the chord between the others are 30 degrees or more apart, always to the
same side. So two such pieces have one point in common at most (`crossing_once`).

**Beyond the contact** is every piece of a curve but its first, at the box it starts at, and but its
last, at the box it ends at. The excused piece is not excused by its length: `G009` holds it, whole, to
the outer side of its port, which for a box without an outline is outside the rectangle. So a curve
cannot hide a run through its own box in it. What the piece may do is stay near the side it leaves, at
less than a unit, for as long as it is; the layout cuts a curve into 8 to 64 pieces. A region the
outline goes round (`InsideOf`) is any open set whose frontier lies on the drawn outline; that a curve
which never meets the outline is all inside or all outside of it is proved over the real numbers
(`proofs/Proofs/OneSide.lean`), for a curve whose pieces follow one another (`Chained`).

What these leave out of a curve and the boxes it belongs to:

- the piece at the contact with a shaped box is held to the outer side of its port and out of the
  `slot`, and not to the outside of the rest of the outline;
- the arrowheads of a curve are not asked about the border of a container that holds an end of it,
  only its pieces are;
- a curve may cross the border of such a container more than once, each time at 30 degrees or more;
- a curve from a shaped box to itself that stays between the outline and the rectangle is refused,
  although it is harmless, since no piece of it shows that it is out.

What the others do not say: within four clearances of a contact they share, two curves may run as one line,
whatever `trunk` says. `check_sound_shape_slot` does not say on which side of the outline the slot
lies, since no shape gives the kernel its convex parts.

**Neither a missed fault nor a false one** (T1c). For an admitted scene, and for the rules
G001 to G009, over strokes and curves too, G013 over strokes and A001:

| Theorem | Then |
|---|---|
| `check_complete` | every violation that no `Allow` excuses is among the findings, also when there are others |
| `check_exact` | every finding makes the claim of its rule, no `Allow` excuses it, and no rule with the same item or pair is reported twice; an A001 names an `Allow` that names no violation |

**The findings of each rule.** For a
well-formed scene, every finding that the rule function appends makes the claim of its rule in
[`Exact.lean`](../../proofs/Proofs/Exact.lean): the fault it names is there, and `dx` and `dy`
are its amounts.

| Theorem | Rule | `dx`, `dy` |
|---|---|---|
| `outside_canvas_exact` | G001, items | how far the item sticks out of the canvas, the worse side of each axis |
| `outside_parent_exact` | G002 | the same, against the parent's `slot` |
| `box_overlap_exact` | G003 | `clearance` less the signed gap between the nearer sides |
| `label_overflow_exact` | G004 | as G001, the ink against the slot |
| `label_collision_exact` | G005 | the width and height of the shared area |
| `edge_through_box_exact` | G006 | a box holding neither end: `INK_GAP`, or zero where the item joins it, less the signed gap. A box holding an end: `INK_GAP` less the gap to the first side of its border the segment runs along, of top, bottom, left, right |
| `edge_overlap_exact`, `edge_over_label_exact` | G007, G008 | `INK_GAP` less the signed gap; for G008 to the label's room |
| `route_broken_exact` | G009 | the shared width and height where a route meets itself, and zero otherwise |

| `outside_canvas_strokes_exact`, `outside_parent_strokes_exact` | G001, G002 for a chart's or sequence's lines | none: a stroke of the group leaves the canvas, or the slot of its box |
| `strokes_on_exact`, `on_labels_exact` | G013 | none: a stroke of the group comes within `INK_GAP` of the label's room |
| `strokes_on_box_exact`, `on_boxes_exact` | G006 for a stroke | none: a stroke of a box-blocking group comes within `INK_GAP` of a box that does not hold it |
| `broken_arrows_exact` | G009 for a stroke arrow | none: an `Arrow` group has no strokes, or its first or last endpoint does not touch `from_group` / `to_group` |

| `check_curves_spec` | G001, G002, G006 to G009 for curves and outlines | none: `check_curves` appends exactly the violations of `ViolatesCurve`, each once |

`check_routes_exact` and `check_strokes_exact` say the same of everything `check_routes` and
`check_strokes` append.

These speak of the rule functions, before the exceptions are applied; `check_exact` carries them
to the findings of `check`.

The theorems are about `check` and the scene it is given. Some stages report the same codes on
their own account (a text too large to place, an edge the router could not draw, a chart's own
G002, G013 over a bar); those reports are tested, not proved.

**What a real finding is real of.** All theorems speak of the scene as it is given to the kernel,
whose ink is rounded outward to whole sub-units. A finding is real there. On paper it can be too
strict by up to that rounding: two things a finding holds to be too near can be, before the
rounding, just far enough apart. In the same way a finding about a stroke is real of the square
of its half width swept along it, which reaches further at its ends and corners than a butt or
round end that is drawn. A finding about a curve is real of the kernel's predicates
(`curve_meets_rect_gap`, `pieces_meet_gap`, `transverse_crossing`), the first two of which are proved
never to miss, and can be too strict by the flatness bound of a piece. The third asks the angle of the
legs of the control polygons, which can stand less steeply than the curve itself does.

For routes (T3), with the same exception clause. Two rectangles are *parted* (`Parted c`) when
one of them has no area or at least `c` lies between them on some axis; a segment or mark is
*painted*; the gap below is `INK_GAP` unless said otherwise.

| Theorem | Then |
|---|---|
| `check_sound_joined`, `check_sound_apart` | consecutive segments of an edge join at a corner; the others share no point |
| `check_sound_start`, `check_sound_end` | the first segment of an edge reaches the box it comes from (`StartsAt`), and the last the box it goes to (`EndsAt`) |
| `check_sound_marks` | every mark of an edge meets a segment of it |
| `check_sound_own_marks` | a mark of an edge that stands on segment span `[lo, hi]` keeps a positive gap from every segment of its own edge outside `[lo - 1, hi + 1]` and from every other mark of its edge on disjoint segments (or when either is a head) |
| `check_sound_through_box` | a painted item is parted from every box that holds neither end of its edge; the first segment, the last and a mark need only not overlap the box they join |
| `check_sound_along_border` | a segment is parted from each side of the border of a box that holds an end of its edge, for the sides that run the way it does |
| `check_sound_over_label` | a painted item is parted from the smallest rectangle around every label's ink and slot |
| `check_sound_edges` | painted items of different edges are parted, unless they are two segments that cross (`Crossing`) or they are where two edges of one trunk run as one line (`SharedTrunk`, below) |

The words these use (`Joins`, `StartsAt`, `EndsAt`, `RunningSide`, `Crossing`, `SharedTrunk`) are
defined at the top of [`Route.lean`](../../proofs/Proofs/Route.lean) over items and edges,
without reference to the code; the theorems that relate each to the kernel's predicate say the
predicate is exact.

`SharedTrunk` excuses two items only where the two edges ask for one trunk and the items are on
one line. A segment is excused where it is on the run counted from an end the edges share (the
same box): the legs the two have in common, one for one from that end, then on the next leg one
edge running within the other. The first leg has to be at one port. A corner is judged by the
segments it stands on. A head lies on a segment of the other edge only where both arrive at that
port, or where the other edge has the same head there. Nothing after the two part is excused, and
edges with a box and a trunk name in common but different ports are not excused at all.

A stroke's ink is the square of its half width swept along its segment, at rational
coordinates. `stroke_meets_iff` says the predicate is exact for that shape: it is `true` exactly
when the label's rectangle has area and some such point is within the gap.

The statements are about item indexes and do not mention the code. `is_ancestor_spec` says the
kernel's ancestor test is the transitive closure of `parent` on a well-formed scene.

### Pixel snapping

For a ratio that `ratio` gives (`ratio_spec`: exactly a positive canvas and a positive width of at
most `2^16` pixels), and every coordinate:

| Theorem | Then |
|---|---|
| `snap_spec` | a coordinate `c` of a canvas `W` sub-units wide on `P` pixels lands on `round(c P / W)`, ties upward, clamped to `i32` |
| `snap_monotone` | order and equality of coordinates survive, so joined ends stay joined |
| `snap_keeps_apart`, `snap_keeps_within` | rectangles with a line between them keep it, and what holds a rectangle still holds it |
| `snap_near` | a coordinate moves by at most half a pixel |
| `snap_whole` | with a whole number `k` of pixels to the unit, the whole unit `u` lands on pixel `k u` |
| `snap_width_spec`, `snap_width_positive` | a stroke of positive width covers at least one pixel, and none stays none |
| `snap_rect_spec` | a rectangle's four edges are each snapped |
| `snap_rect_total`, `snap_rect_any_spec` | `snap_rect` returns for every rectangle and ratio; of an inverted rectangle the far edge is the near one, so the result is never inverted |
| `snap_span_spec` | a stroke across its line covers `snap_width` pixels, starting where that many would lie nearest to centred |
| `check_merged_total`, `check_merged_sound`, `check_merged_exact` | `check_merged` returns for any two admitted scenes, and returns `[]` iff no unexcused foreign `(Box\|Label, Box\|Label)` pair that was parted (or both `Label`) before snapping comes to touch or overlap on the snapped grid |

These are about the six functions. That each shape of an export is drawn through them, and that
snapping leaves no overlap, is what the exporters' tests and the second check of the snapped scene
hold, not a theorem. `check` and a size-bound export use that same second check (and `check_merged`
for parted boxes and labels that come to touch, and `check_sound_own_marks` for arrowheads on
their own route). The additional checks of symbols and round corners are tested only.

### The type size on paper

| Theorem | Then |
|---|---|
| `print_size_exact` | for every `i32` input, `print_size_holds` returns, and returns `true` exactly when `em * width_mm * 720 >= min_pt * canvas * 254` |

That this inequality is the one that says "at least `min_pt` points" is arithmetic of units (a
point is `254 / 720` of a millimetre), stated in the function's module and not proved. That `em`
is the smallest type of the figure and `canvas` its width, and that the engine reports G011
exactly on `false`, are tested only. A screen's `min_px` is judged in the engine.

### Track sizing

For a grid's rows or columns, `size_tracks` from an origin, with a gap between each pair of
neighbouring tracks (the size a track takes is its fixed one if it has one, else its content's):

| Theorem | Then, where it answers with offsets |
|---|---|
| `tracks_fit` | there is one place for each track; each is at least its content's size, which is not negative, and exactly its fixed size where it has one. So a fixed size smaller than the content is never placed |
| `tracks_tile` | the first starts at the origin; each next starts exactly its gap, which is not negative, after the one before; they are in order, disjoint and within the coordinate limit; and track `i` ends at the origin plus every size up to its own and every gap before it |

`tracks_placed`: it does answer with offsets whenever the origin is within the limit, there is one
gap between each pair, no size or gap is negative, no fixed size is under its content and no track
ends beyond the limit. `size_tracks_total`: it returns on every input. Which of the named errors
it gives otherwise is tested only.

### Fitted heights

For every `Fit` that `fit_lines` makes (`fit_lines_spec`: exactly for `0 < x`, `0 <= over`,
`x + over < cap <= 65536`, `0 < upem <= 16384`, `0 < size <= 2^24` and capitals at most `2^30`
sub-units high), and every `i32` height:

| Theorem | Then |
|---|---|
| `fit_total` | `fit_lines` returns whatever it is given, and `fit`, `fit_top`, `fit_bottom` return on every height |
| `fit_monotone`, `fit_top_monotone`, `fit_bottom_monotone` | no two heights change order |
| `fit_bounds` | what `fit` gives for a letter is between `fit_bottom` and `fit_top` of the same height |
| `fit_covers` | a point of any letter whose height is between `lo` and `hi` is drawn between `fit_bottom lo` and `fit_top hi` |
| `fit_on_grid` | the baseline stays at zero; a line a letter takes goes to a whole pixel; `0 <` lowercase `<` capitals |
| `fit_level` | an overshoot under half a pixel is levelled, when asked: onto the lowercase's line, the capitals' and the baseline |
| `fit_near` | where neither line needed its floor of a pixel, a height ends at most half a pixel above where the size alone puts it, and less than half a pixel, the levelled overshoot and a sub-unit below; under the levelled band nothing moves |

`fit_covers` is about heights and these functions. That the outline points of a letter are all
put through `fit`, that the rectangle given to the checker is `fit_top` of its highest point and
`fit_bottom` of its lowest, and that both are rounded outward, is the callers' to hold and to
test. It is tested: `tympan-text` for every glyph of the kit's two faces, at seven sizes, and the
audit (`tests/audit`) by the numbers in the SVG as written and as snapped for several widths, to
the last sub-unit, and by the pixels of each line of text painted alone.

### Curve geometry

The pure rational mathematics lives in [`CurveGeom.lean`](../../proofs/Proofs/CurveGeom.lean)
(`quad_flatness_bound`, `cubic_flatness_bound`, `bezier_in_control_hull`,
`bezier_in_swept_chord`, `normal_strip_hit`), and the theorems over the extracted integer
functions live in [`Curve.lean`](../../proofs/Proofs/Curve.lean). On admitted curve pieces
(`PieceAdmissible`: all control points within `COORD_LIMIT = 2^27` and stroke half-width within
`[0, 2^20]`), `BezierSweeps piece x y` means `(x, y) ∈ ℚ²` lies in the swept half-width square
of the exact Bézier curve at some `t ∈ [0, 1]`:

| Function | Theorems | What they say |
|---|---|---|
| `quad_err_1d` | `quad_err_1d_total`, `quad_err_1d_spec`, `curve_ceil_div4_spec`, `curve_abs_i64_spec` | returns on every input; exact outward-rounded `ceil(\|2·ctrl - a - b\| / 4)` on admitted coordinates |
| `cubic_err_1d` | `cubic_err_1d_total`, `cubic_err_1d_spec` | returns on every input; exact outward-rounded `ceil(max(\|3·c1 - 2·a - b\|, \|3·c2 - a - 2·b\|) / 4)` on admitted coordinates |
| `wang_err` | `wang_err_total`, `wang_err_spec` | returns on every piece; on admitted pieces gives the exact per-axis flatness bound, which upper-bounds the rational `L_∞` deviation of the curve from its chord |
| `control_hull_ink` | `control_hull_ink_total`, `control_hull_ink_spec`, `CurveGeom.bezier_in_control_hull` | returns on every piece; exact control-point bounding box grown outward by `half`, containing every rational point of `BezierSweeps` |
| `curve_in_rect` | `curve_in_rect_total`, `curve_in_rect_spec`, `curve_in_rect_sound` | returns on every input; `true` implies every rational point of `BezierSweeps` lies inside `outer` |
| `curve_meets_rect_gap`, `curve_meets_rect` | `curve_meets_rect_gap_total`, `curve_meets_rect_gap_sound`, `curve_meets_rect_total`, `curve_meets_rect_sound`, `curve_hull_near_rect_spec`, `curve_side_i64_spec`, `curve_spans_spec`, `CurveGeom.bezier_in_swept_chord` | return on every input; `false` on admitted inputs implies no rational point of `BezierSweeps` is strictly within `gap` (`INK_GAP` for `curve_meets_rect`) on both axes of a non-empty target rectangle |
| `pieces_meet_gap`, `pieces_meet` | `pieces_meet_gap_total`, `pieces_meet_gap_sound`, `pieces_meet_total`, `pieces_meet_sound`, `curve_axis_overlap_spec`, `curve_normal_overlap_spec` | return on every input; `false` on admitted inputs implies no two rational points of the two pieces' `BezierSweeps` are strictly within `gap` (`INK_GAP` for `pieces_meet`) on both axes (4-axis Minkowski/Helly SAT) |
| `transverse_crossing` | `transverse_crossing_total`, `transverse_crossing_spec`, `transverse_crossing_sound`, `crossing_once` | returns on every pair; on admitted pieces `true` iff neither piece ends where it starts and every leg `u` of the one control polygon and every leg `v` of the other have `4·(u × v)² ≥ \|\|u\|\|²·\|\|v\|\|²` with `u × v` to one side for all (`CrossesWell`); `true` implies that every chord between points of the one curve is 30° or more from every chord between points of the other (`SteepAllAlong`), and that the curves share one point at most. In [`Crossing.lean`](../../proofs/Proofs/Crossing.lean) |

### Shape envelopes and box-anchored captions

The theorems live in [`Shape.lean`](../../proofs/Proofs/Shape.lean) (using the rational convexity
and outward-departure lemmas `rect_in_halfplane_convex` and `outward_halfplane_cubic` from
[`CurveGeom.lean`](../../proofs/Proofs/CurveGeom.lean)). Normals are admitted when
`\|nx\|, \|ny\| ≤ HALFPLANE_NORM_LIMIT = 2^16`:

| Function | Theorems | What they say |
|---|---|---|
| `rect_in_halfplane` | `rect_in_halfplane_total`, `rect_in_halfplane_iff`, `point_in_halfplane_spec` | returns on every input; on admitted ordered rectangles and normals, `true` iff every rational point in `[x0, x1] × [y0, y1]` satisfies `nx·x + ny·y ≤ c` |
| `rect_in_part` | `rect_in_part_total`, `rect_in_part_sound`, `rect_in_part_loop_sound` | returns on every input; `true` implies `r` lies within `part.bounds` and satisfies every half-plane of `part` over `ℚ` |
| `slot_in_shape` | `slot_in_shape_total`, `slot_in_shape_sound`, `slot_in_some_part_sound`, `slot_clears_boundaries_sound` | returns on every input; `true` implies `slot` lies in some `ConvexPart` (when `part_count > 0`) and no rational point of any boundary curve's `BezierSweeps` enters the open interior of `slot` |
| `point_on_port` | `point_on_port_total`, `point_on_port_spec` | returns on every input; exact on admitted points: `true` iff `p` lies in `port.a..port.b`'s bounding box and is collinear with it |
| `outward_dot` | `outward_dot_total`, `outward_dot_spec` | returns on every input; exact `port.nx·(q.x - p0.x) + port.ny·(q.y - p0.y)` on admitted points and normals |
| `port_departure_ok` | `port_departure_ok_total`, `port_departure_ok_sound` | returns on every input; `true` implies `p0` lies on `port` and for all `t ∈ (0, 1]` the cubic Bézier `C(t)` stays strictly in the outward half-space `n·(C(t) - p0) > 0` |
| `check_anchored_caption` | `check_anchored_caption_total`, `check_anchored_caption_exact`, `check_anchored_caption_sound`, `check_anchored_caption_loop_exact` | returns on every input; on admitted rectangles, characterizes all four `CaptionStatus` outcomes (`Ok`, `OverlapsAnchor`, `Detached`, `TooCloseForeign`) exactly |

### Geometry

Every `_spec`-shaped theorem holds for every input: the function returns, and the result is what
is stated.

| Function | Theorems | What they say |
|---|---|---|
| `intersects` | `intersects_iff`, `intersects_symm`, `not_intersects_of_touching` | `true` exactly when some integer point is in both; symmetric; `false` for rectangles that only share a border |
| `intersection` | `intersection_spec` | `None` exactly when no point is in both; otherwise the points of the result are those in both |
| `contains` | `contains_spec`, `contains_eq_true`, `contains_trans`, `contains_mem` | `true` exactly when all four sides are within; transitive; then every point of the inner is in the outer |
| `gap_x`, `gap_y` | `gap_x_spec`, `gap_x_exact` and the `y` pair | the larger of the two side distances, each clamped to `i32`; unclamped for coordinates within the limit |
| `width`, `height` | `width_spec`, `width_exact` and the `height` pair | the side difference, clamped to `i32`; unclamped for coordinates within the limit |
| `in_range` | `in_range_spec` | `true` exactly when all four coordinates have magnitude at most `2^27` |
| `ordered` | `ordered_spec` | `true` exactly when `x0 <= x1` and `y0 <= y1` |
| `Rect::new` | `new_spec` | `Some` of the given coordinates exactly when they are in range and ordered |

### Totality beyond the checker

| Theorem | Then |
|---|---|
| `crossings_total` | on every scene `admit` gives, `crossings` returns: the pairs it pushes are at most the square of the items, since no two edges share a segment |
| `stroke_meets_total` | `stroke_meets` returns for every stroke and rectangle, within the admitted limits or not; what it means is `stroke_meets_iff`, within them |
| `snap_rect_total` | `snap_rect` returns for every rectangle and ratio |

## Not proved

In one place, so that nobody has to collect it from the sections above.

**In the kernel.**

- Which pairs `crossings` lists (that it returns is proved), and which error `size_tracks` gives.
- What the rules do not look at. A label is one item, the smallest rectangle around the ink of
  its lines: that two lines of one text keep apart is tested, not checked.
- Derived `Debug`, and `PartialEq`/`Eq` of the types holding an `Option`, which are left out of
  the translation (`Cargo.toml`).

**Outside the kernel.** Every theorem is about a kernel function and what it is given. That the
figure's drawing is what the kernel was given is not proved. A run checks one part of it, and
refuses the figure (I001) where it fails: every entry of the drawing, as it is written and again on
the pixel grid of an image, stays inside the item it names, or inside a stroke that was checked
(`crates/tympan-engine/src/covered.rs`, over the rectangle round each entry's points and control
points). Two kinds of entry are excepted by name: the backdrop of a zone, which is not an item until
`#503` and is held to the canvas, and the paper that parts a line from what is drawn next, which is no
ink and may reach past its item within the area of the figure. That the check itself is right, and
the rest, is tested only:

- `tympan_export::decimal` roundtrip over all `0..=65536 * 1024` sub-units and their negatives
  (replacing `T7`, run in release mode by `scripts/proofs`);
- the measured rectangles of text contain its ink, symbols paint inside their declared bounds, and
  the exporters draw each item inside its checked rectangle (audited at 4x over every committed
  figure, sequences and timelines among them, by `tests/audit/tests/pixels.rs`);
- every letter's outline is put through `fit`, and the rectangle checked is the fitted one;
- the layout and the snapped export hand the kernel every curve, head and outline they draw, the
  head's rectangle holds the head that is drawn, and a stretch of a dashed line is inside the whole
  line that is checked;
- the chart stage hands the kernel every line it draws, and the drawn ink stays inside the swept
  square; G013 for a label over a bar, and the amounts a G013 message gives;
- every shape of an export is drawn through the snapping functions, and snapping leaves no overlap
  (the snapped scene is checked again);
- the layout places rows and columns where `size_tracks` says;
- for G011 on paper, that `em` is the smallest type of the figure and `canvas` its width, that the
  engine reports on `false`, and that the inequality is the one that says "at least `min_pt`
  points" (a point is `254 / 720` of a millimetre); a screen's `min_px`, which the engine judges;
- the codes some stages report on their own account (a text too large to place, an edge the router
  could not draw, a chart's own G002, G013 over a bar).

## Planned

The theorems, their statements and their schedule are in the
[kernel RFC](../rfcs/2026-12-23-kernel-and-checker.md). The trust statement for the whole
pipeline (what the theorems are conditional on) is in the
[architecture RFC](../rfcs/2026-12-23-architecture.md).

A claim moves from "planned" to "proved" in this file only when `scripts/proofs` (running
`cargo-tauten proofs` over `proofs/gate.sh` in `ghcr.io/tauten-dev/tauten-lean:v2.10.0`) has
recorded it in `proofs/claims.json`: the Lean theorem builds over the Charon/Aeneas translation
of the shipped function, the axiom audit passes, and in-Lean calibration (`proofs/Calibrate.lean`)
passes with zero failures.
