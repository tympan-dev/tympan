# The comparison sheet

The ten figures side by side: **Tympan, D2 0.12, Typst 0.15 with Fletcher**, left to right in
every image. The `.830.png` is the size a figure has in a page, `.1660.png` is the same at 2x,
and `.crops.png` enlarges one corner of a box (top row) and one edge label (bottom row) to 800%.

## How far to trust it

**We wrote all three sources.** Claude agents working on Tympan wrote the D2 and Typst files as
well as the Tympan ones, and the verdicts below are theirs too. The D2 and Typst baselines were
made first, with boxes placed and waypoints set by hand until they looked right
([what each took](../README.md#figures)), and have not been revisited since. Tympan's layout has
been improved with these figures in view. Someone fluent in D2 or Typst could probably do better
with them; the sources are in [`d2/`](../d2/) and [`typst/`](../typst/), and a better one is
welcome. Edit turns were not recorded while the Tympan sources were written.

`gallery/render.sh` rebuilds every image here, and `cargo test` fails while one is out of date.
The D2 and Typst renders are the committed ones; `render-baselines.sh` makes those.

In the crops, Tympan's rules cover whole pixels because it snaps for the export size. D2 and
Typst do not, so their rules are blurred across pixels at most widths.

## 01. Bakery, a pipeline

![01. Bakery, a pipeline at 830 px: Tympan, D2, Typst](01-bakery-bread.830.png)

[At 2x](01-bakery-bread.1660.png), and at 800%:

![01. Bakery, a pipeline, a corner and a label at 800%](01-bakery-bread.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | none seen |
| Typst | edge labels do not share a baseline |

**Verdict:** All three are good. Tympan and Typst set the title with the content; D2 can only centre it.

Tympan alone: [light SVG](../out/01-bakery-bread.light.svg), [dark SVG](../out/01-bakery-bread.dark.svg),
[source](../tympan/01-bakery-bread.toml).

## 02. Library return, fork and join

![02. Library return, fork and join at 830 px: Tympan, D2, Typst](02-library-return.830.png)

[At 2x](02-library-return.1660.png), and at 800%:

![02. Library return, fork and join, a corner and a label at 800%](02-library-return.crops.png)

| | Defects seen |
|---|---|
| Tympan | the store is a box with a symbol, not a cylinder; the arrows are lighter than Typst's |
| D2 | the store is much taller than its neighbours |
| Typst | none seen |

**Verdict:** Close. Typst's figure is as clear; its store reads better as a store.

Tympan alone: [light SVG](../out/02-library-return.light.svg), [dark SVG](../out/02-library-return.dark.svg),
[source](../tympan/02-library-return.toml).

## 03. Museum ticket, fan-out

![03. Museum ticket, fan-out at 830 px: Tympan, D2, Typst](03-museum-ticket.830.png)

[At 2x](03-museum-ticket.1660.png), and at 800%:

![03. Museum ticket, fan-out, a corner and a label at 800%](03-museum-ticket.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | fan-out is lopsided: two edges leave the top, one the side, one the bottom |
| Typst | four ports bunched; the middle two edges run close together |

**Verdict:** Tympan: four evenly spaced ports with no hand work.

Tympan alone: [light SVG](../out/03-museum-ticket.light.svg), [dark SVG](../out/03-museum-ticket.dark.svg),
[source](../tympan/03-museum-ticket.toml).

## 04. Parcel lockers, a back edge

![04. Parcel lockers, a back edge at 830 px: Tympan, D2, Typst](04-parcel-lockers.830.png)

[At 2x](04-parcel-lockers.1660.png), and at 800%:

![04. Parcel lockers, a back edge, a corner and a label at 800%](04-parcel-lockers.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen (one `lane`) |
| D2 | the back edge runs above the row; the brief asks for below and there is no way to ask |
| Typst | none seen |

**Verdict:** Tympan and Typst alike.

Tympan alone: [light SVG](../out/04-parcel-lockers.light.svg), [dark SVG](../out/04-parcel-lockers.dark.svg),
[source](../tympan/04-parcel-lockers.toml).

## 05. School timetable, two containers

![05. School timetable, two containers at 830 px: Tympan, D2, Typst](05-school-timetable.830.png)

[At 2x](05-school-timetable.1660.png), and at 800%:

![05. School timetable, two containers, a corner and a label at 800%](05-school-timetable.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen (one `lane`) |
| D2 | a label lies across a container border; labels carry white patches on the grey fill |
| Typst | both headings moved by hand to dodge edges, so they sit in different corners; the `constraints` label fills its gap |

**Verdict:** Tympan.

Tympan alone: [light SVG](../out/05-school-timetable.light.svg), [dark SVG](../out/05-school-timetable.dark.svg),
[source](../tympan/05-school-timetable.toml).

## 06. Greenhouse, three levels

![06. Greenhouse, three levels at 830 px: Tympan, D2, Typst](06-greenhouse.830.png)

[At 2x](06-greenhouse.1660.png), and at 800%:

![06. Greenhouse, three levels, a corner and a label at 800%](06-greenhouse.crops.png)

| | Defects seen |
|---|---|
| Tympan | `water now` takes a long way round under the whole site, and `Climate unit` is stretched across its container |
| D2 | white patches behind labels; padding differs between the three frames |
| Typst | frame headings crowd each other and the first row |

**Verdict:** Typst. Its straight lines say more with less ink than Tympan's arrangement does here.

Tympan alone: [light SVG](../out/06-greenhouse.light.svg), [dark SVG](../out/06-greenhouse.dark.svg),
[source](../tympan/06-greenhouse.toml).

## 07. Book loan, a state machine

![07. Book loan, a state machine at 830 px: Tympan, D2, Typst](07-book-loan-states.830.png)

[At 2x](07-book-loan-states.1660.png), and at 800%:

![07. Book loan, a state machine, a corner and a label at 800%](07-book-loan-states.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen (two `lane`) |
| D2 | the two return labels sit on opposite sides of their lines |
| Typst | the self-loop is a circle among square routes and its head lands on a corner |

**Verdict:** Tympan. D2 is very good and needed no positions at all.

Tympan alone: [light SVG](../out/07-book-loan-states.light.svg), [dark SVG](../out/07-book-loan-states.dark.svg),
[source](../tympan/07-book-loan-states.toml).

## 08. Bike scheme, a hub

![08. Bike scheme, a hub at 830 px: Tympan, D2, Typst](08-bike-hub.830.png)

[At 2x](08-bike-hub.1660.png), and at 800%:

![08. Bike scheme, a hub, a corner and a label at 800%](08-bike-hub.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | every label cuts its line |
| Typst | none seen |

**Verdict:** Tympan and Typst alike.

Tympan alone: [light SVG](../out/08-bike-hub.light.svg), [dark SVG](../out/08-bike-hub.dark.svg),
[source](../tympan/08-bike-hub.toml).

## 09. Seed library, long labels

![09. Seed library, long labels at 830 px: Tympan, D2, Typst](09-seed-library.830.png)

[At 2x](09-seed-library.1660.png), and at 800%:

![09. Seed library, long labels, a corner and a label at 800%](09-seed-library.crops.png)

| | Defects seen |
|---|---|
| Tympan | the store is a box with a symbol; the `replants` edge is short |
| D2 | the store dwarfs the other boxes |
| Typst | none seen |

**Verdict:** Close; all three are readable.

Tympan alone: [light SVG](../out/09-seed-library.light.svg), [dark SVG](../out/09-seed-library.dark.svg),
[source](../tympan/09-seed-library.toml).

## 10. Ferry terminal, dense

![10. Ferry terminal, dense at 830 px: Tympan, D2, Typst](10-ferry-terminal.830.png)

[At 2x](10-ferry-terminal.1660.png), and at 800%:

![10. Ferry terminal, dense, a corner and a label at 800%](10-ferry-terminal.crops.png)

| | Defects seen |
|---|---|
| Tympan | none seen |
| D2 | the `shifts` edge collapses to a stub with its label across the shared trunk; `times` crosses `depth` |
| Typst | arrowheads sit on a bend with no straight run before them |

**Verdict:** Tympan, clearly: it needed no positions where the others needed 16 boxes and, in Typst, 22 waypoints.

Tympan alone: [light SVG](../out/10-ferry-terminal.light.svg), [dark SVG](../out/10-ferry-terminal.dark.svg),
[source](../tympan/10-ferry-terminal.toml).
