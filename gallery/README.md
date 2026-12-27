# Gallery

Eleven invented figures. The first ten decided whether Tympan goes on: the renderer had to be clearly better
than D2 0.12 with the same kit ([decision D-stop](../docs/spec/decisions.md); the owner's answer
was to continue); the eleventh, a flowchart, came with the box shapes. **The side-by-side comparison is [the sheet](sheet/README.md).**

| Path | Holds |
|---|---|
| `briefs/` | What each figure says, in prose and tables. Author the Tympan version from these |
| `tympan/` | The Tympan sources |
| `d2/`, `typst/` | One source per figure per tool, and a shared kit file for each |
| `baseline/` | SVG, PNG at 830 and 1660 px, `d2 validate --json` output, defect crops |
| `sheet/` | The comparison images and their verdicts |
| `showcase/` | Larger invented figures and charts with their committed renders, the charts beside Typst with Lilaq ([index](showcase/README.md)); `showcase/render.sh` draws them and `cargo test` fails when one is out of date |
| `out/` | Not committed: Tympan's SVG and PNG renders in both themes, the sheet at 2x |
| `render-baselines.sh` | Regenerates `baseline/`; pinned versions are at its top |
| `render.sh` | Regenerates `sheet/` and `out/`, all or the figures named; `cargo test` fails for a figure whose picture or baseline has changed |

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
lines for D2, 61 for Typst; in figure 11 the source also holds three more hues and, for Typst, three shapes drawn with CeTZ). *Placed* and *bends* are hand-set boxes and waypoints. *Rounds* are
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
| [11 taking a kayak out, flowchart shapes](briefs/11-kayak-out.md) | TALA | 55, 9, 5 | 79, 9 + 0, 6 | 12.7 / 14.7 |

For figures 1, 2 and 5 to 10 all three engines were rendered and compared. ELK won only figure 8:
TALA lands the three incoming arrows on one point there. Figures 3 and 4 kept TALA from the start.

The D2 and Typst baselines fill 830 px even when that enlarges the figure.
`tympan render --width 830` fits the figure to the same page but leaves a narrower figure at its
own size (506 px for figure 03). Add `--upscale` to fill the width.

## The Tympan versions

Sources in `tympan/`, one per brief, with the kit built in. All eleven pass `tympan check`. The
author chooses the arrangement (`areas`), which is not counted; an
*override* is a key that corrects what Tympan would do by itself. Here that is `lane`, and in figure 11 one `width`.
D2 and Typst counts are the hand-set boxes (and waypoints) of the table above.

| Figure | Tympan overrides | D2: placed | Typst: placed + bends |
|---|---|---|---|
| 01 bakery | 0 | 5 | 5 + 0 |
| 02 library return | 0 | 6 | 6 + 0 |
| 03 museum ticket | 0 | 5 | 5 + 4 |
| 04 parcel lockers | 1 | 5 | 5 + 2 |
| 05 school timetable | 1 | 9 | 7 + 2 |
| 06 greenhouse | 0 | 8 | 5 + 0 |
| 07 book loan | 2 | 0 | 4 + 6 |
| 08 bike scheme | 0 | 0 | 7 + 8 |
| 09 seed library | 1 | 5 | 5 + 2 |
| 10 ferry terminal | 0 | 16 | 16 + 22 |
| 11 kayak | 1 | 9 | 9 + 0 |

Edit turns were not recorded while these were written. The renders are compared on
[the sheet](sheet/README.md).

## Defects in the baselines

The crops in `baseline/defects/` show what the sheet names: [01](baseline/defects/typst-01-label-baselines.png),
[05 D2](baseline/defects/d2-05-label-on-border.png), [05 Typst](baseline/defects/typst-05-label-touches.png),
[06](baseline/defects/d2-06-label-patch.png), [07](baseline/defects/typst-07-loop.png),
[08](baseline/defects/d2-08-label-breaks-line.png), [10 D2](baseline/defects/d2-10-collapsed-edge.png),
[10 Typst](baseline/defects/typst-10-head-on-corner.png), and soft rules in
[D2](baseline/defects/d2-10-soft-rule.png) and [Typst](baseline/defects/typst-10-soft-rule.png).
