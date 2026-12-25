# A figure built up in steps

For slides, say on a box or an edge from which step it is seen: `reveal = 2`. The figure is laid
out once, so **nothing moves** from one step to the next, and every step is checked.

```toml figure.toml
[figure]
title = "How a loaf is made"
alt = "Dough is mixed and baked; a baked loaf is sold, and stale ones come back as crumbs."
areas = "mix bake shop"

[box.mix]
label = "Mix"
[box.bake]
label = "Bake"
color = "orange"
reveal = 2
[box.shop]
label = "Shop"
color = "blue"
reveal = 3

[[edge]]
from = "mix"
to = "bake"
[[edge]]
from = "bake"
to = "shop"
[[edge]]
from = "shop"
to = "mix"
label = "stale loaves, as crumbs"
lane = "below"
reveal = 4
```

## What to state

- Only what comes late. A thing that states nothing is there from the first step.
- What follows is not stated: what a container holds comes no earlier than the container, and an
  edge no earlier than both its ends. Above, two edges come with the later of their boxes.
- Edge `reveal` is for a line that comes after its ends: the way back, the failure path, the point.
- Steps count from 1 without a gap. A number that says too little, or a step that adds nothing, is
  refused (S030) with a fix.
- A step is a slide someone reads: add one idea in each.

## The files

```console
$ tympan render figure.toml -o loaf.png --frames --themes light,dark
$ tympan render figure.toml -o loaf.gif
```

`--frames` writes `loaf.light.1.png`, `loaf.light.2.png` and so on (without `--themes`,
`loaf.1.png`), SVG likewise, all on one canvas; the last is the same file as without `--frames`.
Put them on slides in order, each at the same place and size.

The GIF holds each step, fades only what is new into the next, holds the whole figure longest and
starts again. A viewer that shows one picture of a GIF shows the first step: where that matters,
use the PNG.

Without `--frames`, `check` and `render` treat the figure as whole, and so does `tympan md`.
`check` says how many steps there are, its report lists what each adds under `frames`, and in a
plan (`tympan guide plan`) each step of the drawing has its `reveal`.
