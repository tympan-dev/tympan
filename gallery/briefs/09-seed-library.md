# A seed library

**Shape:** long labels: edge labels of three or four words, box labels of two lines.

Donated seed is cleaned, tested and stored; weak lots are grown again.

**Title:** A seed library

**Alt text:** Donations are dried and cleaned, tested for germination and put in cold store. Weak lots are replanted in community plots, which return fresh seed to the desk.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `desk` | Donation<br/>reception desk |  | blue |
| `clean` | Drying and<br/>cleaning room |  | iris |
| `test` | Germination<br/>test bench |  | iris |
| `store` | Long-term<br/>cold store |  | jade |
| `plots` | Community<br/>garden plots |  | orange |

Every box label is exactly two lines. `store` carries the kit's `store` symbol (D2: `cylinder`).

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `desk` | `clean` | logs each packet |
| 2 | `clean` | `test` | sends a sample tray |
| 3 | `test` | `store` | keeps the viable lots |
| 4 | `test` | `plots` | replants the weak lots |
| 5 | `plots` | `desk` | returns freshly grown seed |

## Reading order

Left to right from the desk to the store; the loop through the plots runs underneath, back to the desk.

## A good rendering

- Both lines of each box label are the same size and weight, centred, with even padding.
- Gaps widen to hold the long labels; no label overhangs its edge or touches a box or an arrowhead.
- The figure stays readable at 830 px in spite of its width.
