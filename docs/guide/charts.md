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

`data` may instead name a `.csv` or `.json` file beside the figure: `data = "visits.csv"`. `x` must rise:
numbers, or dates written `2026`, `2026-03`, `2026-03-01` or `2026-03-01T14:00`. A missing value
(`nan`, an empty cell) leaves a gap. `y` takes `from`, `to`, `title`, `unit` (written in
labels) and `scale = "log"`; a series takes `end_label = false`; a mark's `x` is a value, `"max"` or `"min"` (with
`series` if several); `size = [width, height]`. Up to 8 series. Labels place themselves. Not yet:
several charts, `[[allow]]`.
