#import "kit.typ": *
// Lilaq draws a point half as wide as its size says.
#let rows = csv("../islands.csv", row-type: dictionary)
#let area(r) = float(r.area)
#let kinds(r) = int(r.species)
#let marked = ("Cinder", "Old Garden", "Great Sallow", "Gull Stack")
#let of(name) = rows.find(r => r.island == name)
#let note(x, y, side, name, second) = lq.place(x, y, align: side + horizon, align(side)[
  #text(fill: ink, weight: 600, name) \ #second
])
#chart-page("Larger islands hold more kinds of plant", [The 48 islands of the Sallow Sea, an invented archipelago])[
  Kinds of plant
  #lq.diagram(
    width: 100%, height: 92%,
    xscale: "log", xlim: (0.01, 1000), ylim: (0, 500),
    xlabel: [Area, square kilometres],
    xaxis: (
      ticks: ((0.01, [0.01]), (0.1, [0.1]), (1, [1]), (10, [10]), (100, [100]), (1000, [1,000])),
      subticks: none, mirror: false,
    ),
    yaxis: (ticks: range(0, 501, step: 100).map(v => (v, str(v))), subticks: none, mirror: false, stroke: white),
    lq.scatter(
      rows.map(area), rows.map(kinds),
      size: 18pt, color: blue, stroke: white + 1pt,
    ),
    ..marked.map(name => dot(area(of(name)), kinds(of(name)), blue)),
    note(48, 31, right, [Cinder], [erupted 60 years ago]),
    note(0.7, 142, right, [Old Garden], [monks planted it]),
    note(840, 435, right, [Great Sallow], [318 kinds]),
    note(0.03, 62, right, [Gull Stack], [11 kinds]),
  )
]
