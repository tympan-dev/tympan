// The Tympan kit for Typst with Lilaq: the same fonts, hues, gridlines and size as the
// showcase charts.
#import "@preview/lilaq:0.6.0" as lq

#let ink = rgb("#151C34")
#let muted = rgb("#5F6B85")
#let red = rgb("#D12940")
#let orange = rgb("#F07219")
#let blue = rgb("#2470FA")
#let green = rgb("#2A7E00")
#let cyan = rgb("#008A99")
#let iris = rgb("#7846ED")
#let slate = rgb("#5F6B85")

#let chart-page(title, subtitle, body) = {
  set page(width: 830pt, height: 488pt, margin: 27pt, fill: white)
  set text(font: "DM Sans", size: 13.5pt, fill: muted)
  show: lq.set-grid(stroke: rgb("#E6E8EE") + 1pt)
  show: lq.set-spine(stroke: rgb("#9AA2B6") + 1pt)
  show: lq.set-legend(stroke: none, fill: white)
  stack(
    spacing: 12pt,
    text(font: "Space Grotesk", size: 26pt, weight: 700, fill: ink, title),
    subtitle,
    v(12pt),
    body,
  )
}

// A name at the end of a line, as Tympan writes it, placed by hand in data coordinates.
#let end-name(x, y, name, value, color) = lq.place(x, y, align: left + horizon, pad(
  left: 10pt,
  text(fill: color.darken(35%), weight: 600, name) + [ ] + value,
))
