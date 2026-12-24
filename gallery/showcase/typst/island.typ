#import "kit.typ": *
#let data = csv("../island.csv", row-type: dictionary)
#let x = range(data.len())
#let parts = (("tide", blue, 1, 31, "Tide"), ("hydro", cyan, 1, 104, "Hydro"), ("wind", iris, 1, 191, "Wind"), ("sun", orange, 5.8, 187, "Sun"), ("diesel", slate, 1, 281, "Diesel"))
#let sums = (x.map(_ => 0.0),)
#for (c, ..) in parts { sums.push(sums.last().zip(data).map(((s, r)) => s + float(r.at(c)))) }
#let months = ("Jan", "Apr", "Jul", "Oct")
#chart-page("Where the island gets its power", [Megawatt hours a month])[
  #lq.diagram(
    width: 100%, height: 100%, xlim: (0, 23), ylim: (0, 400),
    xaxis: (ticks: range(0, 8).map(q => (q * 3, if calc.rem(q, 4) == 0 { dated("Jan", str(2024 + calc.quo(q, 4))) } else { months.at(calc.rem(q, 4)) })), subticks: none, mirror: false),
    yaxis: (ticks: range(0, 401, step: 100).map(v => (v, str(v) + if v == 400 { " MWh" })), subticks: none, mirror: false, stroke: white),
    ..parts.enumerate().map(((i, p)) => lq.fill-between(x, sums.at(i), y2: sums.at(i + 1), fill: p.at(1), stroke: white + 1.5pt)),
    ..parts.map(p => lq.place(p.at(2), p.at(3), align: center + horizon, text(fill: white, weight: 600, p.at(4)))),
  )
]
