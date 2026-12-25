#import "kit.typ": *
#let data = csv("../river.csv", row-type: dictionary)
#let x = range(data.len()).map(i => i / 4)
#let col(c) = data.map(r => float(r.at(c)))
#chart-page("Will the river reach the footpath?", [Level at Mill Bridge, forecast from 4 March])[
  #lq.diagram(
    width: 100%, height: 100%, xlim: (0, 6), ylim: (0, 3),
    xaxis: (ticks: range(0, 7).map(d => (d, if d == 0 { dated("4 Mar", [2026]) } else { str(4 + d) + " Mar" })), subticks: none, mirror: false),
    yaxis: (ticks: range(0, 7).map(v => (v / 2, str(v / 2) + if v == 6 { " m" })), subticks: none, mirror: false, stroke: white),
    lq.fill-between(x, col("low"), y2: col("high"), fill: blue.lighten(91%), stroke: none),
    lq.fill-between(x, col("low5"), y2: col("high5"), fill: blue.lighten(82%), stroke: none),
    lq.plot((0, 6), (2.4, 2.4), mark: none, stroke: (paint: red, thickness: 2pt, dash: (6pt, 4pt))),
    lq.plot(x, col("expected"), mark: none, stroke: blue + 2.5pt),
    dot(6, 1.12, blue),
    lq.place(0.08, 2.25, align: left + horizon, text(fill: red.darken(35%), weight: 600)[Footpath, 2.4 m]),
    end-name(6, 1.56, "8 forecasts in 10", "", blue),
    end-name(6, 1.32, "5 in 10", "", blue),
    end-name(6, 1.12, "Expected", "1.12", blue),
  )
]
