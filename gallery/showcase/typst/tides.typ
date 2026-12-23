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
    width: 100%, height: 100%,
    xlim: (0, 48), ylim: (0, 6),
    xaxis: (
      ticks: range(0, 49, step: 6).map(h => {
        let hour = calc.rem(h, 24)
        let time = (if hour < 10 { "0" } else { "" }) + str(hour) + ":00"
        (h, if hour == 0 { dated(time, str(12 + calc.quo(h, 24)) + " Jun") } else { time })
      }),
      subticks: none, mirror: false,
    ),
    yaxis: (ticks: range(0, 7).map(v => (v, if v == 6 { [6 m] } else { str(v) })), subticks: none, mirror: false, stroke: white),
    lq.rect(0, 0, width: 5, height: 6, fill: rgb("#EAEBEF"), stroke: none),
    lq.rect(21.5, 0, width: 7.5, height: 6, fill: rgb("#EAEBEF"), stroke: none),
    lq.rect(45.5, 0, width: 2.5, height: 6, fill: rgb("#EAEBEF"), stroke: none),
    lq.hlines(2, stroke: (paint: red, thickness: 2pt, dash: (6pt, 4pt))),
    lq.plot(data.map(r => at(r.time)), data.map(r => float(r.level)), mark: none, stroke: blue + 2.5pt),
    dot(18.5, 4.96, blue), dot(12.5, 1.0, blue),
    lq.place(24, 6.25, text(fill: ink, weight: 600)[Night]),
    lq.place(14.7, 1.68, align: left, text(fill: red.darken(35%), weight: 600)[Marina sill, 2 m]),
    lq.place(17.6, 5.6, align: right, [#text(fill: ink, weight: 600)[Highest 4.96 m] \ 12 Jun, 18:30]),
    lq.place(12.9, 0.45, align: right, [#text(fill: ink, weight: 600)[Lowest 1.00 m] \ 12 Jun, 12:30]),
  )
]
