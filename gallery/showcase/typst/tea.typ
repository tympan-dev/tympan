#import "kit.typ": *
#let data = csv("../tea.csv", row-type: dictionary)
#let col(c) = data.map(r => float(r.at(c)))
#chart-page("Cooling of a cup of tea", [Measured every three minutes, and $T(t) = 21 + 68 e^(-t\/18)$])[
  #lq.diagram(
    width: 85%, height: 290pt,
    xlim: (0, 60), ylim: (0, 100),
    xlabel: [Time $t$ (min)],
    xaxis: (ticks: range(0, 61, step: 10).map(v => (v, str(v))), subticks: none, mirror: false),
    yaxis: (ticks: range(0, 101, step: 20).map(v => (v, str(v) + if v == 100 { "°C" } else { "" })), subticks: none, mirror: false),
    lq.hlines(21, stroke: (paint: slate, thickness: 2pt, dash: "dashed")),
    lq.plot(col("minute"), col("measured"), mark: none, stroke: iris + 2.5pt),
    lq.plot(col("minute"), col("fitted"), mark: none, stroke: orange + 2.5pt),
    lq.scatter((18,), (46.0,), color: orange, size: 7pt),
    lq.place(1, 25.5, align: left, text(fill: slate.darken(25%), weight: 600)[Room, 21°C]),
    lq.place(20, 57, align: left, [#text(fill: ink, weight: 600)[One time constant] \ $tau = 18$ min]),
    end-name(60, 26, $bold("Fit") T(t)$, "23.43", orange),
    end-name(60, 19, "Measured", "22.8", iris),
  )
]
