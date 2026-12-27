# Tympan: charts

The main guide (`tympan guide`) covers the loop of check, fix and look, which holds for charts too.

## Line charts

A figure with one `[chart.<id>]`, and no `areas` or boxes, is a chart.

```toml chart.toml
[figure]
title = "Visitors at the garden"
alt = "Monthly visitors, rising from January to June."

[chart.visits]
subtitle = "People a month"
x = "month"
y = { from = 0 }
series = [{ column = "people", label = "Visitors", color = "jade" }]
lines = [{ y = 800, label = "Target {y}", color = "orange" }]
bands = [{ y = [250, 450], label = "Usual {y}" }]
marks = [{ x = "max", label = "Best month", note = "{y} in {x}" }]

[chart.visits.data]
month = ["2026-01", "2026-02", "2026-03", "2026-04", "2026-05"]
people = [310, 340, nan, 980, 620]
```

`data` may instead name a `.csv` or `.json` file beside the figure: `data = "visits.csv"`. A line's `x` rises: numbers,
or dates written `2026`, `2026-03`, `2026-03-01` or `2026-03-01T14:00` (a space for the `T`, seconds and fractions to a
microsecond are read). Times may end in `Z`, `+02:00` or `UTC` if every row ends alike; they are shown as written, so
export in UTC if offsets differ. Unix time needs `x = { column = "t", time = "unix" }` (or `"unix-ms"`). A `.csv` with
semicolons takes `separator = ";"`, and `decimal = ","` for numbers written `1,5`. A missing value is left empty (`nan`
inline, `null` in JSON) and leaves a gap; `NA` is refused. A series that ends early dates its last value. `x` as `{
column = "t", title = "Time, UTC" }` titles the axis. `y` takes `from`, `to`, `title`, `unit` (written in labels and on
the top y label) and `scale = "log"`; a series takes `end_label = false`. A `{x}` date is as coarse as all x are: `Jun
2025` where each begins a month. A mark's `x` is a value, `"max"` or `"min"` (with `series` if several). `[figure] target`
says where it is shown; `size = [width, height]` resizes it. Up to 8 series. Labels place themselves; `label_offset = [dx, dy]` on a mark, line or `y` band nudges
one, and `[[allow]]` excuses a G013 with `items = ["c.mark[0].label", "c.series[0]"]`. Not yet: several charts.

## A plot for each series

Past a handful of lines, `panels = true` gives each series its own small plot on shared scales, up to 16, headed by its
name and last value; `columns` is chosen if absent. Data with one value a row, as exports write it, takes `by`: `x =
"time"`, `by = "station"` and one entry `series = [{ column = "rain_mm" }]`. Rows come in any order, series stand in
the order their names first appear (`{ value = "Saltmarsh", label = "Salt marsh", color = "red" }` sets one apart), and
a time with no row, or no value, is a gap. A line or band, over x too, is in every plot and named once; a mark names
its series, as `series = "North"`.

## Refining a chart

Keep a copy, edit, and ask what the edit did, as for a diagram:

```console
$ cp chart.toml before.toml
```
```toml into chart.toml
[chart.visits.data]
people = [310, 340, nan, 1200, 660]
```

```console
$ tympan check chart.toml --before before.toml --format text
chart.toml: ok, 0 error(s), 0 warning(s), canvas 830 x 488
contrast, light: text on the paper 6.03 to 1 at the least ('visits.subtitle'; needs 4.5)
contrast, dark: text on the paper 7.98 to 1 at the least ('visits.subtitle'; needs 4.5)

changes against before.toml:
  values of people: 2 changed, most at Apr 2026: 980 -> 1,200
  y axis: 0 to 1,000 (6 ticks) -> 0 to 1,200 (7 ticks)
  point of visits.mark[0]: Apr 2026, 980 -> Apr 2026, 1,200
  stayed: the x axis
  what the edit names:
    moved 1 left, 9 up: visits.mark[0].label
    moved 1 left, 21 down: visits.series[0].label
    resized visits.series[0].value: 24.88 x 10.34 -> 25.94 x 10.34, its corner 1 left, 21 down
    resized visits.mark[0].note: 106.57 x 13.51 -> 114.79 x 13.51, its corner 8.43 left, 9 up
  what followed:
    moved 23 down: visits.band[0].label
    moved 40 down: visits.line[0].label
  unmoved: 3 other(s)
```

Series are matched by `column` and rows by their `x`. Each version reads the data file beside it: to compare data, keep the old figure and its
data file together in a folder of their own. Where both name one file, the comparison says so, since what the file held before is not known.

## Bar charts

`kind = "bar"` draws bars over categories: `x` is then any text, each once, drawn in the order written.

```toml bars.toml
[figure]
title = "Fruit picked at the allotments"
alt = "Crates by fruit for two orchards; the north picked more apples, the south more pears."
[chart.harvest]
kind = "bar"
x = "fruit"
series = [{ column = "north", label = "North" }, { column = "south", label = "South" }]
data = { fruit = ["Apples", "Pears", "Plums"], north = [128, 84, 46], south = [96, 112, 31] }
```

Bars start at zero, so a `y.from` or `y.to` that leaves it out is G015. `stack = true` piles the series, with each
stack's total; a stack with parts on both sides of zero shows none. `horizontal = true` lays the bars down, which suits
long or many names: names that do not fit are refused, never turned or cut. Each value is written at its bar and then
there is no axis; `values = false` draws the axis instead. A series' name stands on its bars, or in a key when there is
no room.

## Area charts

`kind = "area"` fills one series from its line to zero: an amount, as of snow or stock. `lines` and `marks` work as in
a line chart, a missing value is a gap, `bands` are refused. The axis holds zero: a `y.from` above it is G015.

With `stack = true` several series pile up to a whole, the first at the foot: put the steadiest there. Every value must
be given, 0 for none, and none is below zero (S021); there are no `marks`. A name stands in its layer, or at the right
if the layer is too thin; the report lists those in `named_at_right`. Leave a total out: it is the top (W019).

## Scatter charts

`kind = "scatter"` draws a point for each value and joins none: `x` is numbers or times in any order.

```toml towns.toml
[figure]
title = "Larger towns have more libraries"
alt = "Libraries against people for three towns; Northby has far more than its size suggests."
[chart.towns]
kind = "scatter"
x = { column = "people", scale = "log", title = "People" }
y = { title = "Libraries" }
series = [{ column = "libraries" }]
names = "town"
marks = [{ name = "Northby", label = "{name}", note = "{y} libraries" }]
data = { town = ["Ash", "Northby", "Oxley"], people = [900, 6100, 38000], libraries = [1, 11, 6] }
```

`names` is a column naming the rows: a mark finds its point by `name`, and `{name}` writes it. Name the few that
matter. Several series are groups, each a column with gaps where a row is another's, named in a key. A deeper tone means
more points there, but only in a chart of one series; two or more keep plain hues, and tone says nothing. W009 counts
the points hidden by others; past 20,000 points a chart is refused (S016).

## Spans of x

`bands` also takes a span of the x axis, in a line or a bar chart: `{ x = ["2026-03", "2026-04"], label = "Works" }`,
or two categories, both included. Its name stands over it (beside it for lying bars). Spans with the same label are
named once. Two spans may not cross.

`bands = [{ y = ["low", "high"], label = "8 in 10" }]` names two columns and draws the range between them, as of a
forecast, in a line chart. Give it its line's `color`. A row without both is a gap. Up to three may lie inside one
another at every row, in one colour: each is a step deeper, so `label` each (W020). Ranges that cross are refused.

In a figure with `math = true` the title, subtitle, axis title and unit, series names and the labels and notes of
lines, bands and marks take math between `$`; data does not.
