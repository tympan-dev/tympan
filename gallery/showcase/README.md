# Showcase

Larger invented figures, with their committed renders in `renders/`. `./render.sh` draws them and
`cargo test` fails when one is out of date. A chart's numbers are in the `.csv` file beside it.

## Charts

| Figure | Shows | The same in Typst with Lilaq |
|---|---|---|
| [Tides](renders/tides.light.png), [source](tides.toml) | timestamps over two days, the nights shaded, a level line, the highest and lowest points | [picture](typst/tides.png), [source](typst/tides.typ) |
| [Bakery Saturday](renders/saturday.light.png), [source](saturday.toml) | three counts over a morning, named at their ends | [picture](typst/saturday.png), [source](typst/saturday.typ) |
| [Greenhouse](renders/greenhouse.light.png), [source](greenhouse.toml) | a year by month, with a band for the range that is wanted | [picture](typst/greenhouse.png), [source](typst/greenhouse.typ) |
| [Cup of tea](renders/tea.light.png), [source](tea.toml) | measurements beside a fitted curve, with math | [picture](typst/tea.png), [source](typst/tea.typ) |
| [Snow at the Fennick hut](renders/snow.light.png), [source](snow.toml) | one area from zero over a winter, its deepest week marked | [picture](typst/snow.png), [source](typst/snow.typ) |
| [Where the island gets its power](renders/island.light.png), [source](island.toml) | five sources stacked over two years, each named in its layer | [picture](typst/island.png), [source](typst/island.typ) |
| [Larger islands hold more kinds of plant](renders/islands.light.png), [source](islands.toml) | 48 islands as points on a log scale, four of them named | [picture](typst/islands.png), [source](typst/islands.typ) |
| [After a long eruption, a long wait](renders/geyser.light.png), [source](geyser.toml) | 1,501 points in two crowds, deeper where more lie, one named | [picture](typst/geyser.png), [source](typst/geyser.typ) |
| [Will the river reach the footpath?](renders/river.light.png), [source](river.toml) | a forecast's likely range inside a wider one, over them the line and a level | [picture](typst/river.png), [source](typst/river.typ) |
| [Rain at six stations](renders/rain.light.png), [source](rain.toml) | a plot a station from data with one reading a row, one month missing | [picture](typst/rain.png), [source](typst/rain.typ) |

In the Typst sources every name and note in the plot is placed by hand, in data coordinates.
`typst/render.sh` draws them.
