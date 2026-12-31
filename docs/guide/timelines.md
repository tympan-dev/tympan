# Tympan: timelines

A plan on a time axis: lanes down the left, a bar for each stretch of work, a diamond for each
milestone, and an arrow from a thing to what comes after it. The main guide (`tympan guide`)
covers the loop of check, fix and look, which holds here too.

| What the reader should see | Use |
|---|---|
| Who does what when, and what waits for what | A timeline |
| How a number changes over time | A line or bar chart: `tympan guide charts` |
| Who hands what to whom, without dates | Boxes in a container for each lane: `tympan guide recipes` |
| Who calls whom, in order | A sequence: `tympan guide sequence` |

```toml plan.toml
[figure]
title = "The night market opens in June"
alt = "The town grants a licence on 5 April, the crew then paves the square and hangs the lights, cooks are chosen in April and trained in May, and the market opens on 5 June. Stall fees go up on 1 May; the river may flood from 10 to 23 May."
target = { width_px = 830 }

[chart.market]
kind = "timeline"
lanes = ["Crew", "Town", "Cooks"]
spans = [
  { id = "review", lane = "Town", label = "Review the plans", from = "2027-03-01", to = "2027-03-26" },
  { id = "pave", lane = "Crew", label = "Pave the square", from = "2027-04-12", to = "2027-04-30", after = "licence" },
  { id = "lights", lane = "Crew", label = "Hang lights", from = "2027-05-03", to = "2027-05-21", after = "pave" },
  { id = "choose", lane = "Cooks", label = "Choose the cooks", from = "2027-04", to = "2027-04" },
  { id = "train", lane = "Cooks", label = "Train them", from = "2027-05-03", to = "2027-05-28", after = "choose" },
]
points = [
  { id = "licence", lane = "Town", label = "Licence", at = "2027-04-05", after = "review" },
  { id = "opening", lane = "Town", label = "Opening night", at = "2027-06-05", after = ["lights", "train"] },
]
lines = [{ x = "2027-05-01", label = "Fees go up", color = "red" }]
bands = [{ x = ["2027-05-10", "2027-05-23"], label = "High water", color = "cyan" }]
```

```console
$ tympan render plan.toml -o plan.svg
```

## What to state

- **`lanes`**: names from top to bottom, or `{ name = "Crew", color = "jade" }`. Unnamed colours
  are given in order. At most 24 lanes, and 400 spans and points together.
- **`spans`**: `lane`, `label`, `from` and `to`. **`points`**: `lane`, `label` and `at`. Either
  may have an `id`, a `color` and `after`.
- **Dates** are `2027`, `2027-03`, `2027-03-01` or `2027-03-01T14:00`, mixed as you like. A span
  holds all of its last date: `to = "2027-03-26"` runs to the end of that day, and `from =
  "2027-04", to = "2027-04"` is the whole of April. A point and a line stand at the beginning of
  theirs. Plain numbers do as well, for weeks or rounds, but then for everything.
- **`after`**: an `id` or a list of them. It draws the arrow and checks the dates. It moves
  nothing: the dates alone say where an item stands.
- **`source`** writes where the data is from, under the chart.
- **`lines`** mark a day that matters down all lanes, **`bands`** a stretch of time behind them.
  Tympan reads no clock: for today, state a line with the date. Give either a `color` only where it means
  something.
- **`x`**: `{ from, to, title }`. Without it the axis holds everything and ends at whole ticks.
  With it, nothing is cut off: an item outside is S013.
- **`size`**: `[width, height]`; the standard width is 774. The height must hold all lanes, so
  state it with room to spare, or leave `size` out.

Any other key of a chart is refused. `label_offset` is for the name of a line only.

## What Tympan decides

- **Rows.** In a lane with no `after` arrows, each item in the order written takes the first row
  where it and its words are clear. Where a lane has `after` arrows, Tympan chooses rows within
  that lane independently so same-lane arrows stay straight or a single L and cross-lane arrows
  leave from the near side of the lane. A long label beside a short bar can push the next item
  down a row.
- **Words** stand inside their bar where they fit; if a single-line label is too wide for a
  short bar, Tympan first tries breaking it into two balanced lines inside the bar (growing the
  bar's height to hold them), and only if it still does not fit sets it outside, right of the
  bar else left. Outside words sit close to their own bar (at most the kit's label gap away)
  and keep at least twice that gap from the next item on the row, pushing that item to another
  row if needed. Words are never cut, turned or shrunk; `\n` in a label breaks it where you say.
- **Arrows** run straight along a row, or bend from one lane into another, the long way round
  where the short one is taken. They pass through no bar and no words, and run along no rule.
- **Names of lines and bands** stand above the lanes; where two would meet, one moves to the side
  of its line or up a row.

You steer with the order of the lanes, the order of the items, the length of the labels and the
length of the axis. There is no key that places an item.

## A plan that reads well

- Labels of one to three words. The bar already says when, and the lane says who.
- Put the lane that others lead to or wait for **between** them. Above, `Town` stands in the
  middle: arrows reach the opening from both sides, and none crosses another.
- State `after` where the wait is news. An arrow for every pair that follows on in a lane adds
  lines and no knowledge.
- One or two lines or bands. Each takes attention from the bars.
- Ten to twenty items for one picture. Past that, make one figure for the whole and one a team.
- `target = { width_px = 830 }` in `[figure]` warns when type gets too small where it is shown.

## When it is refused

Do first what the `fixes` of the report say: each was tried.

| Code | What it means | What to do |
|---|---|---|
| G004 on an item | Its words have no room right or left of the bar | Shorten the label or break it with `\n`; end the axis later with `x`; a wider `size` |
| G004 on a line or band | Its name and those beside it stand in each other's way | The same, or take out a name that says little |
| G018 | No way is found for an arrow past bars and words | Another order of the lanes, which cures the most; a wider `size`; a shorter label on an item near the arrow; or take the id out of `after` where the order is plain without it |
| S031 | An item said to come `after` another is over before that one ends | One of the two dates is wrong, or the `after` is. Find out which: never move a date only to make it pass |
| S013 | A date outside a stated axis, or a span that ends before it begins | Correct the date, or widen `x` |
| W001 | Two arrows cross | Another order of the lanes or the items |
| W021 | An arrow turns more than four corners, too many to follow | As for G018, the order of the lanes first |
| W007 | Two lines, or a line and the end of a band, look like one | Keep one, or show less time on a wider chart |

A wrong date is what S031 is for. After a span to 26 March, 26 March itself is allowed, 25 March
is not.

A report names an item by its `id`, `market.pave`, and an arrow by both ends,
`market.licence>market.pave`. `check --before OLD` compares two versions of a timeline: items
match by `id` (or by lane, label and order when no `id` is stated), reporting moved dates, row
and arrow changes, and added or removed items. A warning that is meant, never an error, is
accepted by an `[[allow]]` with its `code`, `items` as the report names them and a `reason`.
`check --plan` gives no plan for a timeline (X004): give another app the picture.
