# A city bike scheme

**Shape:** a hub with six spokes and a label on every edge.

One control room exchanges something different with each of six parties.

**Title:** A city bike scheme

**Alt text:** Stations, weather and the help desk report to the control room; it sends figures to the rider app and street signs and jobs to the repair van.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `control` | Control room |  | iris |
| `stations` | Stations | 40 docks | blue |
| `weather` | Weather feed |  | slate |
| `help` | Help desk |  | orange |
| `app` | Rider app |  | blue |
| `signs` | Street signs |  | jade |
| `van` | Repair van |  | orange |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `stations` | `control` | dock counts |
| 2 | `weather` | `control` | rain forecast |
| 3 | `help` | `control` | fault reports |
| 4 | `control` | `app` | free bikes |
| 5 | `control` | `signs` | space totals |
| 6 | `control` | `van` | repair jobs |

## Reading order

The hub in the middle: the three senders on the left, the three receivers on the right.

## A good rendering

- The hub is visibly the centre.
- Six edges, six labels, each label next to exactly one edge.
- No two edges run along each other; arrowheads do not stack on one point.
