#import "kit.typ": *
#show: figure-page.with("Bread, order to shelf")

#diagram(
  spacing: (64pt, 36pt),
  bx((0,0), <orders>, "blue", [Order book], note: [closes 18:00]),
  bx((1,0), <mixer>, "iris", [Mixer], note: [by 22:00]),
  bx((2,0), <proofer>, "iris", [Proofer], note: [12 h, cold]),
  bx((3,0), <oven>, "orange", [Oven], note: [from 04:00]),
  bx((4,0), <shelf>, "jade", [Shelf], note: [by 07:00]),
  ed("iris", <orders>, <mixer>, label: el("iris")[tickets]),
  ed("iris", <mixer>, <proofer>, label: el("iris")[dough]),
  ed("orange", <proofer>, <oven>, label: el("orange")[risen]),
  ed("jade", <oven>, <shelf>, label: el("jade")[loaves]),
)
