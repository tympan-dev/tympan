#import "kit.typ": *
#let data = csv("../saturday.csv", row-type: dictionary)
#let x = range(0, data.len()).map(i => i / 2 + 7)
#let col(c) = data.map(r => int(r.at(c)))
#chart-page("Saturday at the bakery", [Sold since the door opened at seven])[
  #lq.diagram(
    width: 100%, height: 100%,
    xlim: (7, 13), ylim: (0, 150),
    ylabel: [Sold],
    xaxis: (ticks: range(7, 14).map(h => {
      let time = (if h < 10 { "0" } else { "" }) + str(h) + ":00"
      (h, if h == 7 { dated(time, [7 Mar]) } else { time })
    }), subticks: none, mirror: false),
    yaxis: (ticks: range(0, 151, step: 25).map(v => (v, str(v))), subticks: none, mirror: false, stroke: white),
    lq.plot(x, col("rolls"), mark: none, stroke: orange + 2.5pt),
    lq.plot(x, col("sourdough"), mark: none, stroke: blue + 2.5pt),
    lq.plot(x, col("rye"), mark: none, stroke: green + 2.5pt),
    dot(10, 30, green),
    dot(13, 131, orange), dot(13, 66, blue), dot(13, 30, green),
    end-name(13, 131, "Rolls", "131", orange),
    end-name(13, 66, "Sourdough", "66", blue),
    end-name(13, 30, "Rye", "30", green),
    lq.place(10.1, 17, align: left, [#text(fill: ink, weight: 600)[Rye sold out] \ all 30 loaves, by ten]),
  )
]
