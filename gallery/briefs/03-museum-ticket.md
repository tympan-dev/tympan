# One ticket, four readers

**Shape:** a fan-out from one source to four consumers.

A museum issues one ticket record and four parts of the building read it.

**Title:** One ticket, four readers

**Alt text:** An issued ticket feeds the email receipt, the door list, the visitor count and the audio guide desk.

## Boxes

| id | Label | Second line | Hue |
|---|---|---|---|
| `ticket` | Ticket issued | at desk or online | blue |
| `receipt` | Email receipt |  | iris |
| `door` | Door list |  | jade |
| `count` | Visitor count |  | jade |
| `audio` | Audio guides |  | orange |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `ticket` | `receipt` | price paid |
| 2 | `ticket` | `door` | name |
| 3 | `ticket` | `count` | time slot |
| 4 | `ticket` | `audio` | language |

## Reading order

Source on the left; the four consumers in one column on the right, top to bottom in the order listed.

## A good rendering

- The four consumers have one width and equal vertical gaps.
- The four edges are told apart at a glance: shared trunk with clean branches, or four evenly spread ports.
- Each label is unambiguously attached to one edge.
