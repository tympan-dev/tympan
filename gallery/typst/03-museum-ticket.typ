#import "kit.typ": *
#show: figure-page.with("One ticket, four readers")


// A shared trunk out of the source (the vertex at 0.55), then one straight branch per reader.
#diagram(
  spacing: (196pt, 24pt),
  bx((0,1.5), <ticket>, "blue", [Ticket issued], note: [at desk or online], width: 156pt),
  bx((1,0), <receipt>, "iris", [Email receipt], width: 132pt),
  bx((1,1), <door>, "jade", [Door list], width: 132pt),
  bx((1,2), <count>, "jade", [Visitor count], width: 132pt),
  bx((1,3), <audio>, "orange", [Audio guides], width: 132pt),
  ed("iris", <ticket>, (0.42, 1.5), ((), "|-", <receipt>), <receipt>, shift: (-15pt, 0pt), label: el("iris")[price paid], label-pos: 0.85, label-side: left),
  ed("jade", <ticket>, (0.52, 1.5), ((), "|-", <door>), <door>, shift: (-5pt, 0pt), label: el("jade")[name], label-pos: 0.75, label-side: left),
  ed("jade", <ticket>, (0.52, 1.5), ((), "|-", <count>), <count>, shift: (5pt, 0pt), label: el("jade")[time slot], label-pos: 0.75, label-side: left),
  ed("orange", <ticket>, (0.42, 1.5), ((), "|-", <audio>), <audio>, shift: (15pt, 0pt), label: el("orange")[language], label-pos: 0.85, label-side: left),
)
