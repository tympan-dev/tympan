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

```console
$ tympan check chart.toml
```

`data` may instead name a `.csv` or `.json` file beside the figure: `data = "visits.csv"`. A line's `x` rises:
numbers, or dates written `2026`, `2026-03`, `2026-03-01` or `2026-03-01T14:00`. A missing value
(`nan`, an empty cell) leaves a gap. `y` takes `from`, `to`, `title`, `unit` (written in
labels) and `scale = "log"`; a series takes `end_label = false`; a mark's `x` is a value, `"max"` or `"min"` (with
`series` if several); `size = [width, height]`. Up to 8 series. Labels place themselves. Not yet:
several charts, `[[allow]]`.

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

[chart.harvest.data]
fruit = ["Apples", "Pears", "Plums"]
north = [128, 84, 46]
south = [96, 112, 31]
```

```console
$ tympan check bars.toml
```

Bars start at zero, so a `y.from` or `y.to` that leaves it out is G015. `stack = true` piles the series, with
each stack's total; a stack with parts on both sides of zero shows none. `horizontal = true` lays the bars
down, which suits long or many names: names that do not fit are refused, never turned or cut. Each value is
written at its bar and then there is no axis; `values = false` draws the axis instead. A series' name stands
on its bars, or in a key when there is no room.

## Spans of x

`bands` also takes a span of the x axis, in a line or a bar chart: `{ x = ["2026-03", "2026-04"], label = "Works" }`,
or two categories, both included. Its name stands over it (beside it for lying bars). Spans with the same label
are named once. Two spans may not cross.


In a figure with `math = true` the title, subtitle, axis title and unit, series names and the labels and notes of
lines, bands and marks take math between `$`; data does not.
