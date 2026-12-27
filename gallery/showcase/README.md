# Showcase

Larger invented figures, with their committed renders in `renders/`. `./render.sh` draws them and
`cargo test` fails when one is out of date. The 1x PNGs and GIFs fit an 830 px page without
enlargement; the `@2x` PNGs are twice the natural size. A chart's numbers are in the `.csv`
file beside it.

## Boxes

| Figure | Shows |
|---|---|
| [Water for the roof garden](renders/roofgarden.light.png), [source](roofgarden.toml) | what is planned dashed, what is now and then dotted, and the one tank all depends on thick |
| [How the spring reaches the village](renders/waterworks.light.png), [source](waterworks.toml) | words without a box: two remarks, each with a line to what it is about, and a footnote |

## Steps

| Figure | Shows |
|---|---|
| [A week at the pottery](renders/kiln.light.gif), [still](renders/kiln.light.png), [source](kiln.toml) | built up in eight steps with `reveal`: nothing moves, only what is new fades in |

## Timelines

| Figure | Shows |
|---|---|
| [Opening the community boathouse](renders/boathouse.light.png), [source](boathouse.toml) | five lanes and what waits for what, today as a line and a holiday as a band |
| [Festival week at the harbour](renders/festival.light.png), [source](festival.toml) | a week by the day: spans that touch, words on two lines and a lane of milestones |

## Sequences

| Figure | Shows |
|---|---|
| [A cello from the music library](renders/lending.light.png), [source](lending.toml) | six participants over two days: activation bars, a loop, two branches, a note and a gap |
| [A seat on the morning ferry](renders/ferry-seat.light.png), [source](ferry-seat.toml) | numbered requests, a bar opened and closed by hand, two branches |
| [A parcel waits in a locker](renders/parcel.light.png), [source](parcel.toml) | messages to oneself, an option, a repeat and two days passing |

The first is also written for D2 ([picture](d2/lending.png), [source](d2/lending.d2), drawn by
`d2/render.sh`) and for Typst with chronos ([picture](typst/lending.png),
[source](typst/lending.typ), drawn by `typst/render.sh lending`).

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
| [Bakehouse oven load](renders/oven-load.light.png), [source](oven-load.toml) | categorical matrix heat map with perceptual orange ramp, centred values and an empty slot | — |
| [Daily telescope hours](renders/sky-hours.light.png), [source](sky-hours.toml) | full-year ISO-week calendar heat map in jade with month headers and maintenance gaps | — |
| [Town library budget](renders/library-budget.light.png), [source](library-budget.toml) | 100-square waffle chart filled column-major with a checked swatch legend | — |
| [Mill Bridge gauge pipeline](renders/gauge-flow.light.png), [source](gauge-flow.toml) | an embedded river-level chart inside a diagram, with edges entering and leaving its border | — |
| [Harbour conditions at North Pier](renders/twin-tides.light.png), [source](twin-tides.toml) | a line chart and a bar chart arranged side by side in `areas` | — |

In the Typst sources every name and note in the plot is placed by hand, in data coordinates.
`typst/render.sh` draws them.
