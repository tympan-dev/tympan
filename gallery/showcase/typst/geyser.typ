#import "kit.typ": *
// Lilaq draws a point half as wide as its size says.
#let rows = csv("../geyser.csv", row-type: dictionary)
#let lasted = rows.map(r => float(r.lasted))
#let wait = rows.map(r => float(r.wait))
#chart-page("After a long eruption, a long wait", [Every eruption of Old Grumbler in one season, invented])[
  Wait for the next one
  #lq.diagram(
    width: 100%, height: 92%,
    xlim: (1, 7), ylim: (20, 120),
    xlabel: [The eruption lasted],
    xaxis: (ticks: range(1, 8).map(v => (v, if v == 7 { [7 min] } else { str(v) })), subticks: none, mirror: false),
    yaxis: (ticks: range(20, 121, step: 20).map(v => (v, if v == 120 { [120 min] } else { str(v) })), subticks: none, mirror: false, stroke: white),
    // Lilaq has no tone for a crowd: transparency is the nearest it offers.
    lq.scatter(lasted, wait, size: 10pt, color: blue, alpha: 40%, stroke: none),
    dot(3.1, 112, blue),
    lq.place(3.22, 112, align: left + horizon)[#text(fill: ink, weight: 600)[The day of the earthquake] \ 112.0 min],
  )
]
