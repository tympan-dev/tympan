#import "kit.typ": *
#show: figure-page.with("A seed library")

#diagram(
  spacing: (150pt, 44pt),
  bx((0,0), <desk>, "blue", [Donation\ reception desk], width: 148pt, height: 60pt),
  bx((1,0), <clean>, "iris", [Drying and\ cleaning room], width: 148pt, height: 60pt),
  bx((2,0), <test>, "iris", [Germination\ test bench], width: 148pt, height: 60pt),
  bx((3,0), <store>, "jade", [Long-term\ cold store], width: 148pt, height: 80pt, shape: shapes.cylinder),
  bx((3,1), <plots>, "orange", [Community\ garden plots], width: 148pt, height: 60pt),
  ed("iris", <desk>, <clean>, label: el("iris")[logs each packet]),
  ed("iris", <clean>, <test>, label: el("iris")[sends a sample tray]),
  ed("jade", <test>, <store>, label: el("jade")[keeps the viable lots]),
  ed("orange", <test>, ((), "|-", <plots>), <plots>, label: el("orange")[replants the weak lots], label-pos: 0.7, label-side: left),
  ed("blue", <plots>, (3, 1.7), (0, 1.7), <desk>, label: el("blue")[returns freshly grown seed], label-side: right),
)
