# The life of a loan

**Shape:** a state machine with a self-loop and two feedback edges.

The states of one library copy.

**Title:** The life of a loan

**Alt text:** A copy is available, can be reserved and collected or borrowed directly, can be renewed, can fall overdue, and returns to available from either loan state.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `available` | Available |  | jade |
| `reserved` | Reserved |  | iris |
| `loan` | On loan |  | blue |
| `overdue` | Overdue |  | orange |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `available` | `reserved` | reserve |
| 2 | `reserved` | `loan` | collect |
| 3 | `available` | `loan` | borrow |
| 4 | `loan` | `loan` | renew |
| 5 | `loan` | `overdue` | date passes |
| 6 | `loan` | `available` | return |
| 7 | `overdue` | `available` | return late |

## Reading order

From `available` rightwards to `loan` and `overdue`; `reserved` is a detour on the way; the two returns lead back.

## A good rendering

- The self-loop is visibly a loop on `loan`, with its label beside it.
- The two return edges are separate lanes that never run along each other, and `return` is nearer the boxes than `return late` or clearly on the other side.
- The two edges from `available` to `loan` (direct and through `reserved`) cannot be confused.
- No crossing is needed.
