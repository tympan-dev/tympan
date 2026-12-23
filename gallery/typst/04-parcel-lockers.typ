#import "kit.typ": *
#show: figure-page.with("A parcel and its locker")

#diagram(
  spacing: (72pt, 36pt),
  bx((0,0), <depot>, "blue", [Depot], note: [sorts at 05:00]),
  bx((1,0), <courier>, "iris", [Courier], height: 60pt),
  bx((2,0), <locker>, "iris", [Locker], note: [24 doors]),
  bx((3,0), <message>, "iris", [Message], note: [text or email]),
  bx((4,0), <collected>, "jade", [Collected], height: 60pt),
  ed("iris", <depot>, <courier>, label: el("iris")[route]),
  ed("iris", <courier>, <locker>, label: el("iris")[parcel]),
  ed("iris", <locker>, <message>, label: el("iris")[door shut]),
  ed("jade", <message>, <collected>, label: el("jade")[code]),
  ed("blue", <locker.south>, (2, 0.9), (0, 0.9), <depot.south>,
    label: el("blue")[unclaimed after 3 days], label-pos: 0.5, label-side: left),
)
