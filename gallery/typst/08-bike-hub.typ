#import "kit.typ": *
#show: figure-page.with("A city bike scheme")

// Each spoke has its own port on the hub (shift), so no two edges share a line.
#let hub = (1, 1)
#diagram(
  spacing: (150pt, 30pt),
  bx((0,0), <stations>, "blue", [Stations], note: [40 docks], width: 132pt),
  bx((0,1), <weather>, "slate", [Weather feed], width: 132pt),
  bx((0,2), <help>, "orange", [Help desk], width: 132pt),
  bx(hub, <control>, "iris", [Control room], width: 152pt, height: 76pt),
  bx((2,0), <app>, "blue", [Rider app], width: 132pt),
  bx((2,1), <signs>, "jade", [Street signs], width: 132pt),
  bx((2,2), <van>, "orange", [Repair van], width: 132pt),
  ed("iris", <stations>, (0.62, 0), (0.62, 1), <control>, shift: (0pt, -20pt), label: el("iris")[dock counts], label-pos: 0.25, label-side: left),
  ed("iris", <weather>, <control>, label: el("iris")[rain forecast], label-pos: 0.3),
  ed("iris", <help>, (0.62, 2), (0.62, 1), <control>, shift: (0pt, 20pt), label: el("iris")[fault reports], label-pos: 0.25, label-side: right),
  ed("blue", <control>, (1.38, 1), (1.38, 0), <app>, shift: (-20pt, 0pt), label: el("blue")[free bikes], label-pos: 0.8, label-side: left),
  ed("jade", <control>, <signs>, label: el("jade")[space totals], label-pos: 0.6),
  ed("orange", <control>, (1.38, 1), (1.38, 2), <van>, shift: (20pt, 0pt), label: el("orange")[repair jobs], label-pos: 0.8, label-side: right),
)
