// The Tympan kit, light theme, for Typst with Fletcher.
#import "@preview/fletcher:0.5.8" as fletcher: diagram, node, edge, shapes

#let ink = rgb("#151C34")
#let muted = rgb("#5F6B85")
#let hues = (
  iris: (line: rgb("#7846ED"), fill: rgb("#F2ECFD"), text: rgb("#463190")),
  orange: (line: rgb("#F07219"), fill: rgb("#FEF1E8"), text: rgb("#824726")),
  jade: (line: rgb("#00A887"), fill: rgb("#E6F6F3"), text: rgb("#0A625E")),
  blue: (line: rgb("#2470FA"), fill: rgb("#E9F1FE"), text: rgb("#1C4697")),
  slate: (line: rgb("#5F6B85"), fill: rgb("#EFF0F3"), text: rgb("#3A4460")),
)

// Page, fonts and title. `body` is the diagram.
#let figure-page(title, body) = {
  set page(width: auto, height: auto, margin: 28pt, fill: white)
  set text(font: "DM Sans", size: 16pt, weight: 600, fill: ink, top-edge: "cap-height", bottom-edge: "baseline")
  set par(leading: 0.6em)
  stack(
    spacing: 24pt,
    text(font: "Space Grotesk", size: 22pt, weight: 700, tracking: -0.01em, title),
    body,
  )
}

// A box label with an optional quieter second line.
#let lab(c, label, note: none) = {
  set align(center)
  text(fill: hues.at(c).text, label)
  if note != none {
    linebreak()
    text(size: 12.5pt, weight: 400, fill: muted, note)
  }
}

// A plain box in hue `c`.
#let bx(pos, name, c, label, note: none, width: 112pt, ..args) = node(
  pos,
  lab(c, label, note: note),
  name: name,
  fill: hues.at(c).fill,
  stroke: 1pt + hues.at(c).line,
  corner-radius: 9pt,
  width: width,
  height: if note == none { 50pt } else { 60pt },
  ..args,
)

// An edge drawn in hue `c` (the destination's hue). Extra arguments go to Fletcher: vertices,
// label, label-side, label-pos, bend and so on.
#let ed(c, ..args) = edge(
  ..args.pos(),
  marks: "-|>",
  stroke: 2pt + hues.at(c).line,
  corner-radius: 8pt,
  label-sep: 6pt,
  ..args.named(),
)
#let el(c, body) = text(size: 13pt, weight: 500, fill: hues.at(c).text, body)

// A container around named nodes, with its small tracked heading at the top left (or in
// another `corner`, moved by `dy` out of the padding, when an edge needs the top).
#let group(name, heading, members, inset: 24pt, corner: top + left, dy: -20pt, ..args) = node(
  enclose: members,
  name: name,
  align(corner, move(dy: dy, text(
    font: "Space Grotesk", size: 12pt, weight: 600, tracking: 0.07em, fill: muted, upper(heading),
  ))),
  fill: rgb("#F5F6FA"),
  stroke: 1pt + rgb("#D9DCE8"),
  corner-radius: 12pt,
  inset: inset,
  snap: false,
  ..args,
)
