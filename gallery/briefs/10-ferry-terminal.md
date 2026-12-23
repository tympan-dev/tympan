# A morning at the ferry terminal

**Shape:** a dense figure: sixteen boxes and twenty edges.

What a small island ferry terminal knows before a sailing and who hears it.

**Title:** A morning at the ferry terminal

**Alt text:** Bookings, the timetable, tides and weather drive planning of berths, crew and deck space, which drives the gate, the boards, alerts and boarding, all ending in the ship's log.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `web` | Web booking |  | blue |
| `kiosk` | Kiosk |  | blue |
| `harbour` | Harbour office |  | blue |
| `weather` | Weather mast |  | orange |
| `tides` | Tide tables |  | blue |
| `bookings` | Bookings |  | slate |
| `timetable` | Timetable |  | iris |
| `berths` | Berth plan |  | iris |
| `roster` | Crew roster |  | iris |
| `deck` | Deck plan |  | iris |
| `gate` | Gate scanner |  | jade |
| `alerts` | Text alerts |  | orange |
| `board` | Departures board |  | jade |
| `queue` | Vehicle lanes |  | jade |
| `ramp` | Boarding ramp |  | jade |
| `log` | Ship's log |  | slate |

`bookings` and `log` carry the kit's `store` symbol (D2: `cylinder`).

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `web` | `bookings` | orders |
| 2 | `kiosk` | `bookings` | tickets |
| 3 | `harbour` | `timetable` | sailings |
| 4 | `weather` | `timetable` | gales |
| 5 | `timetable` | `berths` | arrivals |
| 6 | `tides` | `berths` | depth |
| 7 | `timetable` | `roster` | shifts |
| 8 | `bookings` | `deck` | vehicle sizes |
| 9 | `bookings` | `gate` | passes |
| 10 | `bookings` | `alerts` | numbers |
| 11 | `timetable` | `alerts` | delays |
| 12 | `timetable` | `board` | times |
| 13 | `berths` | `board` | berth |
| 14 | `berths` | `ramp` | position |
| 15 | `roster` | `ramp` | deckhands |
| 16 | `deck` | `queue` | load order |
| 17 | `gate` | `queue` | cleared |
| 18 | `queue` | `ramp` | next lane |
| 19 | `gate` | `log` | headcount |
| 20 | `ramp` | `log` | departed |

## Reading order

Three broad columns left to right: sources, planning, the quayside. The log is last.

## A good rendering

- Every edge can be traced end to end without guessing.
- No edge passes through a box; no two edges run along each other unless they are a deliberate shared trunk that stays readable.
- Every label belongs unambiguously to one edge and none sits on a line.
- Few crossings; where one is unavoidable it is perpendicular.
- Type at 830 px is still legible.
