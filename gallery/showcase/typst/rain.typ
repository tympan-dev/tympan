#import "kit.typ": *
#let rows = csv("../rain.csv", row-type: dictionary)
#let stations = rows.map(r => r.station).dedup()
// Months since January 2024.
#let month(stamp) = {
  let (year, month, ..) = stamp.split("-")
  (int(year) - 2024) * 12 + int(month) - 1
}
#let panel(n, name) = {
  let readings = (:)
  for r in rows.filter(r => r.station == name) {
    readings.insert(str(month(r.recorded_at)), float(r.rain_mm))
  }
  // A month with no row breaks the line.
  let x = range(24)
  let y = x.map(m => readings.at(str(m), default: float.nan))
  let (col, row) = (calc.rem(n, 3), calc.quo(n, 3))
  let last = y.last()
  stack(
    spacing: 8pt,
    pad(left: 45pt)[#text(fill: ink, weight: 700, name) #h(2pt) #last mm],
    lq.diagram(
      width: 205pt, height: 132pt,
      xlim: (0, 23), ylim: (0, 200),
      xaxis: (
        ticks: (0, 6, 12, 18).map(m => (m, if row == 0 { [] } else if calc.rem(m, 12) == 0 {
          dated([Jan], str(2024 + calc.quo(m, 12)))
        } else { [Jul] })),
        subticks: none, mirror: false,
        stroke: if row == 0 { 1pt + rgb("#9AA2B6") } else { auto },
      ),
      yaxis: (
        ticks: (0, 100, 200).map(v => (v, {
          let label = if v == 200 { [200 mm] } else { [#str(v)] }
          if col == 0 { label } else { hide(label) }
        })),
        subticks: none, mirror: false, stroke: white,
      ),
      lq.hlines(75, stroke: (paint: slate, thickness: 2pt, dash: (6pt, 4pt))),
      lq.plot(x, y, mark: none, stroke: blue + 2.5pt),
      dot(23, last, blue),
      ..if name == "Saltmarsh" {
        (
          dot(17, readings.at("17"), blue),
          lq.place(16.5, 160, align: center, [#text(fill: ink, weight: 600)[Driest #readings.at("17") mm] \ June 2025]),
          lq.line((17, 130), (17, readings.at("17") + 8), stroke: 1pt + blue),
        )
      },
      ..if name == "Highcombe" {
        (lq.place(1, 55, align: left, text(fill: slate.darken(25%), weight: 600)[Mean, 75 mm]),)
      },
    ),
  )
}
#chart-page("Rain at six stations", [Millimetres a month, with the last month beside each name])[
  #grid(
    columns: 3, column-gutter: 0pt, row-gutter: 16pt,
    ..stations.enumerate().map(((n, name)) => panel(n, name)),
  )
]
