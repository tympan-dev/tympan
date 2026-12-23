# A parcel and its locker

**Shape:** a pipeline with a feedback loop (a back edge).

A parcel goes from a depot to a street locker; if nobody collects it, it goes back.

**Title:** A parcel and its locker

**Alt text:** The depot gives a courier the route. The courier fills a locker, the recipient gets a code and collects. Unclaimed parcels return to the depot.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `depot` | Depot | sorts at 05:00 | blue |
| `courier` | Courier |  | iris |
| `locker` | Locker | 24 doors | iris |
| `message` | Message | text or email | iris |
| `collected` | Collected |  | jade |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `depot` | `courier` | route |
| 2 | `courier` | `locker` | parcel |
| 3 | `locker` | `message` | door shut |
| 4 | `message` | `collected` | code |
| 5 | `locker` | `depot` | unclaimed after 3 days |

## Reading order

Left to right along the main line, then the one return edge underneath, right to left.

## A good rendering

- The main line stays straight; the back edge does not bend it.
- The back edge runs below every box, clear of them, with rounded corners.
- Its label sits on the long run of the back edge and touches nothing.
