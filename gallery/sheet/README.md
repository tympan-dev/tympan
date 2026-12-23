# The comparison sheet

The eleven figures side by side: **Tympan, D2 0.12, Typst 0.15 with Fletcher**, left to right in
every image. The first image is the size a figure has in a page; the second enlarges one corner of a box (top row) and one edge label (bottom row) to 800%.

## How far to trust it

**We wrote all three sources.** Claude agents working on Tympan wrote the D2 and Typst files as well
as the Tympan ones, and the verdicts below are theirs too. The D2 and Typst baselines were made
first, with boxes placed and waypoints set by hand until they looked right ([what each
took](../README.md#figures)), and have not been revisited since. Tympan's layout has been improved
with these figures in view, figure 06 was rearranged after seeing the Typst one, and the stores in
02, 09 and 10 became cylinders, as the baselines draw them. Someone fluent in D2 or Typst could
probably do better with them; the sources are in [`d2/`](../d2/) and [`typst/`](../typst/), and a
better one is welcome. Edit turns were not recorded while the Tympan sources were written.

`gallery/render.sh` rebuilds every image here, and writes the figures at 2x, Tympan's own SVG and
PNG renders and its dark theme to `gallery/out/`, which is not committed; name figures to redo
only those. `cargo test` draws each Tympan figure again and fails for one whose pixels differ from
those recorded here, or whose D2 or Typst source, baseline or tool version has changed. The D2 and Typst renders are the committed
ones; `render-baselines.sh` makes those.

In the crops, Tympan's rules cover whole pixels because it snaps for the export size. D2 and
Typst do not, so their rules are blurred across pixels at most widths.

## 01. Bakery, a pipeline

![01. Bakery, a pipeline at 830 px: Tympan, D2, Typst](01-bakery-bread.830.png)

At 800%:

![01. Bakery, a pipeline, a corner and a label at 800%](01-bakery-bread.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | none seen; the title can only sit in the middle |
| Typst | edge labels do not share a baseline |

**Verdict:** All three are good. D2's labels are the smallest at this width.

[Tympan source](../tympan/01-bakery-bread.toml).

## 02. Library return, fork and join

![02. Library return, fork and join at 830 px: Tympan, D2, Typst](02-library-return.830.png)

At 800%:

![02. Library return, fork and join, a corner and a label at 800%](02-library-return.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen; its arrows are lighter than Typst's |
| D2 | the store is much taller than its neighbours |
| Typst | none seen |

**Verdict:** Close. Typst's is more open and its heavier arrows show better at this size; Tympan's is tighter and as easy to follow.

[Tympan source](../tympan/02-library-return.toml).

## 03. Museum ticket, fan-out

![03. Museum ticket, fan-out at 830 px: Tympan, D2, Typst](03-museum-ticket.830.png)

At 800%:

![03. Museum ticket, fan-out, a corner and a label at 800%](03-museum-ticket.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | the fan-out is lopsided: two edges leave the top, one the side, one the bottom |
| Typst | four ports bunched on one side; the middle two edges run close together |

**Verdict:** Tympan: four evenly spaced ports with nothing set by hand. D2's is uneven but just as easy to read.

[Tympan source](../tympan/03-museum-ticket.toml).

## 04. Parcel lockers, a back edge

![04. Parcel lockers, a back edge at 830 px: Tympan, D2, Typst](04-parcel-lockers.830.png)

At 800%:

![04. Parcel lockers, a back edge, a corner and a label at 800%](04-parcel-lockers.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen (one `lane`) |
| D2 | the back edge runs above the row; the brief asks for below and there is no way to ask |
| Typst | none seen |

**Verdict:** Tympan and Typst alike.

[Tympan source](../tympan/04-parcel-lockers.toml).

## 05. School timetable, two containers

![05. School timetable, two containers at 830 px: Tympan, D2, Typst](05-school-timetable.830.png)

At 800%:

![05. School timetable, two containers, a corner and a label at 800%](05-school-timetable.crops.png)

| | Defects seen |
|---|---|
| Tympan | `clashes` loops high above both frames (one `lane`) |
| D2 | a label lies across a container border; labels carry white patches on the grey fill |
| Typst | both headings were moved by hand to dodge edges, so they sit in different corners; the `constraints` label fills its gap |

**Verdict:** Tympan, for readable labels and headings that stay in one corner. D2 is shorter in height: it takes `clashes` straight across.

[Tympan source](../tympan/05-school-timetable.toml).

## 06. Greenhouse, three levels

![06. Greenhouse, three levels at 830 px: Tympan, D2, Typst](06-greenhouse.830.png)

At 800%:

![06. Greenhouse, three levels, a corner and a label at 800%](06-greenhouse.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | white patches behind labels; padding differs between the three frames; small type |
| Typst | frame headings crowd each other and the first row |

**Verdict:** even with Typst: both draw every line straight but `alerts`, which turns once into the phone, and `water` and `water now` enter the valve at its middle. Layout moves the tank, the climate unit and the phone to stand level by itself; the source has no override.

[Tympan source](../tympan/06-greenhouse.toml).

## 07. Book loan, a state machine

![07. Book loan, a state machine at 830 px: Tympan, D2, Typst](07-book-loan-states.830.png)

At 800%:

![07. Book loan, a state machine, a corner and a label at 800%](07-book-loan-states.crops.png)

| | Defects seen |
|---|---|
| Tympan | `date passes` sits under its line where the other labels sit over theirs (two `lane`) |
| D2 | the two return labels sit on opposite sides of their lines; small type |
| Typst | the self-loop is a circle among square routes and its head lands on a corner |

**Verdict:** Tympan, mostly for type that stays large at this width. D2 is very good and needed no positions at all.

[Tympan source](../tympan/07-book-loan-states.toml).

## 08. Bike scheme, a hub

![08. Bike scheme, a hub at 830 px: Tympan, D2, Typst](08-bike-hub.830.png)

At 800%:

![08. Bike scheme, a hub, a corner and a label at 800%](08-bike-hub.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | every label cuts its line |
| Typst | none seen |

**Verdict:** Tympan and Typst alike.

[Tympan source](../tympan/08-bike-hub.toml).

## 09. Seed library, long labels

![09. Seed library, long labels at 830 px: Tympan, D2, Typst](09-seed-library.830.png)

At 800%:

![09. Seed library, long labels, a corner and a label at 800%](09-seed-library.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | the store dwarfs the other boxes |
| Typst | none seen |

**Verdict:** even with Typst: all three read well, and the `replants` edge of ours now has room.

[Tympan source](../tympan/09-seed-library.toml).

## 10. Ferry terminal, dense

![10. Ferry terminal, dense at 830 px: Tympan, D2, Typst](10-ferry-terminal.830.png)

At 800%:

![10. Ferry terminal, dense, a corner and a label at 800%](10-ferry-terminal.crops.png)

| | Defects seen |
|---|---|
| Tympan | three crossings, more than the others; `position`, `shifts` and `berth` run close together below the timetable |
| D2 | `shifts` collapses to a stub with its label across the shared trunk; `times` crosses `depth` |
| Typst | arrowheads sit on a bend with no straight run before them |

**Verdict:** Split. Tympan needed no positions where the others needed 16 boxes and, in Typst, 22 waypoints, and nothing in it is broken. Typst's hand-placed figure has fewer crossings and more air, and is the calmer one to look at.

[Tympan source](../tympan/10-ferry-terminal.toml).

## 11. Taking a kayak out, a flowchart

![11. Taking a kayak out at 830 px: Tympan, D2, Typst](11-kayak-out.830.png)

At 800%:

![11. Taking a kayak out, a corner and a label at 800%](11-kayak-out.crops.png)

| | Defects seen |
|---|---|
| Tympan | the line into the log from the warden stands 3 units below the line out of it ([#164](https://github.com/tympan-dev/tympan/issues/164)) |
| D2 | a box takes one text style, so second lines are as heavy as names; the person's words stand below it; smallest type of the three |
| Typst | the dashed line is so short that it reads as dots; heads are large beside the short lines. Fletcher has no document, person or cloud: the three are drawn here with CeTZ |

**Verdict:** all three read well. Tympan and D2 have the shapes built in; Tympan needed one width where the others needed nine positions.

[Tympan source](../tympan/11-kayak-out.toml).
