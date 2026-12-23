# A returned book

**Shape:** a pipeline with a fork and a join.

A library checks a returned copy two ways at once before it goes back on the shelves.

**Title:** A returned book

**Alt text:** A scanned return is checked for damage and for waiting holds. Both results meet at the sorting cart, which fills the shelves.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `slot` | Return slot |  | blue |
| `scan` | Scan |  | iris |
| `condition` | Condition | pages, spine | orange |
| `holds` | Holds | anyone waiting? | iris |
| `cart` | Sorting cart |  | jade |
| `shelves` | Shelves |  | jade |

`shelves` carries the kit's `store` symbol (D2: `cylinder`).

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `slot` | `scan` | book |
| 2 | `scan` | `condition` | the copy |
| 3 | `scan` | `holds` | the title |
| 4 | `condition` | `cart` | grade |
| 5 | `holds` | `cart` | shelf or desk |
| 6 | `cart` | `shelves` | by number |

## Reading order

Left to right; the two checks are side by side (one above the other) between `scan` and `cart`.

## A good rendering

- The fork and the join mirror each other: `scan`, the midpoint of the two checks and `cart` share a centre line.
- The two branch edges leave `scan` from distinct ports or one shared trunk, not at arbitrary angles.
- No branch label touches its own or the other branch.
