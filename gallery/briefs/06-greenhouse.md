# Watering the greenhouse

**Shape:** a nested architecture three levels deep (site, greenhouse, bench).

An allotment site has a greenhouse; inside it one bench has its own probe and valve.

**Title:** Watering the greenhouse

**Alt text:** On the bench a moisture probe opens a drip valve fed by the rain tank. The probe also reports to the climate unit, which alerts the gardener, who can water by hand.

## Boxes

| id | Label | Second line | Hue | Inside |
|---|---|---|---|---|
| `site` | Allotment site | (container) | - | - |
| `tank` | Rain tank |  | blue | site |
| `house` | Greenhouse | (container) | - | site |
| `climate` | Climate unit |  | iris | house |
| `bench` | Bench A | (container) | - | house |
| `probe` | Moisture probe |  | jade | bench |
| `valve` | Drip valve |  | jade | bench |
| `phone` | Gardener's phone |  | orange | (outside) |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `probe` | `valve` | dry soil |
| 2 | `tank` | `valve` | water |
| 3 | `probe` | `climate` | readings |
| 4 | `climate` | `phone` | alerts |
| 5 | `phone` | `valve` | water now |

## Reading order

Tank on the left feeds inwards; the bench is the innermost frame; the phone is outside the site.

## A good rendering

- Three container borders with visibly consistent padding at every depth.
- Three headings, each inside its own border and clear of children and edges.
- No edge runs along a border or passes through a box it does not serve.
