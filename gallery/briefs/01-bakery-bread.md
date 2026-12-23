# Bread, order to shelf

**Shape:** a straight pipeline of five stages.

A neighbourhood bakery takes orders one evening and has the bread on the shelf the next morning.

**Title:** Bread, order to shelf

**Alt text:** Orders become tickets for the mixer. Dough proofs cold overnight, is baked before dawn and reaches the shelf.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `orders` | Order book | closes 18:00 | blue |
| `mixer` | Mixer | by 22:00 | iris |
| `proofer` | Proofer | 12 h, cold | iris |
| `oven` | Oven | from 04:00 | orange |
| `shelf` | Shelf | by 07:00 | jade |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `orders` | `mixer` | tickets |
| 2 | `mixer` | `proofer` | dough |
| 3 | `proofer` | `oven` | risen |
| 4 | `oven` | `shelf` | loaves |

## Reading order

Left to right, in one line.

## A good rendering

- All five boxes on one baseline, the same height, with equal gaps.
- Every edge is one straight rule of the same visible length.
- Each label sits above its edge and never breaks the line.
- At 830 px the second lines are still readable.
