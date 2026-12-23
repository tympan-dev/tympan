#import "kit.typ": *
#show: figure-page.with("Building a school timetable")

#diagram(
  spacing: (110pt, 30pt),
  group(<office>, "School office", (<staff>, <rooms>, <terms>), corner: bottom + left, dy: 20pt),
  group(<service>, "Timetable service", (<collect>, <solve>, <draft>, <published>), corner: top + right),
  bx((0,0), <staff>, "blue", [Staff list]),
  bx((0,1), <rooms>, "blue", [Room plan]),
  bx((0,2), <terms>, "blue", [Term dates]),
  bx((1.5,1), <collect>, "iris", [Collect]),
  bx((2.5,1), <solve>, "iris", [Solve]),
  bx((3.5,1), <draft>, "orange", [Draft]),
  bx((4.5,1), <published>, "jade", [Published]),
  ed("iris", <staff>, ((), "-|", <collect>), <collect>, label: el("iris")[hours], label-pos: 0.3, label-side: left),
  ed("iris", <rooms>, <collect>, label: el("iris")[seats], label-pos: 0.3),
  ed("iris", <terms>, ((), "-|", <collect>), <collect>, label: el("iris")[weeks], label-pos: 0.3, label-side: right),
  ed("iris", <collect>, <solve>, label: el("iris")[constraints]),
  ed("orange", <solve>, <draft>, label: el("orange")[best fit]),
  ed("jade", <draft>, <published>, label: el("jade")[approved]),
  // Back to the office over the top of both containers.
  ed("blue", <draft>, (3.5, -0.7), (0, -0.7), <staff>, label: el("blue")[clashes], label-side: center, label-fill: white),
)
