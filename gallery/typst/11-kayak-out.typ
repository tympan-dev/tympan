#import "kit.typ": *
#import fletcher.cetz.draw as draw

#show: figure-page.with("Taking a kayak out")

// The kit of the other figures has four hues; these three are the Tympan kit's.
#let more = (
  red: (line: rgb("#D02940"), fill: rgb("#FFEDEC"), text: rgb("#771C25")),
  cyan: (line: rgb("#008A99"), fill: rgb("#E3F6F9"), text: rgb("#094B54")),
  pink: (line: rgb("#D446A1"), fill: rgb("#FFECF6"), text: rgb("#6D1F51")),
)
#let all = hues + more

#let words(c, label, note: none) = {
  set align(center)
  text(fill: all.at(c).text, label)
  if note != none {
    linebreak()
    text(size: 12.5pt, weight: 400, fill: muted, note)
  }
}

// Fletcher has no document, person or cloud: each is drawn here with CeTZ.
#let document-shape(node, extrude, ..) = {
  let (w, h) = node.size.map(x => x / 2)
  draw.merge-path(close: true, {
    draw.line((-w, -h + 6pt), (-w, h), (w, h), (w, -h + 6pt))
    draw.bezier((w, -h + 6pt), (-w, -h + 6pt), (w / 3, -h + 18pt), (-w / 3, -h - 6pt))
  })
}
#let person-shape(node, extrude, ..) = {
  let (w, h) = node.size.map(x => x / 2)
  let neck = h - 32pt
  draw.circle((0pt, h - 14pt), radius: 14pt)
  draw.merge-path(close: true, {
    draw.line((-w, neck - 20pt), (-w, -h), (w, -h), (w, neck - 20pt))
    draw.bezier((w, neck - 20pt), (-w, neck - 20pt), (w * 0.7, neck + 7pt), (-w * 0.7, neck + 7pt))
  })
}
#let cloud-shape(node, extrude, ..) = {
  let (w, h) = node.size.map(x => x / 2)
  draw.merge-path(close: true, {
    draw.bezier((-w * 0.6, -h), (-w * 0.6, h * 0.2), (-w * 1.15, -h), (-w * 1.1, h * 0.2))
    draw.bezier((), (w * 0.25, h * 0.6), (-w * 0.55, h * 1.35), (w * 0.1, h * 1.45))
    draw.bezier((), (w * 0.65, h * 0.1), (w * 0.45, h * 0.95), (w * 0.75, h * 0.6))
    draw.bezier((), (w * 0.6, -h), (w * 1.15, h * 0.1), (w * 1.1, -h))
  })
}

#let box-of(pos, name, c, label, note: none, ..args) = node(
  pos,
  words(c, label, note: note),
  name: name,
  fill: all.at(c).fill,
  stroke: 1pt + all.at(c).line,
  ..args,
)
#let to(c, ..args) = edge(
  ..args.pos(),
  marks: "-|>",
  stroke: 2pt + all.at(c).line,
  label-sep: 6pt,
  ..args.named(),
)
#let say(c, body) = text(size: 13pt, weight: 500, fill: all.at(c).text, body)

#diagram(
  spacing: (88pt, 42pt),
  mark-scale: 70%,
  box-of((1, 0), <ask>, "jade", [Ask for a boat], shape: shapes.pill, width: 170pt, height: 48pt),
  box-of((1, 1), <swim>, "orange", [Can you swim?], shape: shapes.diamond, width: 140pt, height: 52pt),
  box-of((2, 1), <lesson>, "red", [Book a lesson], note: [Saturdays at the pool], shape: shapes.pill, width: 190pt, height: 62pt),
  box-of((0, 2), <forecast>, "cyan", [Tide times], shape: cloud-shape, width: 144pt, height: 70pt),
  box-of((1, 2), <tide>, "orange", [Tide up?], shape: shapes.diamond, width: 140pt, height: 48pt),
  box-of((2, 2), <later>, "red", [Come back later], shape: shapes.pill, width: 170pt, height: 48pt),
  box-of((0, 3), <warden>, "pink", [#v(30pt)Warden], note: [fits your vest], shape: person-shape, width: 120pt, height: 104pt),
  box-of((1, 3), <log>, "iris", [Sign the log], note: [name and hour], shape: document-shape, width: 160pt, height: 74pt),
  box-of((2, 3), <out>, "jade", [Out on the water], shape: shapes.pill, width: 170pt, height: 48pt),
  to("orange", <ask>, <swim>),
  to("red", <swim>, <lesson>, label: say("red")[no], label-side: left),
  to("orange", <swim>, <tide>, label: say("orange")[yes], label-side: left),
  to("cyan", <forecast>, <tide>, dash: (6pt, 4pt)),
  to("red", <tide>, <later>, label: say("red")[no], label-side: left),
  to("iris", <tide>, <log>, label: say("iris")[yes], label-side: left),
  to("iris", <warden>, <log>),
  to("jade", <log>, <out>),
)
