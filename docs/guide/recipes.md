# Recipes

Four things that are easy to think missing: swimlanes, a box that stands out, a heading that keeps its case, and an animated GIF.

## Swimlanes: a lane for each actor

A lane is a container, one above another. Each has one row of `areas` (`.` leaves a place empty), with lines running from lane to lane.

```toml lanes.toml
[figure]
title = "A loaf, from order to shelf"
alt = "The shop takes an order, the bakery mixes and bakes, the van loads, the shop shelves."
areas = """
shop
bakery
van
"""

[box]
shop = { label = "Shop", color = "blue", heading = "nw", areas = "order . . shelf" }
bakery = { label = "Bakery", color = "orange", heading = "nw", areas = ". mix bake ." }
van = { label = "Van", color = "jade", heading = "nw", areas = ". . . load" }
order = { label = "Take the order" }
mix = { label = "Mix" }
bake = { label = "Bake" }
load = { label = "Load" }
shelf = { label = "Shelve" }

[[edge]]
from = "order"
to = "mix"
[[edge]]
from = "mix"
to = "bake"
[[edge]]
from = "bake"
to = "load"
[[edge]]
from = "load"
to = "shelf"
```

```console
$ tympan check lanes.toml --format text
lanes.toml: ok, not clean, 0 error(s), 1 warning(s), canvas 376 x 433
contrast, light: text on a fill Lc 93.9 at the least ('shop.label'; needs Lc 77.5), text on the paper Lc 103.3 ('figure.title'; needs Lc 50), lines Lc 42.4 ('order'; needs Lc 30)
contrast, dark: text on a fill Lc 87.2 at the least ('bakery.label'; needs Lc 77.5), text on the paper Lc 96.1 ('figure.title'; needs Lc 50), lines Lc 32.5 ('load'; needs Lc 30)
reading:
  row 1: Shop
  row 2: Bakery, under Shop
  row 3: Van, under Bakery
  Shop holds: Take the order, Shelve
  Bakery holds: Mix, Bake
  Van holds: Load
  Take the order -> Mix, straight down
  Mix -> Bake, straight
  Bake -> Load, straight down
  Load -> Shelve, round right
  3 of 4 lines run right or down; 0 cross

warning W041 against-flow at lanes.toml:1:1
  1 edge runs against the dominant down flow (3 with flow, limit 0 against). No cure was found.
$ tympan render lanes.toml -o lanes.png
```

Each lane sizes its own places; give every lane the same `columns` (e.g. `[160, 96, 96, 96]`) to align across lanes.

## A box that stands out

Colour is the first step (`color = "red"`). For a heavier border, define a box style (`radius`, `stroke`, `padding`) in a kit directory (`kit = "house"`) and reference it with `style`.

```toml house/kit.toml
kit = 1
name = "house"
extends = "tympan"
[box.loud]
radius = 8
stroke = 3
padding = [12, 20]
```

```toml loud.toml
[figure]
title = "When there is smoke"
alt = "A sensor tells the hub, which sounds the siren."
kit = "house"
areas = "sensor hub siren"
[box]
sensor = { label = "Smoke sensor" }
hub = { label = "Hub" }
siren = { label = "Siren", color = "red", style = "loud" }
[[edge]]
from = "sensor"
to = "hub"
[[edge]]
from = "hub"
to = "siren"
```

```console
$ tympan check loud.toml --format text
```

## A heading that keeps its case

The built-in kit sets a container's heading in capitals, which spoils a name such as iOS. A kit
turns that off:

```toml names/kit.toml
kit = 1
name = "names"
extends = "tympan"

[text.group]
uppercase = false
```

```toml case.toml
[figure]
title = "Two builds of one app"
alt = "The same source builds for iOS and macOS."
kit = "names"
areas = "source apple"

[box]
source = { label = "Source" }
apple = { label = "iOS and macOS", heading = "nw", areas = "ios mac" }
ios = { label = "iPhone app" }
mac = { label = "Mac app" }

[[edge]]
from = "source"
to = "apple"
```

```console
$ tympan check case.toml --format text
```

More of what a kit can say: `tympan guide kit`.

## An animated GIF

Name the output `.gif`. A diagram's edges are traced one after another, in the order they are
written; a sequence draws one message at a time; a chart is a still. The GIF opens on the whole
figure and loops.

```console
$ tympan render lanes.toml -o lanes.gif
```
