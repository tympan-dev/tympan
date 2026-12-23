#import "kit.typ": *
#show: figure-page.with("The life of a loan")

#diagram(
  spacing: (100pt, 56pt),
  bx((0,1), <available>, "jade", [Available]),
  bx((1,0), <reserved>, "iris", [Reserved]),
  bx((2,1), <loan>, "blue", [On loan]),
  bx((3.3,1), <overdue>, "orange", [Overdue]),
  ed("iris", <available>, ((), "|-", <reserved>), <reserved>, label: el("iris")[reserve], label-pos: 0.7, label-side: left),
  ed("blue", <reserved>, ((), "-|", <loan>), <loan>, label: el("blue")[collect], label-pos: 0.3, label-side: left, shift: (0pt, 16pt)),
  ed("blue", <available>, <loan>, label: el("blue")[borrow]),
  ed("orange", <loan>, <overdue>, label: el("orange")[date passes]),
  edge(<loan>, <loan>, "-|>", stroke: 2pt + hues.blue.line, bend: 130deg, loop-angle: 45deg, label: el("blue")[renew], label-sep: 6pt),
  // Two return lanes below the states; the shorter one stays nearer the boxes.
  ed("jade", <loan.south>, (2, 1.7), (0.12, 1.7), (0.12, 1), label: el("jade")[return], label-side: right),
  ed("jade", <overdue.south>, (3.3, 2.4), (-0.12, 2.4), (-0.12, 1), label: el("jade")[return late], label-side: right),
)
