#import "kit.typ": *
#let data = csv("../tides.csv", row-type: dictionary)
#let at(s) = {
  let (day, time) = s.split("T")
  let (_, _, d) = day.split("-")
  let (h, m) = time.split(":")
  (int(d) - 12) * 24 + int(h) + int(m) / 60
}
#chart-page("Selkie Harbour, 12 and 13 June", [Water level above chart datum, forecast half hourly])[
  #lq.diagram(
    width: 100%, height: 310pt,
    xlim: (0, 48), ylim: (0, 6),
    xaxis: (
      ticks: range(0, 49, step: 6).map(h => (h, str(calc.rem(h, 24)).clusters().join() + ":00")),
      subticks: none, mirror: false,
    ),
    yaxis: (ticks: range(0, 7).map(v => (v, if v == 6 { [6 m] } else { str(v) })), subticks: none, mirror: false),
    lq.rect(0, 0, width: 5, height: 6, fill: rgb("#EAEBEF"), stroke: none),
    lq.rect(21.5, 0, width: 7.5, height: 6, fill: rgb("#EAEBEF"), stroke: none),
    lq.rect(45.5, 0, width: 2.5, height: 6, fill: rgb("#EAEBEF"), stroke: none),
    lq.hlines(2, stroke: (paint: red, thickness: 2pt, dash: "dashed")),
    lq.plot(data.map(r => at(r.time)), data.map(r => float(r.level)), mark: none, stroke: blue + 2.5pt),
    lq.place(24, 5.7, text(fill: ink, weight: 600)[Night]),
    lq.place(3, 1.7, align: left, text(fill: red.darken(35%), weight: 600)[Marina sill, 2 m]),
    lq.place(31, 5.45, align: left, [#text(fill: ink, weight: 600)[Highest 4.96 m] \ 13 Jun, 07:00]),
    lq.place(0.5, 0.55, align: left, [#text(fill: ink, weight: 600)[Lowest 0.99 m] \ 12 Jun, 00:00]),
  )
]
