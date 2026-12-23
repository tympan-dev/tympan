# Gallery

Ten invented figures. They decide whether Tympan goes on: the renderer must be clearly better
than D2 0.12 with the same kit, or only the kit and the checker are kept
([decision D-stop](../docs/spec/decisions.md)). This directory holds what Tympan has to beat,
prepared before Tympan can draw anything.

| Path | Holds |
|---|---|
| `briefs/` | What each figure says, in prose and tables. Author the Tympan version from these |
| `tympan/` | The Tympan sources |
| `d2/`, `typst/` | One source per figure per tool, and a shared kit file for each |
| `baseline/` | SVG, PNG at 830 and 1660 px, `d2 validate --json` output, defect crops |
| `render-baselines.sh` | Regenerates `baseline/`; pinned versions are at its top |

```console
$ D2=/path/to/d2-0.12.0 gallery/render-baselines.sh
```

## The baselines are strong

Read this before judging anything. On most of these figures D2 0.12 with TALA, and Typst with
Fletcher, produce a clean, good-looking result. "Looks a bit nicer" will not be visible. Where
Tympan can be clearly better is narrower:

- **What the tools do not notice.** `d2 validate --json` reports `valid: true` with no diagnostic
  for all ten sources (it checks the source, not the layout), including figure 10 with a
  collapsed edge and figure 5 with a label lying across a container border. Typst compiled overlapping labels and labels hidden under boxes
  without a word, several times, while these sources were written.
- **The effort of placing by hand.** The good renders needed coordinates: up to 16 locked boxes
  in D2, and 16 boxes plus 22 waypoints in Typst, each found by looking at the picture.
- **Pixel crispness** and **type size at 830 px**, below.

Where each tool did better than expected:

- **D2/TALA** puts labels beside the line, not across it. With `top`/`left` locked on each box it
  behaves almost like a grid typesetter and still routes the edges itself. Figures 7 and 9 are
  excellent; 7 needed no position and no size at all.
- **Typst/Fletcher** gives full control of type, colour and routes. Figures 1, 8 and 10 are as
  good as we would want Tympan's to be, apart from the items below.

Where each is weak:

- **D2** has one font family (Space Grotesk fits only through the monospace slot), no tracking,
  one style per label (a box with a quieter second line has to be a two-row grid), no way to pad
  a box, no way to choose the side a back edge takes, and no title position at the top left of
  the content (it is centred here). ELK and dagre cut every line for its label. Positions work
  only in TALA.
- **Typst/Fletcher** routes nothing and avoids nothing: every bend is a waypoint, ports are
  `shift` offsets, and a container heading has to be moved by hand out of an edge's way.

## Figures

*Lines* are non-blank, non-comment lines in the figure's own source (kit files not counted: 34
lines for D2, 61 for Typst). *Placed* and *bends* are hand-set boxes and waypoints. *Rounds* are
render-and-look cycles, counted approximately. *Type* is the size of the 13 px edge label once
the figure is scaled to 830 px, D2 / Typst.

| Figure | D2 engine | D2 effort: lines, placed, rounds | Typst effort: lines, placed + bends, rounds | Type at 830 px |
|---|---|---|---|---|
| [01 bakery, pipeline](briefs/01-bakery-bread.md) | TALA | 38, 5, 4 | 14, 5 + 0, 1 | 11.1 / 12.4 |
| [02 library return, fork and join](briefs/02-library-return.md) | TALA | 34, 6, 4 | 17, 6 + 0, 2 | 10.0 / 11.1 |
| [03 museum ticket, fan-out](briefs/03-museum-ticket.md) | TALA | 26, 5, 3 | 14, 5 + 4, 5 | 22.0 / 20.0 |
| [04 parcel lockers, back edge](briefs/04-parcel-lockers.md) | TALA | 33, 5, 4 | 16, 5 + 2, 3 | 10.7 / 11.9 |
| [05 school timetable, two containers](briefs/05-school-timetable.md) | TALA | 40, 9, 2 | 21, 7 + 2, 7 | 8.4 / 9.6 |
| [06 greenhouse, three levels](briefs/06-greenhouse.md) | TALA | 36, 8, 4 | 18, 5 + 0, 3 | 9.4 / 10.9 |
| [07 book loan, state machine](briefs/07-book-loan-states.md) | TALA | 15, 0, 1 | 16, 4 + 6, 4 | 11.1 / 12.9 |
| [08 bike scheme, hub](briefs/08-bike-hub.md) | ELK | 20, 0, 3 | 19, 7 + 8, 4 | 12.2 / 14.0 |
| [09 seed library, long labels](briefs/09-seed-library.md) | TALA | 24, 5, 3 | 15, 5 + 2, 1 | 9.7 / 9.8 |
| [10 ferry terminal, dense](briefs/10-ferry-terminal.md) | TALA | 72, 16, 4 | 43, 16 + 22, 9 | 8.0 / 8.1 |

For figures 1, 2 and 5 to 10 all three engines were rendered and compared. ELK won only figure 8:
TALA lands the three incoming arrows on one point there. Figures 3 and 4 kept TALA from the start.

A figure narrower than 830 px is scaled up to it (figure 3 is about 500 px natural), as
`tympan render --width 830` will do.

## The Tympan versions

Sources in `tympan/`, one per brief, with the kit built in. All ten pass `tympan check`. The
author chooses the arrangement (`areas`), which is not counted; an
*override* is a key that corrects what Tympan would do by itself. Here that is only `lane`.
D2 and Typst counts are the hand-set boxes (and waypoints) of the table above.

| Figure | Tympan overrides | D2: placed | Typst: placed + bends |
|---|---|---|---|
| 01 bakery | 0 | 5 | 5 + 0 |
| 02 library return | 0 | 6 | 6 + 0 |
| 03 museum ticket | 0 | 5 | 5 + 4 |
| 04 parcel lockers | 1 | 5 | 5 + 2 |
| 05 school timetable | 1 | 9 | 7 + 2 |
| 06 greenhouse | 1 | 8 | 5 + 0 |
| 07 book loan | 2 | 0 | 4 + 6 |
| 08 bike scheme | 0 | 0 | 7 + 8 |
| 09 seed library | 1 | 5 | 5 + 2 |
| 10 ferry terminal | 0 | 16 | 16 + 22 |

These counts are a start on [#29](https://github.com/tympan-dev/tympan/issues/29); the judgement
of the renders against the baselines is still to be made there.

## Defects observed

These are the checklist for [#29](https://github.com/tympan-dev/tympan/issues/29): Tympan's
render of the same figure must not have them.

| Figure | D2 | Typst |
|---|---|---|
| 01 | none seen | edge labels do not share a baseline ([crop](baseline/defects/typst-01-label-baselines.png)) |
| 02 | the store is much taller than its neighbours | none seen |
| 03 | fan-out is lopsided: two edges leave the top, one the side, one the bottom | four ports bunched; the middle two edges run close together |
| 04 | back edge runs above the row, the brief asks for below, and there is no way to ask | none seen |
| 05 | a label lies across a container border ([crop](baseline/defects/d2-05-label-on-border.png)); labels carry white patches on the grey fill; the office frame is far taller than its content needs beside the service | both headings moved by hand to dodge edges, so they sit in different corners; `constraints` fills its gap edge to edge ([crop](baseline/defects/typst-05-label-touches.png)) |
| 06 | white patches behind labels ([crop](baseline/defects/d2-06-label-patch.png)); padding differs widely between the three frames | frame headings crowd each other and the first row |
| 07 | the two return labels sit on opposite sides of their lines | the self-loop is a circle among square routes and its head lands on a corner ([crop](baseline/defects/typst-07-loop.png)) |
| 08 | every label cuts its line ([crop](baseline/defects/d2-08-label-breaks-line.png)) | none seen |
| 09 | the store dwarfs the other boxes | none seen |
| 10 | the `shifts` edge collapses to a stub with its label across the shared trunk ([crop](baseline/defects/d2-10-collapsed-edge.png)); `times` crosses `depth` | arrowheads sit on a bend with no straight run before them ([crop](baseline/defects/typst-10-head-on-corner.png)) |

**Soft rules, both tools, every figure wider than 830 px:** the 1 px box border is scaled below a
pixel and lands between pixels ([D2](baseline/defects/d2-10-soft-rule.png),
[Typst](baseline/defects/typst-10-soft-rule.png), 800%). Neither tool snaps for an export size.

## What the Tympan versions may not be able to express

From reading the [source RFC](../docs/rfcs/2026-12-23-source-and-kit.md) against the briefs,
before any layout code exists:

- **10.** `lane` only goes around the outside of the grid. Long edges that need an inner
  channel (bookings to text alerts, timetable to departures board) have only `via`, in absolute
  scene units the author cannot know before a layout. This is the likeliest failure.
- **7.** The RFC does not say how a self-loop is written or which side it takes.
- **5 and 6.** No key moves a container heading. Unless the router keeps clear of it, an edge
  entering from above will hit it and only `via` helps.
- **2, 3 and 8.** Shared trunks are an error (G007), so every branch needs its own port. The
  briefs permit a trunk; Tympan cannot draw one.
