#import "kit.typ": *
#let data = csv("../greenhouse.csv", row-type: dictionary)
#let x = range(1, 13)
#let col(c) = data.map(r => float(r.at(c)))
#let months = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
#chart-page("Where the tomatoes are happy", [Mean daytime temperature by month])[
  #lq.diagram(
    width: 100%, height: 100%,
    xlim: (1, 12), ylim: (0, 40),
    xaxis: (ticks: range(1, 13, step: 2).map(m => (m, if m == 1 { dated(months.at(0), [2026]) } else { months.at(m - 1) })), subticks: none, mirror: false),
    yaxis: (ticks: (0, 10, 20, 30, 40).map(v => (v, str(v) + if v == 40 { "°C" } else { "" })), subticks: none, mirror: false, stroke: white),
    lq.rect(1, 18, width: 11, height: 9, fill: rgb("#E0EDDA"), stroke: none),
    lq.place(1.15, 28.4, align: left, text(fill: green.darken(35%), weight: 600)[Tomatoes like 18 to 27°C]),
    lq.plot(x, col("glass"), mark: none, stroke: red + 2.5pt),
    lq.plot(x, col("wall"), mark: none, stroke: orange + 2.5pt),
    lq.plot(x, col("field"), mark: none, stroke: cyan + 2.5pt),
    dot(12, 13.9, red), dot(12, 7.8, orange), dot(12, 4.6, cyan),
    end-name(12, 13.9, "Glasshouse", "13.9", red),
    end-name(12, 7.8, "South wall", "7.8", orange),
    end-name(12, 4.6, "Open field", "4.6", cyan),
  )
]
