# Taking a kayak out

**Shape:** a flowchart: two decisions down a spine, their refusals to the right, and what feeds it to the left.

Who gets a boat at an invented boathouse.

**Title:** Taking a kayak out

**Alt text:** To take a kayak from the boathouse you must be able to swim and the tide must be up; the warden then gives you a vest, you sign the log, and you are on the water.

## Boxes

| id | Label | Second line | Shape | Hue |
|---|---|---|---|---|
| `ask` | Ask for a boat |  | pill (start) | jade |
| `swim` | Can you swim? |  | diamond | orange |
| `lesson` | Book a lesson | Saturdays at the pool | pill (end) | red |
| `forecast` | Tide times |  | cloud | cyan |
| `tide` | Tide up? |  | diamond | orange |
| `later` | Come back later |  | pill (end) | red |
| `warden` | Warden | fits your vest | person | pink |
| `log` | Sign the log | name and hour | document | iris |
| `out` | Out on the water |  | pill (end) | jade |

## Edges

Each edge and its label take the hue of the box the edge enters, but the tide times keep their own.

| # | From | To | Label | Line |
|---|---|---|---|---|
| 1 | `ask` | `swim` |  |  |
| 2 | `swim` | `lesson` | no |  |
| 3 | `swim` | `tide` | yes |  |
| 4 | `forecast` | `tide` |  | dashed, cyan |
| 5 | `tide` | `later` | no |  |
| 6 | `tide` | `log` | yes |  |
| 7 | `warden` | `log` |  |  |
| 8 | `log` | `out` |  |  |

## Reading order

Downwards from `ask` through the two decisions to the log, then rightwards onto the water.

## A good rendering

- The way that ends on the water is one clear run; the three ways that do not are plainly off it.
- Every shape is recognisable without its words, and every label is inside its shape.
- The lines into and out of `log` from the sides stand at one height.
