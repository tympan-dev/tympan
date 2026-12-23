# Building a school timetable

**Shape:** two containers of three and four boxes, edges crossing the border.

A school office supplies facts; a timetable service turns them into a published week.

**Title:** Building a school timetable

**Alt text:** Staff list, room plan and term dates go into the timetable service, which collects, solves and drafts. Clashes go back to the office; approved drafts are published.

## Boxes

| id | Label | Second line | Hue | Inside |
|---|---|---|---|---|
| `office` | School office | (container) | - | - |
| `service` | Timetable service | (container) | - | - |
| `staff` | Staff list |  | blue | office |
| `rooms` | Room plan |  | blue | office |
| `terms` | Term dates |  | blue | office |
| `collect` | Collect |  | iris | service |
| `solve` | Solve |  | iris | service |
| `draft` | Draft |  | orange | service |
| `published` | Published |  | jade | service |

## Edges

Each edge and its label take the hue of the box the edge enters.

| # | From | To | Label |
|---|---|---|---|
| 1 | `staff` | `collect` | hours |
| 2 | `rooms` | `collect` | seats |
| 3 | `terms` | `collect` | weeks |
| 4 | `collect` | `solve` | constraints |
| 5 | `solve` | `draft` | best fit |
| 6 | `draft` | `published` | approved |
| 7 | `draft` | `staff` | clashes |

## Reading order

The office on the left, the service on the right. Inside the service the work runs `collect`, `solve`, `draft`, `published` in one direction.

## A good rendering

- Both container headings are clear of every box and edge.
- Edges cross a container border cleanly, never along it and never through its heading.
- The `clashes` edge returns to the office without being mistaken for one of the three inputs.
- The boxes in each container have one width and equal gaps.
