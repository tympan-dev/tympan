#import "kit.typ": *
#show: figure-page.with("A morning at the ferry terminal")

#let w = 150pt
#let o = 168pt
#diagram(
  spacing: (120pt, 30pt),
  bx((0,0), <web>, "blue", [Web booking], width: w),
  bx((0,1), <kiosk>, "blue", [Kiosk], width: w),
  bx((0,4), <harbour>, "blue", [Harbour office], width: w),
  bx((0,5), <weather>, "orange", [Weather mast], width: w),
  bx((0,6), <tides>, "blue", [Tide tables], width: w),
  bx((1,0.5), <bookings>, "slate", [Bookings], width: w, height: 70pt, shape: shapes.cylinder),
  bx((1,4.5), <timetable>, "iris", [Timetable], width: w),
  bx((2,0.5), <deck>, "iris", [Deck plan], width: w),
  bx((2,4), <roster>, "iris", [Crew roster], width: w),
  bx((2,5.5), <berths>, "iris", [Berth plan], width: w),
  bx((3,0), <gate>, "jade", [Gate scanner], width: o),
  bx((3,1), <queue>, "jade", [Vehicle lanes], width: o),
  bx((3,2.5), <alerts>, "orange", [Text alerts], width: o),
  bx((3,4), <ramp>, "jade", [Boarding ramp], width: o),
  bx((3,5.5), <board>, "jade", [Departures board], width: o),
  bx((4.2,2.5), <log>, "slate", [Ship's log], width: w, height: 70pt, shape: shapes.cylinder),

  ed("slate", <web>, (0.55, 0), (0.55, 0.5), <bookings>, shift: (0pt, 12pt), label: el("slate")[orders], label-pos: 0.2, label-side: left),
  ed("slate", <kiosk>, (0.55, 1), (0.55, 0.5), <bookings>, shift: (0pt, -12pt), label: el("slate")[tickets], label-pos: 0.2, label-side: right),
  ed("iris", <harbour>, (0.55, 4), (0.55, 4.5), <timetable>, shift: (0pt, 10pt), label: el("iris")[sailings], label-pos: 0.2, label-side: left),
  ed("iris", <weather>, (0.55, 5), (0.55, 4.5), <timetable>, shift: (0pt, -10pt), label: el("iris")[gales], label-pos: 0.2, label-side: right),
  ed("iris", <timetable>, ((), "|-", <roster>), <roster>, label: el("iris")[shifts], label-pos: 0.75, label-side: left),
  ed("iris", <timetable>, ((), "|-", <berths>), <berths>, label: el("iris")[arrivals], label-pos: 0.75, label-side: left),
  ed("iris", <tides>, ((), "-|", <berths>), <berths>, label: el("iris")[depth], label-pos: 0.4, label-side: right),
  ed("iris", <bookings>, <deck>, label: el("iris")[vehicle sizes]),
  // Passes run over the top of the deck plan to the gate.
  ed("jade", <bookings.north>, (1, -0.45), (2.6, -0.45), (2.6, 0), <gate>, label: el("jade")[passes], label-pos: 0.45, label-side: left),
  ed("orange", <bookings>, (1, 1.85), (3, 1.85), <alerts>, label: el("orange")[numbers], label-pos: 0.5, label-side: left),
  ed("orange", <timetable>, (1, 3.1), (3, 3.1), <alerts>, label: el("orange")[delays], label-pos: 0.5, label-side: right),
  ed("jade", <timetable.south>, (1, 6.6), (3, 6.6), <board>, label: el("jade")[times], label-pos: 0.5, label-side: left),
  ed("jade", <berths>, <board>, label: el("jade")[berth], label-side: left),
  ed("jade", <berths.north>, (2, 4.65), (3, 4.65), <ramp>, label: el("jade")[position], label-side: left),
  ed("jade", <roster>, <ramp>, label: el("jade")[deckhands], label-side: left),
  ed("jade", <deck>, ((), "|-", <queue>), <queue>, label: el("jade")[load order], label-pos: 0.7, label-side: right),
  ed("jade", <gate>, <queue>, label: el("jade")[cleared]),
  ed("jade", <queue.east>, (3.55, 1), (3.55, 3.45), (3, 3.45), <ramp>, label: el("jade")[next lane], label-pos: 0.5, label-side: left),
  ed("slate", <gate>, ((), "-|", <log>), <log>, label: el("slate")[headcount], label-pos: 0.4, label-side: left),
  ed("slate", <ramp>, ((), "-|", <log>), <log>, label: el("slate")[departed], label-pos: 0.4, label-side: right),
)
