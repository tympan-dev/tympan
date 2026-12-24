#import "kit.typ": *
#let data = csv("../snow.csv", row-type: dictionary)
#let day(s) = { let p = s.split("-").map(int); datetime(year: p.at(0), month: p.at(1), day: p.at(2)) }
#let first = day(data.at(0).week)
#let at(s) = (day(s) - first).days()
#let x = data.map(r => at(r.week))
#let y = data.map(r => float(r.depth_cm))
#chart-page("Snow at the Fennick hut", [Depth on the ground, measured every Monday])[
  #lq.diagram(
    width: 100%, height: 100%, xlim: (0, x.last()), ylim: (0, 175),
    xaxis: (ticks: ((at("2025-12-01"), dated("Dec", [2025])), (at("2026-01-01"), dated("Jan", [2026])), (at("2026-02-01"), "Feb"), (at("2026-03-01"), "Mar"), (at("2026-04-01"), "Apr"), (at("2026-05-01"), "May")), subticks: none, mirror: false),
    yaxis: (ticks: range(0, 176, step: 25).map(v => (v, str(v) + if v == 175 { " cm" })), subticks: none, mirror: false, stroke: white),
    lq.fill-between(x, y, fill: blue.lighten(82%), stroke: none),
    lq.plot(x, y, mark: none, stroke: blue + 2.5pt),
    dot(at("2026-02-23"), 148, blue),
    lq.place(at("2026-02-23"), 163, align: center + horizon)[#text(fill: ink, weight: 600)[Deepest, 148 cm] \ 23 Feb 2026],
  )
]
