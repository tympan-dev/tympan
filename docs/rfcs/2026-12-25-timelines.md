---
rfc: "2026-12-25-timelines"
title: "Timelines: spans and milestones in lanes on a time axis"
status: accepted
implementation: complete
authors:
  - claude
created: 2026-12-25
updated: 2026-12-25
issue: https://github.com/tympan-dev/tympan/issues/326
milestone: "0.4.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Timelines: spans and milestones in lanes on a time axis

## Summary and motivation

A timeline is a new kind of chart: lanes down the left, time along the bottom, a bar for each
stretch of work, a diamond for each milestone, and an arrow from a thing to what comes after it.
The author states the lanes in order and, for each item, its lane, its words and its dates.
Tympan stacks what overlaps, places the words, draws the arrows, checks the finished geometry
and draws it with the kit in both themes.

The first report of real use of 0.2.0 names it as a need: plans of a rollout with a lane for
each team, a date axis, milestones and arrows between lanes. Charts are line, bar, area and
scatter, so those figures stayed on another tool.

Other tools draw such figures. What they do not do is say when one is wrong, and a plan drawn as
a timeline can be wrong in ways a checker can see: words over a bar that is not theirs, an item
past the end of the axis and cut off, and **a thing said to come after another that begins
before the other ends**. Tympan refuses each by name.

"Swimlanes" also means a flow of boxes in a lane for each actor, with no time axis. That is a
diagram and Tympan draws it today: a container for each lane, one above the other, each with one
row of `areas` in which `.` leaves a place empty. The guide is to say so (the recipes issue);
nothing here is needed for it.

Outside this decision: how much of a span is done, the longest chain of dependencies, who is
loaded how heavily, working days and holidays, a line for today read from the clock (hard rule
5; a `lines` entry states the day), items that repeat, folding a lane, data read from a file,
and a timeline as a box inside a diagram (#232 settles that for charts).

An issue alone is not enough because this adds a figure kind to the source format, with dates
whose meaning must be fixed.

## Observable behaviour

### Source

```toml
[figure]
title = "Moving the bakery to its new ovens"
alt = "The bakers run trial bakes in January while the fitters install the first oven, then the second by mid March. The bakers learn the ovens for two weeks and the shop sells the first loaves on 2 April."

[chart.move]
kind = "timeline"
lanes = ["Bakers", "Fitters", "Shop"]
spans = [
  { id = "trial", lane = "Bakers", label = "Trial bakes", from = "2027-01-11", to = "2027-02-05" },
  { id = "first", lane = "Fitters", label = "Fit the first oven", from = "2027-01-18", to = "2027-02-12" },
  { id = "second", lane = "Fitters", label = "Fit the second oven", from = "2027-02-15", to = "2027-03-12", after = "first" },
  { id = "learn", lane = "Bakers", label = "Learn the new ovens", from = "2027-03-15", to = "2027-03-26", after = ["second", "trial"] },
  { lane = "Shop", label = "Sell off the old stock", from = "2027-03", to = "2027-03" },
]
points = [
  { lane = "Shop", label = "First loaves on sale", at = "2027-04-02", after = "learn" },
]
lines = [{ x = "2027-03-01", label = "The old lease ends" }]
```

| Key of `[chart.<id>]` | Type | Meaning |
|---|---|---|
| `kind` | `"timeline"` | |
| `lanes` | array of names, or of `{ name, color }` | The lanes, top to bottom. A name is the words drawn; each once |
| `spans` | array of `{ lane, label, from, to, id, color, after }` | A stretch from `from` to `to`. `lane`, `label`, `from` and `to` are required |
| `points` | array of `{ lane, label, at, id, color, after }` | A milestone at `at`. `lane`, `label` and `at` are required |
| `x` | `{ from, to, title }` | The axis. Absent, it fits the items, the lines and the bands, and runs to whole ticks |
| `lines` | array of `{ x, label, color, label_offset }` | A day that matters, drawn down all lanes and named at the top |
| `bands` | array of `{ x = [from, to], label, color }` | A stretch of time behind all lanes, as in any chart |
| `subtitle`, `size` | | As in any chart |

Any other key of a chart (`series`, `y`, `data`, `marks`, `stack`, `panels`, `horizontal`,
`names`) is refused (S003), never ignored. A figure holds one chart, as today.

**Dates.** The forms a chart's x takes: `2027`, `2027-03`, `2027-03-01`, `2027-03-01T14:00`. One
timeline may mix them. **A date names a stretch of time, and a span holds all of it**: `from` is
the beginning of the stretch it names and `to` the end of the stretch it names. So `from =
"2027-03", to = "2027-03"` is the whole of March, and `to = "2027-03-12"` runs to the end of the
twelfth. A point's `at` and a line's `x` stand at the beginning of what they name. Numbers may
stand in place of dates, all or none, for weeks or rounds counted from one: a span from 3 to 5
then runs from 3 to 5. `to` before `from` is S013.

**Nothing is cut off.** With a stated `x.from` or `x.to`, an item that begins before the axis or
ends after it is an error (S013, with the item and the date), as a value outside a stated axis is
in any chart.

**Ids.** An item's `id` is as a box's, and unique in the timeline. `after` names ids, so an item
that another comes after needs one. An item with no `id` is named in reports from its lane and
its words, as a sequence's steps are: `move.shop.sell-off-the-old-stock`.

### `after`

`after = "first"`, or a list of ids, says that this item comes after those. Two things follow.

- **An arrow** from the end of the earlier item to the beginning of this one.
- **A check.** If the dates as written deny it, the figure is refused: all that this item's
  first date (`from`, or `at`) names is over before the earlier item ends. That is an error, a
  new S code, with both dates:

  ```console
  error S0xx after-but-earlier at plan.toml:9:3
    'second' is said to come after 'first', but it begins on 2027-02-08 and 'first' runs to the
    end of 2027-02-12. Move a date, or take 'first' out of `after`.
  ```

  No fix is offered: which date is wrong is the author's to say. Work that runs to 12 March
  with its milestone at 12 March, or the next span from 12 March, is how plans are written and
  denies nothing, so both are allowed; 11 March is refused. March after "to 2027-03" is
  allowed, 12 March after it is refused. A time of day and a number are instants: beginning
  before the earlier item ends is the error. After a milestone, its own day is allowed and the
  day before is not.

  Positions stay what the dates say, so an allowed item may begin left of the earlier one's end:
  by up to a day, or a month where months are written. In one lane it takes the next row by the
  row rule.

`after` naming no item, itself, or a ring of items is S012 or S013 with the names.

### What Tympan places

- **Rows.** Items of one lane that overlap in time cannot share a row. In a lane with no `after`
  arrows, each item in the order written takes the first row of its lane where it and its words
  are clear of what is already there by the kit's gap; a plan without `after` is unchanged. In a
  lane with `after` arrows, rows are chosen independently for that lane so same-lane arrows stay
  straight or a single L and cross-lane arrows sit on the side nearest the other lane (editing an
  item leaves other lanes' rows alone); a lane is as tall as its rows. Everything is deterministic,
  so the same source gives the same figure.
- **Words.** A span's label stands inside its bar when it fits there with the bar's padding,
  else right of the bar, else left of it. A point's label stands right of its diamond, else left.
  Words that find no place are G004 with the room that is missing, and the fixes that were tried:
  a wider `size`, or the label broken where the author marks it with `\n`. Words are never cut,
  turned or shrunk.
- **Bars.** A bar stands for the stretch: it stops half the kit's gap short of each of its two
  dates, so that one stretch of work and the next stand in one row with the gap between them.
  A span too short for the axis to show keeps a bar 8 units wide, centred on the stretch. The
  dates are exact in the report; a diamond is centred on its date.
- **Arrows.** In one row, straight from end to beginning. Otherwise the first fixed form that
  is clear of every bar, label and arrow and runs along no rule, in this order:
  1. An L: from the lower or upper side of the earlier item, at eight units before its end, its
     middle, or eight units after its beginning, then level into the beginning of the later one.
  2. Straight down or up, where one item stands over the other.
  3. Level out of the earlier item's end, then down or up into the later one's top or bottom.
  4. A Z: just off the earlier item's row, level along it, then into the later item from above or
     below. Without it this RFC's own figure has no way from "learn" to the first sale: the words
     of "learn" stand right of its bar, in the way of the only L that could reach.

  An arrow with no clear form is searched for, over the lattice the diagram's router searches
  (the search is in `tympan-model`), from the earlier item's right end, top or bottom into the
  later one's left, top or bottom. A corner costs 120 units of length and a crossing 48: a bend
  must save a visible detour to be worth it, and a long way round costs the eye more than a
  crossing, which W001 names.

  Each corner of an arrow takes the kit's corner radius clamped to half of its two adjoining legs,
  so one short leg no longer flattens the other corners of a long arrow. A leg after a
  corner holds the corner and the head, so that two arrows into one item join well before the
  head. Arrows out of one item share their first stretch and into one item their last. No arrow
  runs along a lane rule or the axis, where it would read as one: a leg beside a rule keeps from
  it what it keeps from a bar, and crossing is fine. Arrows are 1.5 units wide (the kit's
  `[timeline] arrow`), with four fifths of a diagram's head, in the lightest mix of the neutral
  line and the paper, from seven tenths up, that keeps 3:1 against the paper, and else the line.
- **Snapped.** A plan that is `ok` draws as a picture of pixels at its own size and larger, so a
  head keeps more than 2 units from every leg and bend of its own line but the last: each side of
  either moves by at most a pixel there. A way that does not is no way, as one through a bar.
- **Order, and ties.** Arrows are placed in the order their later items are written, and each
  item's `after` as written; all the fixed forms are tried before any search. An arrow that found
  no way is placed before the others and the whole is laid again, at most four times. Among equal
  paths the lattice takes the first of its fixed order of positions and headings. Nothing
  iterates a map, so the same source gives the same figure.
- **Room.** Where an arrow finds no way, first the words beside an item an arrow leaves or comes
  to stand 10 units off it, then the lanes it runs between take more room between rows and above
  and below them, in two steps; an arrow is never squeezed under its clearance. Where an arrow
  has more than four corners, the words are first stood off in the same way, which opens the way
  out between a bar and its words; then the lanes it crosses try more room between rows and at
  their edges; then the words that such an arrow's most direct form runs into are turned to the
  other side of their item, where they fit, at most eight times. Each is kept only if the figure
  then has fewer long arrows, or fewer corners in all.
- **Bound.** All the searches of one figure share 8 million lattice states; when they are spent,
  an arrow still without a way is G018, as one that has none. A search looks only at what stands
  within 96 units of its two ends along the axis.
- **No way, and too many corners.** G018 names the arrow and what stands in its most direct way.
  An arrow of more than four corners is drawn and warned of, W021: at five the eye loses it. For
  both, and for words with no place, a figure of at most 60 items is tried a quarter and a half
  wider and with neighbouring lanes swapped, and the first that clears them is offered.
- **Lines and bands.** A band is a tint behind all lanes, a line runs from its name down to the
  axis. Painted first are the bands, then the gridlines, the lines, the bars, the arrows and the
  words. A line breaks where words stand, as a gridline does, and takes the place of a gridline at
  its own date.
- **The names of lines and bands** have rows of their own above the lanes and stay inside the
  chart. A name stands centred over its day or stretch, else right of its line or from the
  beginning of its band, else left of its line or up to the end of its band. Two names never meet
  and no line runs through the name of another on its way up to its own. Of the arrangements tried,
  in a set order that the axis alone decides, the one taken has, in this order of preference:
  1. every name placed;
  2. the fewest rows;
  3. the most names centred;
  4. the names nearest the lanes.

  A name with no place is G004, and names broken into lines are offered where that was tried and
  works.
- **The axis** is at the bottom with calendar ticks, as on a line chart, and a light line up
  from every tick, since here time is what a reader reads off. A light rule parts the lanes.
  Lane names stand at the left, as a lying bar chart names its categories.

### Looks

A span is drawn as a box is: its role's `fill` inside a border of its `line`, with words in its
`text`, and round corners. A point is a diamond in its role's `line`. An item takes its lane's
colour unless it states one; lanes that state none take blue, orange, jade, iris, cyan, pink,
green and red, in order, passing over those stated: red says late or wrong in a plan. Arrows are the kit's default edge in the theme's neutral. Reference lines are
dashed, a band is a tint of 14 percent of its hue, and both are slate unless they state a colour,
as in every chart; their names are bold, in the hue's text colour. The year under the axis is bold. The axis ends early enough for the
last tick's words to stand centred under their tick.

### Report, codes and limits

A chart's entry in `charts` gains, for a timeline: `"kind": "timeline"`, the axis, each lane with
its number of rows, and `"labels_outside"`, the items whose words did not fit their bar.

`--before` matches items by id and says what moved in time (`second: to 2027-03-12 ->
2027-03-19`), then what followed on the page, as it does for a chart's values.

`[[allow]]` accepts a warning, with the subjects the report gives it: an arrow by both ends
(`move.first>move.second`), a line or an end of a band by its key (`chart.move.lines[0].x`,
`chart.move.bands[0].x[1]`). An error is not accepted (S015).

New codes: the S code, the G code and W021 above. S016 past 24 lanes, 400 items or 400 arrows, which keeps a scene
inside the kernel's 4,096 items. Warnings: the size warnings W005 and W014 as for any figure;
W001 where two arrows cross; W007 where two lines, or a line and the end of a band at another
date, are too close to tell apart. More than 16 lines or 16 bands is S013, as in any chart.

`check --plan` refuses a timeline by name (X004), as it refuses every chart. A GIF of a timeline
is its still, as for every chart.

## Proof obligations

**No kernel change and no new theorem**, and more of a timeline is under the proved rules than
of any other chart, because its parts are what the kernel was made for: upright rectangles, and
lines from one to another.

A timeline reaches the kernel as:

- the chart: a `Box`, the parent of everything;
- every span and point: a `Box` (a point is the square round its diamond);
- every word: a `Label`, whose parent is its bar when it stands inside, else the chart;
- every arrow: an `Edge` from one item's box to another's, with its `Segment`s and its head as a
  `Mark`;
- gridlines, lane rules, the axis and reference lines: `strokes`, one group each. A gridline or
  rule is broken where words stand on it.

The scene's `clearance` is the timeline's gap between bars, 6 unless the kit says otherwise.

| Claim | Code | Standing |
|---|---|---|
| Bars and diamonds are apart by the gap, and inside the chart and the canvas | G003, G002, G001 | **Proved**: `check_sound_boxes` |
| Words inside a bar fit it; words are clear of each other and of every bar not their own | G004, G002, G005 | **Proved**: `check_sound_labels`, `check_sound_label_box`, `check_sound_slot` |
| An arrow passes through no bar and over no words, and keeps off other arrows | G006, G008, G007 | **Proved**: `check_sound_routes` |
| An arrow is one chain from the border of the earlier item to the border of the later | G009 | **Proved**: `check_sound_routes` |
| Words are clear of gridlines, rules and reference lines | G013 | **Proved**: `check_sound_strokes` |
| A bar stands half the gap inside each of its dates and is never under 8 units wide; a diamond stands on its date | | Tested: positions are computed in integers from exact dates, as a chart's are (P16) |
| No item whose dates, as written, are over before what it comes `after` ends | the new S code | Tested |
| Rows: no two items of a lane share a row unless clear | | Follows from G003, proved; that the first free row is taken is tested |
| The stage hands the kernel everything it draws, and the ink stays inside it | | Tested: the pixel audit |

Mutants of the stage, each to be killed by a fixture or a property test: `to` taken as the
beginning of its day; a row chosen without the words beside a bar; an arrow's leg placed without
looking at the bars it passes; `after` checked against the earlier item's beginning; `after` checked against where the later
item begins and not all that its date names, which refuses the same day; a gridline
not broken under words; an item past a stated axis drawn up to the edge.

## Design and boundaries

- `tympan-chart`: the timeline is a kind of chart and lives here, because it uses what charts
  have and stage crates do not depend on each other (hard rule 4): the calendar scale and its
  ticks, dates as exact values, bands over x, reference lines, the chart's box and `size`, the
  report entry.
- `tympan-model`: the timeline's types beside the chart's; item ids.
- `tympan-source`: the keys, the dates with their two meanings (beginning and end of what is
  named), the new S code, S012, S013, S016.
- `tympan-kit`: an optional `[timeline]` table, every key optional with the built-in value when
  absent, so that existing kits keep working: bar height (26), the gap between bars (6), the
  inset of a lane above and below its rows (8), a diamond's size (12), a bar's radius (4) and
  padding (6).
- `tympan-engine`: dispatch, the report, `--before`, the codes. `tympan-export`: unchanged; a bar
  is a rounded rectangle and a diamond a polygon, both drawn today.
- `tympan-kernel`: unchanged. `tympan-layout`'s lattice search moved to `tympan-model`, byte for
  byte the same in diagrams, so that both stages use it; the timeline does not use the router
  around it.

## Compatibility and reversibility

A new value of `kind` and keys that only it reads. No existing figure, kit or report changes and
no existing output changes a byte. An older `tympan` refuses the kind by name.

What is costly to undo once figures use it: the key names, and above all **what `to` means**. It
is fixed here as the end of the stretch it names, because that is how a plan is written and
read: "to the twelfth" includes the twelfth.

## Alternatives

- **A table of its own, `[timeline]`, with its own stage crate**, as sequences have. A sequence
  shares nothing with a chart; a timeline shares the time axis, and a second stage would need
  its own copy of the calendar or a dependency the architecture forbids.
- **Rows of data in columns** (`data` with a column for lanes, one for words, two for dates), as
  other charts read. A plan is written by hand, item by item; four parallel arrays are hard to
  write and to review. Reading a timeline from a file can be added later with the same keys
  naming columns.
- **Boxes on a grid with dates as columns.** The author would place every bar by counting
  columns, and nothing would hold a bar to its date.
- **`to` as the beginning of what it names**, as a mathematician would have it. Every span would
  be drawn a day, a month or a year short of what its author wrote.
- **Arrows with `from` and `to` as `[[edge]]` tables.** `after` on the later item says the same
  in a word, and puts the claim where its check is.
- **Fixed forms only, and no search**, as first accepted. On random plans of 10 to 30 items with
  most items after another, nearly every plan was refused.
- **Refuse an arrow of too many corners.** A plan whose dates and words leave no better way
  would not be drawn at all; a warning says it and lets the author decide.
- **A corner costing 400 units.** Arrows over four corners go from 9.0 to 8.3 % at medium
  density, and some plans gain loops round their items; not taken.
- **Leave it.** Plans stay on another tool, unchecked.

What would change the choice of home: timelines that want something no chart has and charts
cannot share, such as rows the author places by hand.

## Evidence and rollout

Four pull requests, each gated on its own:

1. Source and model: the kind, its keys, dates, ids, `after` with its check, S003 for the keys it
   does not take. A timeline is read and checked and, until the next step, refused a drawing by
   name, as a sequence was.
2. The stage: lanes, rows, bars, diamonds, words, the axis and gridlines, the kit table. The
   bakery figure in both themes at 1x and 2x.
3. Arrows, `lines`, `bands`, `--before`, `[[allow]]`.
4. `tympan guide timeline`, a figure in `gallery/showcase/` beside a Typst baseline, the row of
   `docs/spec/coverage.md`, and the guide's line on lanes of boxes without a time axis.

The finish line: three invented timelines are `ok` in the showcase; a fixture with an item
earlier than what it comes after, one with words that find no place and one with an arrow that
has no route are each refused by name.

## Unresolved questions

None.

## Decision log

- 2026-12-25: Drafted from the first report of real use of 0.2.0, and accepted under the owner's
  delegation the same day. Decided at acceptance: a kind of chart and not a stage of its own;
  items written as rows; `to` is the end of what it names; `after` draws the arrow and checks the
  dates; rows by the order written; arrows from three places and no search; bars, words and
  arrows as boxes, labels and edges, so that the proved rules judge them.
- 2026-12-25: PR 1 (source and model). The S code is S031. A time of day names an instant, as a
  number does: `to = "…T14:00"` ends at 14:00.
- 2026-12-25: The `after` check reads the dates as written, not the positions: the first rule
  refused a milestone on the last day of the work it ends, which denies nothing.
- 2026-12-25: PR 2 (the stage). A bar stops half the gap short of both its dates, always, with a
  least width of 8 units; without it, spans that meet would step down a row each. The padding of
  words in a bar is 6. Unnamed lanes take blue, orange, jade, iris, cyan, pink, green and red:
  red says late or wrong in a plan, so it is the last. Gridlines run up to a bar and are hidden
  by it. The look is settled with these, and with the year under the axis in bold, as a line
  chart writes it. The axis ends early enough for the last tick's words to stand centred.
- 2026-12-25: Until the arrows, lines and bands are drawn, a timeline that states one is refused
  (S003): a report never says `ok` for a picture that leaves part of its source out.
- 2026-12-25: Arrows. The Z is a third form beside the L and the entry from above or below, for
  an earlier item whose own words stand in the way. Arrows are lighter than a diagram's edges.
- 2026-12-25: Lines and bands. Names stand above the lanes and not in them, so that the bars and
  their words stay the easiest thing to read. A line on the very date a band begins or ends is
  not warned of, unlike in a chart: there it is a level that happens to be near, here it says that
  the day begins the stretch. S003 for a timeline with lines or bands is gone.
- 2026-12-25: The search, accepted under the owner's delegation. "Tympan does not search further"
  is withdrawn: fixed forms first, then the lattice search, room, words turned and W021, as
  above. Measured on 200 random plans of 10 to 30 items in 3 to 6 lanes, at three densities (a
  third of the items after another; most after one; all after one, a quarter after two). With
  the fixed forms alone 172 of the sparse and 197 of the medium ones were refused;
  with the search 0 and 8, and 43 of the dense.
  Of the arrows drawn 5.5, 8.2 and 7.3 % turn more than four corners, the mean is 2.1 corners,
  a plan has 1.1, 6.2 and 11.0 crossings, and no leg lies on a rule. Before the rule about rules
  one leg in six did; keeping it off them raised the medium refusals from 6 to 8. Moving one
  date by a day changes about one arrow in six of the plan. A check of 324 arrows takes 4 to
  6 s and of 159 about 3 s on a busy 32-thread machine. A figure drawn smaller than its own
  size may be refused (X002, which names the width it needs): 5 of 187 medium plans at four
  fifths. A hook just before a head is taken only where there is no other way.
- 2026-12-25: `[[allow]]` in a timeline accepts warnings, of every code by the subjects the report
  names, and no error: a bar, its words or an arrow in another's way is a plan that cannot be read,
  and the search has already tried the other places. The draft let it name items and labels too.
