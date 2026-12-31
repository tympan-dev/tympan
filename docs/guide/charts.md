# Tympan: charts

The main guide (`tympan guide`) covers the loop of check, fix and look, which holds for charts too.

## Line charts

A figure with one `[chart.<id>]` and no `areas` is a standalone chart. Naming one or more `[chart.<id>]` ids in `areas` embeds them inside a diagram (with edges and containers) or arranges several charts side by side (timelines stay standalone, S003; multiple charts without `areas` are S004).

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

`data` may instead name a `.csv` or `.json` file beside the figure: `data = "visits.csv"`. A line's `x` rises: numbers, or dates written `2026`, `2026-03`, `2026-03-01` or `2026-03-01T14:00` (a space for `T`, seconds and fractions to a microsecond). Times may end in `Z`, `+02:00` or `UTC` if every row ends alike; export in UTC if offsets differ. Unix time needs `x = { column = "t", time = "unix" }` (or `"unix-ms"`). A `.csv` with semicolons takes `separator = ";"`, and `decimal = ","` for `1,5`. A missing value is empty (`nan` inline, `null` in JSON) and leaves a gap; `NA` is refused. A series that ends early dates its last value. `x` as `{ column = "t", title = "Time, UTC" }` titles the axis. `y` takes `from`, `to`, `title`, `unit` and `scale = "log"`; a series takes `end_label = false`. A `{x}` date is as coarse as all x are. Where all values on an axis are whole, so are its ticks. A mark's `x` is a value, `"max"` or `"min"` (with `series` if several). `[figure] target` says where it is shown; `size = [width, height]` resizes it. Up to 8 series. `label_offset = [dx, dy]` on a mark, line or `y` band nudges it; `[[allow]]` excuses a G013 with `items = ["c.mark[0].label", "c.series[0]"]`.

## A plot for each series

Past a handful of lines, `panels = true` gives each series its own plot on shared scales, up to 16, headed by its name and last value; `columns` is chosen if absent. Long-form data takes `by`: `x = "time"`, `by = "station"` and one `series = [{ column = "rain_mm" }]`. Rows come in any order, series stand in first-seen order (`{ value = "Saltmarsh", label = "Salt marsh", color = "red" }` sets one apart), and missing rows leave a gap. A line or band is in every plot and named once; a mark names its `series`.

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
chart.toml: ok, 0 error(s), 0 warning(s), canvas 814 x 459
contrast, light: text on the paper Lc 98.7 at the least ('visits.subtitle'; needs Lc 80), lines Lc 49.3 ('visits.series[0]'; needs Lc 30)
contrast, dark: text on the paper Lc 86.6 at the least ('visits.subtitle'; needs Lc 80), lines Lc 52.1 ('visits.line[0]'; needs Lc 30)
reading:
  line chart; series: Visitors; x: Jan 2026 to May 2026; y: 0 to 1,200

changes against before.toml:
  values of people: 2 changed, most at Apr 2026: 980 -> 1,200
  y axis: 0 to 1,000 (6 ticks) -> 0 to 1,200 (7 ticks)
  point of visits.mark[0]: Apr 2026, 980 -> Apr 2026, 1,200
  stayed: the x axis
  what the edit names:
    moved 8 up: visits.mark[0].label
    moved 1 right, 21 down: visits.series[0].label
    resized visits.series[0].value: 21.27 x 9.41 -> 20.98 x 9.41, its corner 1 right, 21 down
    resized visits.mark[0].note: 91.83 x 11.92 -> 101.03 x 11.92, its corner 8.13 left, 8 up
  what followed:
    moved 23 down: visits.band[0].label
    moved 40 down: visits.line[0].label
  unmoved: 3 other(s)
```

Series are matched by `column` and rows by their `x`. To compare external data files, keep the old figure and its data file together in their own folder.

## Bar charts

`kind = "bar"` draws bars over categories: `x` is any text, each once, in the order written.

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

Bars start at zero (`y.from`/`y.to` leaving it out is G015). `stack = true` piles series with totals; `horizontal = true` lays bars down; `values = false` draws the axis instead of bar values.

## Area charts

`kind = "area"` fills one series to zero (`bands` are refused; `y.from` above zero is G015). With `stack = true` several series pile up to a whole: every value must be >= 0 (S021), no `marks`, leave totals out (W019); thin layers are named at the right (`named_at_right`).

## Scatter charts

`kind = "scatter"` draws a point for each value (`x` in any order, up to 20,000 points, S016).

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

`names` names rows for marks (`{name}`). Several series draw a key; one series deepens tone where points overlap (W009 counts hidden points).

## Heat maps, calendars and waffle charts

`kind = "heatmap"` draws a 2D category grid (`x`, `y`, `value`, optional `x_order`/`y_order`, `color`, `steps` 2–6, `range`, diverging `mid`/`low_color`/`high_color` (each side deepens away from a pale middle), `values`, `unit`), or an ISO-week calendar (7 weekday rows, up to 53 weeks) when `x` is `YYYY-MM-DD` dates and `y` is omitted. `kind = "waffle"` fills a `rows` × `columns` grid (default 10 × 10, cap 400 cells, S016) column-major bottom-to-top from `parts = [{ label, count, color }]`.

```toml oven.toml
[figure]
title = "Bakehouse oven load and budget"
areas = "load budget"
column_gap = 20
[chart.load]
kind = "heatmap"
size = [320, 170]
x = "hour"
y = "day"
value = "loaves"
color = "orange"
steps = 4
values = true
unit = "loaves"
data = [
  { day = "Mon", hour = "06:00", loaves = 18 }, { day = "Mon", hour = "08:00", loaves = 42 },
  { day = "Tue", hour = "06:00", loaves = 24 }, { day = "Tue", hour = "08:00", loaves = 51 },
]
[chart.budget]
kind = "waffle"
size = [260, 170]
parts = [{ label = "Books", count = 64, color = "blue" }, { label = "Events", count = 36, color = "jade" }]
```

```console
$ tympan check oven.toml
```

## Spans of x

`source = "…"` writes a line under the chart. A band with no `color` is a tint of blue. `bands` also takes `{ x = [from, to], label = "Works" }` (a rule marks its start) on a line or bar chart, or `{ y = ["low", "high"], label = "8 in 10" }` for up to three nested ranges between columns in one `color` (W020 without `label`). With `math = true`, titles, units, series names and labels take math between `$`; data does not.
