# A critique of Tympan 0.4.0

2026-12-27, on `main` at 7162687. The owner asked for a critique with nothing held back, and the vision
unchanged: crisp and beautiful figures; a tool that does not trip an agent; and, once a figure passes, no need
to look for what lies on what. This page says how it was done and what came of it. The designs are the RFCs of
the same date.

## How

Two critics from different makers, Fable and Gemini Carbon, in five rounds, moderated by a third session that ran their claims
against the program (the skill `.claude/skills/second-opinion`). Round 1 was blind. Rounds 2 and 3 ended with
both signing one list word for word; four additions were signed in round 4; in round 5 each reviewed the other's
RFCs. Fable could run Tympan. Carbon read the code, the reports and the renders.

## What was found

- **What `ok` promises, it keeps.** (run) Nine new figures and twelve hostile ones: no overlap, no cut word, no
  line through a box or a label.
- **It promises less than the vision.** (run) Eight of the nine passed the first `check`. A careful look found a
  fault in all nine: long ways round, boxes stretched to a neighbour's width, trees off their middle.
- **A fault with no known cure is silent.** (read, run) W004 and W006 are raised only where the engine found a
  cure.
- **`check` can pass what `render` refuses.** (run) Of some sixty figures at seven widths from 400 to 1200, X002 came up for eleven, only at 700
  pixels or less.
- **The grid is still worked out by hand.** (run) The README's figure has five pixel offsets; a longer label in
  one box bends two lines, and one of them has no warning.
- **The look is clean, and held back by defaults.** (taste, both critics) Lines take the colour of the box they
  enter, boxes stretch, nested containers share one grey.

Claims that did not hold, for the record: that two tried fixes break a figure when applied together (a third,
hand-made edit did), and that figure 10 of the gallery can be drawn with one crossing by another grid (624
variations, none under the 3 it has; a local search, so no proof).

## The figures

Written by Fable from `tympan guide` alone, as first drafts, and kept as they were. The RFCs name them; the first
pull request that needs one copies it to its fixtures.

| Source | What 0.4.0 says | What a reader sees |
|---|---|---|
| [arch-17](critique-0.4.0/arch-17.toml) | ok, 8 warnings | Container tops at four heights, steps, crossings |
| [hub-8](critique-0.4.0/hub-8.toml) | ok, 2 warnings | Three heads crowd one side; a to-and-fro pair drawn two ways |
| [newsroom-18](critique-0.4.0/newsroom-18.toml) | ok, 2 warnings | Two lines go round to a box that stands straight below |
| [tree](critique-0.4.0/tree.toml) | ok, no warning | Diamonds 370 wide for one line; children off the middle |
| [wide](critique-0.4.0/wide.toml) | ok, no warning | A box that says "OK", 455 wide |
