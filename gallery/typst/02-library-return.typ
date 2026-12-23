#import "kit.typ": *
#show: figure-page.with("A returned book")

#diagram(
  spacing: (84pt, 24pt),
  bx((0,1), <slot>, "blue", [Return slot]),
  bx((1,1), <scan>, "iris", [Scan]),
  bx((2,0), <condition>, "orange", [Condition], note: [pages, spine], width: 132pt),
  bx((2,2), <holds>, "iris", [Holds], note: [anyone waiting?], width: 132pt),
  bx((3,1), <cart>, "jade", [Sorting cart]),
  bx((4,1), <shelves>, "jade", [Shelves], shape: shapes.cylinder, height: 70pt),
  ed("iris", <slot>, <scan>, label: el("iris")[book]),
  ed("orange", <scan>, ((), "|-", <condition>), <condition>, label: el("orange")[the copy], label-pos: 0.7, label-side: left),
  ed("iris", <scan>, ((), "|-", <holds>), <holds>, label: el("iris")[the title], label-pos: 0.7, label-side: right),
  ed("jade", <condition>, ((), "-|", <cart>), <cart>, label: el("jade")[grade], label-pos: 0.3, label-side: left),
  ed("jade", <holds>, ((), "-|", <cart>), <cart>, label: el("jade")[shelf or desk], label-pos: 0.3, label-side: right),
  ed("jade", <cart>, <shelves>, label: el("jade")[by number]),
)
