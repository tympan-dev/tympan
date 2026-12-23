#import "kit.typ": *
#show: figure-page.with("Watering the greenhouse")

#diagram(
  spacing: (72pt, 56pt),
  // Outermost first, so that each inner container is painted over the one around it.
  group(<site>, "Allotment site", (<tank>, <house>), inset: 30pt),
  group(<house>, "Greenhouse", (<bench>, <climate>), inset: 30pt),
  group(<bench>, "Bench A", (<probe>, <valve>), inset: 30pt),
  bx((0,0), <tank>, "blue", [Rain tank]),
  bx((1.5,0), <valve>, "jade", [Drip valve], width: 140pt),
  bx((1.5,1), <probe>, "jade", [Moisture probe], width: 140pt),
  bx((3,1), <climate>, "iris", [Climate unit]),
  bx((4.5,0), <phone>, "orange", [Gardener's phone], width: 156pt),
  ed("jade", <probe>, <valve>, label: el("jade")[dry soil], label-side: left),
  ed("jade", <tank>, <valve>, label: el("jade")[water], label-pos: 0.3),
  ed("iris", <probe>, <climate>, label: el("iris")[readings], label-side: right),
  ed("orange", <climate>, ((), "-|", <phone>), <phone>, label: el("orange")[alerts], label-pos: 0.5, label-side: right),
  ed("jade", <phone>, <valve>, label: el("jade")[water now], label-pos: 0.25, label-side: right),
)
